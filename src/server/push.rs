//! Web Push, hand-rolled: VAPID (RFC 8292, ES256 JWT) + payload encryption
//! (RFC 8291 `aes128gcm` over RFC 8188). Keys are P-256; the VAPID keypair is
//! generated once and stored in `notification_settings` (private key server-only).
//! The encryption core is pinned to the RFC 8291 section 5 test vector below.

use super::db::{col, now_ms, NOTIFICATION_SETTINGS};
use crate::model::{NotificationSettings, PushSubscription};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hkdf::Hkdf;
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{ecdh::diffie_hellman, PublicKey, SecretKey};
use sha2::Sha256;

pub fn b64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn b64url_decode(s: &str) -> Result<Vec<u8>, String> {
    // Browsers send unpadded base64url; tolerate padding/whitespace anyway.
    URL_SAFE_NO_PAD.decode(s.trim().trim_end_matches('=')).map_err(|e| format!("bad base64url: {e}"))
}

/// Fresh VAPID keypair as (public, private), both base64url: public is the
/// uncompressed point the browser subscribes with, private the raw scalar.
pub fn generate_vapid() -> (String, String) {
    let key = SigningKey::random(&mut rand::rngs::OsRng);
    let public = key.verifying_key().to_encoded_point(false);
    (b64url(public.as_bytes()), b64url(&key.to_bytes()))
}

fn signing_key(private_b64: &str) -> Result<SigningKey, String> {
    let bytes = b64url_decode(private_b64)?;
    SigningKey::from_slice(&bytes).map_err(|e| format!("stored VAPID private key is invalid: {e}"))
}

/// Loads settings, generating + persisting the VAPID keypair on first use.
pub async fn ensure_vapid() -> Result<NotificationSettings, String> {
    let mut s = super::notifications::load_settings().await;
    if s.vapid_public_key.is_empty() || s.vapid_private_key.is_empty() {
        let (public, private) = generate_vapid();
        s.vapid_public_key = public;
        s.vapid_private_key = private;
        s.updated_at = now_ms();
        col::<NotificationSettings>(NOTIFICATION_SETTINGS)
            .replace_one(bson::doc! { "_id": "notifications" }, &s)
            .upsert(true)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(s)
}

/// `https://push.example.net` part of an endpoint URL (the VAPID `aud` claim).
pub fn origin_of(endpoint: &str) -> String {
    match endpoint.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.split('/').next().unwrap_or_default();
            format!("{scheme}://{host}")
        }
        None => endpoint.to_string(),
    }
}

/// VAPID Authorization header value: `vapid t=<ES256 JWT>, k=<public key>`.
pub fn vapid_authorization(endpoint: &str, settings: &NotificationSettings) -> Result<String, String> {
    let key = signing_key(&settings.vapid_private_key)?;
    let subject = if settings.vapid_subject.trim().is_empty() {
        "mailto:admin@amar-bazar.local".to_string()
    } else {
        settings.vapid_subject.trim().to_string()
    };
    let header = b64url(br#"{"typ":"JWT","alg":"ES256"}"#);
    let claims = serde_json::json!({
        "aud": origin_of(endpoint),
        "exp": chrono::Utc::now().timestamp() + 12 * 3600,
        "sub": subject,
    });
    let signing_input = format!("{header}.{}", b64url(claims.to_string().as_bytes()));
    let signature: Signature = key.sign(signing_input.as_bytes());
    let jwt = format!("{signing_input}.{}", b64url(&signature.to_bytes()));
    Ok(format!("vapid t={jwt}, k={}", settings.vapid_public_key))
}

/// RFC 8291 encryption with caller-supplied ephemeral key + salt (the test-vector
/// seam). `ua_public` is the subscription's 65-byte point, `auth` its 16-byte secret.
pub fn encrypt_with(plaintext: &[u8], ua_public: &[u8], auth: &[u8], ephemeral: &SecretKey, salt: &[u8; 16]) -> Result<Vec<u8>, String> {
    if plaintext.len() > 3993 {
        return Err("push payload too large".into());
    }
    let ua = PublicKey::from_sec1_bytes(ua_public).map_err(|e| format!("bad subscription key: {e}"))?;
    let as_public = ephemeral.public_key().to_encoded_point(false);
    let as_public = as_public.as_bytes();
    let ecdh_secret = diffie_hellman(ephemeral.to_nonzero_scalar(), ua.as_affine());

    // IKM = HKDF(salt=auth_secret, IKM=ecdh_secret, info="WebPush: info\0"||ua||as)
    let mut key_info = Vec::with_capacity(14 + 65 + 65);
    key_info.extend_from_slice(b"WebPush: info\0");
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(as_public);
    let hk = Hkdf::<Sha256>::new(Some(auth), ecdh_secret.raw_secret_bytes());
    let mut ikm = [0u8; 32];
    hk.expand(&key_info, &mut ikm).map_err(|e| e.to_string())?;

    // RFC 8188: CEK + nonce from the message salt.
    let hk = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut cek = [0u8; 16];
    hk.expand(b"Content-Encoding: aes128gcm\0", &mut cek).map_err(|e| e.to_string())?;
    let mut nonce = [0u8; 12];
    hk.expand(b"Content-Encoding: nonce\0", &mut nonce).map_err(|e| e.to_string())?;

    let mut record = plaintext.to_vec();
    record.push(0x02); // final-record delimiter, no padding
    let cipher = Aes128Gcm::new_from_slice(&cek).map_err(|e| e.to_string())?;
    let ciphertext = cipher.encrypt(Nonce::from_slice(&nonce), record.as_ref()).map_err(|_| "push encryption failed".to_string())?;

    let mut body = Vec::with_capacity(86 + ciphertext.len());
    body.extend_from_slice(salt);
    body.extend_from_slice(&4096u32.to_be_bytes()); // record size
    body.push(as_public.len() as u8);
    body.extend_from_slice(as_public);
    body.extend_from_slice(&ciphertext);
    Ok(body)
}

/// Encrypts one payload for one subscription (fresh ephemeral key + salt).
pub fn encrypt_payload(plaintext: &[u8], sub: &PushSubscription) -> Result<Vec<u8>, String> {
    let ua_public = b64url_decode(&sub.p256dh)?;
    let auth = b64url_decode(&sub.auth)?;
    if ua_public.len() != 65 || auth.len() < 16 {
        return Err("subscription keys are malformed".into());
    }
    let ephemeral = SecretKey::random(&mut rand::rngs::OsRng);
    let salt: [u8; 16] = rand::random();
    encrypt_with(plaintext, &ua_public, &auth, &ephemeral, &salt)
}

pub enum PushOutcome {
    Sent,
    /// Endpoint is gone (404/410): prune the subscription.
    Gone,
    Failed(String),
}

/// Sends one JSON payload (`{title, body, link, picture, tag}`) to one device.
/// Best-effort: every failure is reported, never panics.
pub async fn send_push(sub: &PushSubscription, settings: &NotificationSettings, payload: &serde_json::Value) -> PushOutcome {
    let body = match encrypt_payload(payload.to_string().as_bytes(), sub) {
        Ok(b) => b,
        Err(e) => return PushOutcome::Failed(e),
    };
    let auth = match vapid_authorization(&sub.endpoint, settings) {
        Ok(a) => a,
        Err(e) => return PushOutcome::Failed(e),
    };
    let client = match reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => return PushOutcome::Failed(e.to_string()),
    };
    let resp = client
        .post(&sub.endpoint)
        .header(reqwest::header::AUTHORIZATION, auth)
        .header("Content-Encoding", "aes128gcm")
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .header("TTL", "86400")
        .header("Urgency", "normal")
        .body(body)
        .send()
        .await;
    match resp {
        Ok(r) if r.status().is_success() => PushOutcome::Sent,
        Ok(r) if matches!(r.status().as_u16(), 404 | 410) => PushOutcome::Gone,
        Ok(r) => PushOutcome::Failed(format!("push service answered {}", r.status())),
        Err(e) => PushOutcome::Failed(format!("push request failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dec(s: &str) -> Vec<u8> {
        b64url_decode(s).unwrap()
    }

    /// RFC 8291 section 5 / appendix A worked example, byte for byte.
    #[test]
    fn rfc8291_test_vector() {
        let ua_public = dec("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4");
        let auth = dec("BTBZMqHH6r4Tts7J_aSIgg");
        let as_private = dec("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw");
        let salt: [u8; 16] = dec("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let ephemeral = SecretKey::from_slice(&as_private).unwrap();
        // The ephemeral public key must be the RFC's, or the vector means nothing.
        assert_eq!(
            b64url(ephemeral.public_key().to_encoded_point(false).as_bytes()),
            "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"
        );
        let body = encrypt_with(b"When I grow up, I want to be a watermelon", &ua_public, &auth, &ephemeral, &salt).unwrap();
        assert_eq!(body.len(), 144);
        assert_eq!(
            b64url(&body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn vapid_keypair_and_jwt_shape() {
        let (public, private) = generate_vapid();
        assert_eq!(dec(&public).len(), 65);
        assert_eq!(dec(&private).len(), 32);
        let settings = NotificationSettings { vapid_public_key: public.clone(), vapid_private_key: private, ..Default::default() };
        let header = vapid_authorization("https://fcm.googleapis.com/fcm/send/abc", &settings).unwrap();
        assert!(header.starts_with("vapid t=eyJ"));
        assert!(header.ends_with(&format!(", k={public}")));
        let jwt = header.trim_start_matches("vapid t=").split(',').next().unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(dec(parts[2]).len(), 64); // raw r||s, JOSE form
        let claims: serde_json::Value = serde_json::from_slice(&dec(parts[1])).unwrap();
        assert_eq!(claims["aud"], "https://fcm.googleapis.com");
        assert_eq!(origin_of("https://updates.push.services.mozilla.com/wpush/v2/x"), "https://updates.push.services.mozilla.com");
    }
}
