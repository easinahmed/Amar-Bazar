//! Online payment gateways (Phase 9): bKash tokenized checkout, SSLCommerz hosted
//! checkout + IPN validation, Nagad RSA init/complete/verify, the start/callback flow,
//! admin status checks, gateway connection tests and the unpaid-order expiry sweep.
//!
//! Credentials come only from `payment_settings` (admin-entered, masked to clients).
//! With a gateway disabled or credentials missing every entry point fails with a clear
//! "gateway not configured" message and no order is touched. Amounts are whole taka;
//! gateways get "123.00" formatting and callback amounts are checked in paisa.
//! Callback URLs are built from SITE_URL, else the request Host header.

use super::db::{col, find_vec, new_id, now_ms, ORDERS, PAYMENTS};
use super::{orders, settings};
use crate::model::*;
use crate::rules::{clean, phone_key};
use axum::http::HeaderMap;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use bson::doc;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

pub const GATEWAYS: [&str; 3] = ["bkash", "nagad", "sslcommerz"];

// ---------- pure helpers (unit-tested) ----------

/// Taka to ask the gateway for: the full total, or only the delivery charge when the
/// shop runs in delivery-charge mode (rest is COD). A zero delivery charge falls back
/// to the full total — gateways reject a zero amount.
pub fn amount_for(total: i64, delivery_fee: i64, pay_mode: &str) -> i64 {
    if pay_mode == "delivery_charge" && delivery_fee > 0 {
        delivery_fee.min(total)
    } else {
        total
    }
}

/// Whole taka as gateways expect it: 123 -> "123.00".
pub fn format_amount(taka: i64) -> String {
    format!("{taka}.00")
}

/// Gateway amount string -> paisa, so "123", "123.0" and "123.00" all compare equal
/// and a fractional paisa amount never silently rounds into a match.
pub fn parse_paisa(s: &str) -> Option<i64> {
    let s = s.trim();
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s, ""),
    };
    if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) || frac.len() > 2 || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let frac: i64 = format!("{frac:0<2}").parse().ok()?;
    Some(whole * 100 + frac)
}

pub fn amount_matches(gateway_amount: &str, expected_taka: i64) -> bool {
    parse_paisa(gateway_amount) == Some(expected_taka * 100)
}

/// Payment row state machine. `paid` is terminal; a verified late callback may still
/// move failed/expired -> paid (the money was taken; staff refund if the order was
/// already cancelled by the sweep).
pub fn can_transition(from: &str, to: &str) -> bool {
    match (from, to) {
        ("pending" | "failed", "expired") => true,
        ("pending", "paid" | "failed") => true,
        ("failed" | "expired", "paid") => true,
        (a, b) => a == b,
    }
}

pub fn bkash_base(mode: &str) -> &'static str {
    if mode == "live" {
        "https://tokenized.pay.bka.sh/v1.2.0-beta"
    } else {
        "https://tokenized.sandbox.bka.sh/v1.2.0-beta"
    }
}

pub fn ssl_base(mode: &str) -> &'static str {
    if mode == "live" {
        "https://securepay.sslcommerz.com"
    } else {
        "https://sandbox.sslcommerz.com"
    }
}

pub fn nagad_base(mode: &str) -> &'static str {
    if mode == "live" {
        "https://api.mynagad.com/api/dfs"
    } else {
        "http://sandbox.mynagad.com:10080/remote-payment-gateway-1.0/api/dfs"
    }
}

/// Short secret-free digest of a gateway payload for the payments row / support.
fn summary(v: &Value, keys: &[&str]) -> String {
    let parts: Vec<String> = keys
        .iter()
        .filter_map(|k| v.get(k).map(|x| format!("{k}={}", clean(&x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string()), 80))))
        .collect();
    clean(&parts.join(" "), 500)
}

fn summary_map(m: &HashMap<String, String>, keys: &[&str]) -> String {
    let parts: Vec<String> = keys.iter().filter_map(|k| m.get(*k).map(|x| format!("{k}={}", clean(x, 80)))).collect();
    clean(&parts.join(" "), 500)
}

/// bKash callback `status` -> what to do: execute on success, fail otherwise.
pub fn bkash_callback_outcome(status: &str) -> &'static str {
    match status {
        "success" => "execute",
        "cancel" => "cancelled",
        _ => "failed",
    }
}

/// SSLCommerz status strings that mean the money is validated.
pub fn ssl_paid_status(status: &str) -> bool {
    matches!(status, "VALID" | "VALIDATED")
}

/// Nagad verify/callback status that means paid (case varies by endpoint).
pub fn nagad_paid_status(status: &str) -> bool {
    status.eq_ignore_ascii_case("success")
}

/// Dhaka wall-clock stamp Nagad wants: yyyyMMddHHmmss.
fn nagad_datetime(now: i64) -> String {
    chrono::DateTime::from_timestamp_millis(now + 6 * 3600 * 1000)
        .map(|d| d.format("%Y%m%d%H%M%S").to_string())
        .unwrap_or_default()
}

// ---------- settings / public subset ----------

fn cred<'a>(g: &'a GatewaySettings, key: &str) -> &'a str {
    g.credentials.get(key).map(|v| v.trim()).unwrap_or("")
}

fn missing_fields(gateway: &str, g: &GatewaySettings) -> Vec<&'static str> {
    gateway_fields(gateway)
        .unwrap_or(&[])
        .iter()
        .copied()
        .filter(|f| cred(g, f).is_empty())
        .collect()
}

/// The gateway settings to transact with, or a clear not-configured error.
fn configured<'a>(settings: &'a PaymentSettings, gateway: &str) -> Result<&'a GatewaySettings, String> {
    let g = settings.gateway(gateway).ok_or_else(|| format!("Unknown gateway: {gateway}"))?;
    let name = gateway_name(gateway);
    if !g.enabled {
        return Err(format!("gateway not configured: {name} is switched off. Enable it in Payment settings first."));
    }
    let missing = missing_fields(gateway, g);
    if !missing.is_empty() {
        return Err(format!(
            "gateway not configured: {name} credentials missing ({}). Save them in Payment settings first.",
            missing.join(", ")
        ));
    }
    Ok(g)
}

/// Checkout/landing subset: manual numbers, COD, pay mode, enabled+configured
/// gateways by name/visibility. Credentials never leave the server.
pub async fn public_shop() -> Result<PublicShopSettings, String> {
    let shop = settings::load_shop().await.map_err(|e| e.to_string())?;
    let pay = settings::load_payment().await.map_err(|e| e.to_string())?;
    let gateways = GATEWAYS
        .iter()
        .filter_map(|gw| {
            let g = pay.gateway(gw)?;
            (g.enabled && g.visibility != "nowhere" && missing_fields(gw, g).is_empty()).then(|| PublicGateway {
                gateway: gw.to_string(),
                name: gateway_name(gw).to_string(),
                visibility: g.visibility.clone(),
            })
        })
        .collect();
    Ok(PublicShopSettings {
        manual_bkash_number: shop.manual_bkash_number,
        manual_nagad_number: shop.manual_nagad_number,
        manual_instructions: shop.manual_instructions,
        cod_enabled: shop.cod_enabled,
        cod_instructions: shop.cod_instructions,
        pay_mode: pay.pay_mode,
        gateways,
    })
}

/// Absolute site origin for callback URLs: SITE_URL env wins, else the request Host
/// (with x-forwarded-proto behind a proxy), else the dev default.
pub fn site_url(headers: Option<&HeaderMap>) -> String {
    for key in ["SITE_URL", "APP_URL"] {
        if let Ok(u) = std::env::var(key) {
            let u = u.trim().trim_end_matches('/');
            if !u.is_empty() {
                return u.to_string();
            }
        }
    }
    if let Some(h) = headers {
        let forwarded = h.get("x-forwarded-host").and_then(|v| v.to_str().ok()).and_then(|v| v.split(',').next()).map(str::trim).filter(|s| !s.is_empty());
        if let Some(host) = forwarded.or_else(|| h.get("host").and_then(|v| v.to_str().ok()).filter(|s| !s.is_empty())) {
            let proto = h
                .get("x-forwarded-proto")
                .and_then(|v| v.to_str().ok())
                .filter(|p| matches!(*p, "http" | "https"))
                .unwrap_or(if host.starts_with("127.0.0.1") || host.starts_with("localhost") { "http" } else { "https" });
            return format!("{proto}://{host}");
        }
    }
    "http://127.0.0.1:3000".to_string()
}

// ---------- HTTP ----------

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| format!("Payment request failed: {}", e.without_url()))
}

async fn send_json(req: reqwest::RequestBuilder, gateway: &str) -> Result<Value, String> {
    let name = gateway_name(gateway);
    let resp = req.send().await.map_err(|e| format!("{name} could not be reached: {}", e.without_url()))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = ["statusMessage", "message", "error", "failedreason"]
            .iter()
            .find_map(|k| body.get(k).and_then(Value::as_str))
            .unwrap_or("");
        return Err(if msg.is_empty() {
            format!("{name} request failed (HTTP {})", status.as_u16())
        } else {
            format!("{name}: {} (HTTP {})", clean(msg, 200), status.as_u16())
        });
    }
    Ok(body)
}

fn str_field(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        match v.get(k) {
            Some(Value::String(s)) if !s.is_empty() => return s.clone(),
            Some(Value::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

// ---------- bKash tokenized checkout ----------

async fn bkash_token(g: &GatewaySettings) -> Result<String, String> {
    let url = format!("{}/tokenized/checkout/token/grant", bkash_base(&g.mode));
    let v = send_json(
        client()?
            .post(&url)
            .header("username", cred(g, "username"))
            .header("password", cred(g, "password"))
            .json(&json!({ "app_key": cred(g, "app_key"), "app_secret": cred(g, "app_secret") })),
        "bkash",
    )
    .await?;
    let token = str_field(&v, &["id_token"]);
    if token.is_empty() {
        let msg = str_field(&v, &["statusMessage", "message"]);
        return Err(format!(
            "bKash did not grant a token{} — check the app key/secret and username/password for {} mode.",
            if msg.is_empty() { String::new() } else { format!(" ({})", clean(&msg, 160)) },
            g.mode
        ));
    }
    Ok(token)
}

fn bkash_req(g: &GatewaySettings, token: &str, path: &str, body: Value) -> Result<reqwest::RequestBuilder, String> {
    Ok(client()?
        .post(format!("{}{path}", bkash_base(&g.mode)))
        .header("Authorization", token)
        .header("X-APP-Key", cred(g, "app_key"))
        .json(&body))
}

/// Create -> (redirect URL, paymentID).
async fn bkash_create(g: &GatewaySettings, order: &Order, payment: &Payment, site: &str) -> Result<(String, String, String), String> {
    let token = bkash_token(g).await?;
    let invoice = format!("{}-{}", order.order_id, &payment.id[payment.id.len().saturating_sub(6)..]);
    let v = send_json(
        bkash_req(
            g,
            &token,
            "/tokenized/checkout/create",
            json!({
                "mode": "0011",
                "payerReference": order.phone_digits,
                "callbackURL": format!("{site}/api/payments/bkash/callback"),
                "amount": format_amount(payment.amount),
                "currency": "BDT",
                "intent": "sale",
                "merchantInvoiceNumber": invoice,
            }),
        )?,
        "bkash",
    )
    .await?;
    let url = str_field(&v, &["bkashURL"]);
    let payment_id = str_field(&v, &["paymentID"]);
    if url.is_empty() || payment_id.is_empty() {
        let msg = str_field(&v, &["statusMessage", "message"]);
        return Err(format!("bKash did not create the payment{}", if msg.is_empty() { ".".into() } else { format!(": {}", clean(&msg, 200)) }));
    }
    Ok((url, payment_id, summary(&v, &["statusCode", "statusMessage", "paymentID", "transactionStatus"])))
}

/// Execute (finalize after the shopper's PIN) then, if that is inconclusive, query.
/// Returns (state, trx_id, summary): state paid | failed | pending.
async fn bkash_settle(g: &GatewaySettings, payment: &Payment) -> Result<(String, String, String), String> {
    let token = bkash_token(g).await?;
    let exec = send_json(
        bkash_req(g, &token, "/tokenized/checkout/execute", json!({ "paymentID": payment.gateway_ref }))?,
        "bkash",
    )
    .await;
    if let Ok(v) = &exec {
        if let Some(done) = bkash_completed(v, payment.amount) {
            return Ok(done);
        }
    }
    // Execute can fail when the payment was already executed (double callback);
    // the status query is the source of truth then.
    let v = send_json(
        bkash_req(g, &token, "/tokenized/checkout/payment/status", json!({ "paymentID": payment.gateway_ref }))?,
        "bkash",
    )
    .await?;
    if let Some(done) = bkash_completed(&v, payment.amount) {
        return Ok(done);
    }
    let status = str_field(&v, &["transactionStatus"]);
    let state = match status.as_str() {
        "Initiated" | "Authorized" | "" => "pending",
        _ => "failed",
    };
    Ok((state.into(), str_field(&v, &["trxID"]), summary(&v, &["statusCode", "statusMessage", "transactionStatus", "trxID", "amount"])))
}

/// Some((paid|failed, trx, summary)) when the payload settles the payment.
fn bkash_completed(v: &Value, expected: i64) -> Option<(String, String, String)> {
    let status = str_field(v, &["transactionStatus"]);
    let sum = summary(v, &["statusCode", "statusMessage", "transactionStatus", "trxID", "amount", "paymentID"]);
    if status == "Completed" {
        let amount = str_field(v, &["amount"]);
        if amount_matches(&amount, expected) {
            Some(("paid".into(), str_field(v, &["trxID"]), sum))
        } else {
            Some(("failed".into(), str_field(v, &["trxID"]), format!("{sum} amount_mismatch expected={}", format_amount(expected))))
        }
    } else {
        None
    }
}

// ---------- SSLCommerz ----------

/// Session init -> (GatewayPageURL, sessionkey, summary). tran_id is our payment id,
/// so IPN/success look the attempt up directly.
async fn ssl_create(g: &GatewaySettings, order: &Order, payment: &Payment, site: &str) -> Result<(String, String, String), String> {
    let email = if order.shipping.email.is_empty() { "no-reply@example.com".to_string() } else { order.shipping.email.clone() };
    let form: Vec<(&str, String)> = vec![
        ("store_id", cred(g, "store_id").to_string()),
        ("store_passwd", cred(g, "store_password").to_string()),
        ("total_amount", format_amount(payment.amount)),
        ("currency", "BDT".into()),
        ("tran_id", payment.id.clone()),
        ("success_url", format!("{site}/api/payments/sslcommerz/success")),
        ("fail_url", format!("{site}/api/payments/sslcommerz/fail")),
        ("cancel_url", format!("{site}/api/payments/sslcommerz/cancel")),
        ("ipn_url", format!("{site}/api/payments/sslcommerz/ipn")),
        ("cus_name", clean(&order.shipping.full_name, 60)),
        ("cus_email", email),
        ("cus_add1", clean(&order.shipping.address, 120)),
        ("cus_city", clean(&order.shipping.district, 40)),
        ("cus_postcode", "1000".into()),
        ("cus_country", "Bangladesh".into()),
        ("cus_phone", order.phone_digits.clone()),
        ("shipping_method", "NO".into()),
        ("product_name", format!("Amar Bazar order {}", order.order_id)),
        ("product_category", "General".into()),
        ("product_profile", "general".into()),
        ("value_a", order.order_id.clone()),
    ];
    let url = format!("{}/gwprocess/v4/api.php", ssl_base(&g.mode));
    let v = send_json(client()?.post(&url).form(&form), "sslcommerz").await?;
    let page = str_field(&v, &["GatewayPageURL"]);
    if str_field(&v, &["status"]) != "SUCCESS" || page.is_empty() {
        let msg = str_field(&v, &["failedreason", "message"]);
        return Err(format!(
            "SSLCommerz did not open a session{} — check the store id/password for {} mode.",
            if msg.is_empty() { String::new() } else { format!(": {}", clean(&msg, 200)) },
            g.mode
        ));
    }
    Ok((page, str_field(&v, &["sessionkey"]), summary(&v, &["status", "sessionkey"])))
}

/// Validate with SSLCommerz server-side (never trust the browser/IPN body alone).
/// With a val_id uses the validation API; without one (admin check) the merchant
/// transaction-id query. Returns (state, bank_tran_id, risky, val_id, summary).
async fn ssl_validate(g: &GatewaySettings, payment: &Payment, val_id: &str) -> Result<(String, String, bool, String, String), String> {
    let base = ssl_base(&g.mode);
    let v = if !val_id.is_empty() {
        let url = format!("{base}/validator/api/validationserverAPI.php");
        send_json(
            client()?.get(&url).query(&[
                ("val_id", val_id),
                ("store_id", cred(g, "store_id")),
                ("store_passwd", cred(g, "store_password")),
                ("format", "json"),
            ]),
            "sslcommerz",
        )
        .await?
    } else {
        let url = format!("{base}/validator/api/merchantTransIDvalidationAPI.php");
        let v = send_json(
            client()?.get(&url).query(&[
                ("tran_id", payment.id.as_str()),
                ("store_id", cred(g, "store_id")),
                ("store_passwd", cred(g, "store_password")),
                ("format", "json"),
            ]),
            "sslcommerz",
        )
        .await?;
        // { element: [ { status, val_id, ... } ] }
        v.get("element").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(Value::Null)
    };
    let status = str_field(&v, &["status"]);
    let risky = str_field(&v, &["risk_level"]) == "1";
    let sum = summary(&v, &["status", "tran_id", "amount", "bank_tran_id", "risk_level", "card_type"]);
    let txn = str_field(&v, &["bank_tran_id", "tran_id"]);
    let found_val = str_field(&v, &["val_id"]);
    if ssl_paid_status(&status) {
        let tran = str_field(&v, &["tran_id"]);
        let amount = str_field(&v, &["amount", "store_amount"]);
        if tran == payment.id && amount_matches(&amount, payment.amount) {
            Ok(("paid".into(), txn, risky, found_val, sum))
        } else {
            Ok(("failed".into(), txn, risky, found_val, format!("{sum} mismatch expected_tran={} expected_amount={}", payment.id, format_amount(payment.amount))))
        }
    } else if status.is_empty() {
        Ok(("pending".into(), txn, risky, found_val, sum))
    } else {
        Ok(("failed".into(), txn, risky, found_val, sum))
    }
}

// ---------- Nagad (RSA sign/encrypt) ----------

/// Nagad keys arrive as PEM or bare base64; accept both. Tries PKCS#8 then PKCS#1.
fn nagad_private_key(raw: &str) -> Result<rsa::RsaPrivateKey, String> {
    use rsa::pkcs1::DecodeRsaPrivateKey;
    use rsa::pkcs8::DecodePrivateKey;
    let raw = raw.trim();
    let candidates = if raw.contains("BEGIN") {
        vec![raw.to_string()]
    } else {
        vec![pem_wrap("PRIVATE KEY", raw), pem_wrap("RSA PRIVATE KEY", raw)]
    };
    for c in &candidates {
        if let Ok(k) = rsa::RsaPrivateKey::from_pkcs8_pem(c) {
            return Ok(k);
        }
        if let Ok(k) = rsa::RsaPrivateKey::from_pkcs1_pem(c) {
            return Ok(k);
        }
    }
    Err("gateway not configured: Nagad private_key is not a valid RSA private key (PEM or base64).".into())
}

fn nagad_public_key(raw: &str) -> Result<rsa::RsaPublicKey, String> {
    use rsa::pkcs1::DecodeRsaPublicKey;
    use rsa::pkcs8::DecodePublicKey;
    let raw = raw.trim();
    let candidates = if raw.contains("BEGIN") {
        vec![raw.to_string()]
    } else {
        vec![pem_wrap("PUBLIC KEY", raw), pem_wrap("RSA PUBLIC KEY", raw)]
    };
    for c in &candidates {
        if let Ok(k) = rsa::RsaPublicKey::from_public_key_pem(c) {
            return Ok(k);
        }
        if let Ok(k) = rsa::RsaPublicKey::from_pkcs1_pem(c) {
            return Ok(k);
        }
    }
    Err("gateway not configured: Nagad pg_public_key is not a valid RSA public key (PEM or base64).".into())
}

fn pem_wrap(label: &str, b64: &str) -> String {
    let body: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in body.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----"));
    out
}

/// sensitiveData = base64(RSA PKCS#1 v1.5 encrypt with the PG public key);
/// signature = base64(RSA PKCS#1 v1.5 + SHA-256 sign with the merchant private key).
fn nagad_seal(pg_public: &rsa::RsaPublicKey, private: &rsa::RsaPrivateKey, payload: &Value) -> Result<(String, String), String> {
    use sha2::{Digest, Sha256};
    let plain = payload.to_string();
    let encrypted = pg_public
        .encrypt(&mut rand::rngs::OsRng, rsa::Pkcs1v15Encrypt, plain.as_bytes())
        .map_err(|e| format!("Nagad encryption failed: {e}"))?;
    let signature = private
        .sign(rsa::Pkcs1v15Sign::new::<Sha256>(), &Sha256::digest(plain.as_bytes()))
        .map_err(|e| format!("Nagad signing failed: {e}"))?;
    Ok((B64.encode(encrypted), B64.encode(signature)))
}

fn nagad_open(private: &rsa::RsaPrivateKey, sensitive_b64: &str) -> Result<Value, String> {
    let bytes = B64.decode(sensitive_b64.trim()).map_err(|_| "Nagad returned unreadable sensitiveData".to_string())?;
    let plain = private.decrypt(rsa::Pkcs1v15Encrypt, &bytes).map_err(|e| format!("Nagad decryption failed: {e}"))?;
    serde_json::from_slice(&plain).map_err(|_| "Nagad returned unreadable sensitiveData".to_string())
}

fn nagad_req(g: &GatewaySettings, url: String) -> Result<reqwest::RequestBuilder, String> {
    let _ = g;
    Ok(client()?
        .post(url)
        .header("X-KM-IP-V4", "127.0.0.1")
        .header("X-KM-Client-Type", "PC_WEB")
        .header("X-KM-Api-Version", "v-0.2.0"))
}

/// Initialize + complete -> (redirect URL, paymentReferenceId, summary).
/// Nagad's orderId is our payment id (unique per attempt, alphanumeric).
async fn nagad_create(g: &GatewaySettings, _order: &Order, payment: &Payment, site: &str) -> Result<(String, String, String), String> {
    let private = nagad_private_key(cred(g, "private_key"))?;
    let pg_public = nagad_public_key(cred(g, "pg_public_key"))?;
    let merchant_id = cred(g, "merchant_id");
    let datetime = nagad_datetime(now_ms());
    let challenge = format!("{}{}", new_id(), new_id());
    let init_payload = json!({
        "merchantId": merchant_id,
        "datetime": datetime,
        "orderId": payment.id,
        "challenge": &challenge[..40],
    });
    let (sensitive, signature) = nagad_seal(&pg_public, &private, &init_payload)?;
    let url = format!("{}/check-out/initialize/{merchant_id}/{}", nagad_base(&g.mode), payment.id);
    let v = send_json(
        nagad_req(g, url)?.json(&json!({
            "accountNumber": cred(g, "merchant_number"),
            "dateTime": datetime,
            "sensitiveData": sensitive,
            "signature": signature,
        })),
        "nagad",
    )
    .await?;
    let opened = nagad_open(&private, &str_field(&v, &["sensitiveData"]))?;
    let reference = str_field(&opened, &["paymentReferenceId"]);
    let pg_challenge = str_field(&opened, &["challenge"]);
    if reference.is_empty() {
        return Err(format!("Nagad did not initialize the payment: {}", summary(&v, &["status", "message", "reason"])));
    }
    let complete_payload = json!({
        "merchantId": merchant_id,
        "orderId": payment.id,
        "currencyCode": "050",
        "amount": format_amount(payment.amount),
        "challenge": pg_challenge,
    });
    let (sensitive, signature) = nagad_seal(&pg_public, &private, &complete_payload)?;
    let url = format!("{}/check-out/complete/{reference}", nagad_base(&g.mode));
    let v = send_json(
        nagad_req(g, url)?.json(&json!({
            "sensitiveData": sensitive,
            "signature": signature,
            "merchantCallbackURL": format!("{site}/api/payments/nagad/callback"),
        })),
        "nagad",
    )
    .await?;
    let redirect = str_field(&v, &["callBackUrl", "callbackUrl", "redirectUrl"]);
    if redirect.is_empty() {
        return Err(format!("Nagad did not return a payment page: {}", summary(&v, &["status", "message", "reason"])));
    }
    Ok((redirect, reference, summary(&v, &["status", "message"])))
}

/// Verify by paymentReferenceId -> (state, issuer ref, summary).
async fn nagad_verify(g: &GatewaySettings, payment: &Payment) -> Result<(String, String, String), String> {
    let url = format!("{}/verify/payment/{}", nagad_base(&g.mode), payment.gateway_ref);
    let resp = client()?
        .get(&url)
        .header("X-KM-IP-V4", "127.0.0.1")
        .header("X-KM-Client-Type", "PC_WEB")
        .header("X-KM-Api-Version", "v-0.2.0")
        .send()
        .await
        .map_err(|e| format!("Nagad could not be reached: {}", e.without_url()))?;
    let text = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let status = str_field(&v, &["status"]);
    let sum = summary(&v, &["status", "orderId", "amount", "paymentRefId", "issuerPaymentRefNo", "message"]);
    let txn = str_field(&v, &["issuerPaymentRefNo", "paymentRefId"]);
    if nagad_paid_status(&status) {
        let order_ok = str_field(&v, &["orderId"]) == payment.id;
        let amount = str_field(&v, &["amount"]);
        if order_ok && amount_matches(&amount, payment.amount) {
            Ok(("paid".into(), txn, sum))
        } else {
            Ok(("failed".into(), txn, format!("{sum} mismatch expected_order={} expected_amount={}", payment.id, format_amount(payment.amount))))
        }
    } else if status.is_empty() {
        Ok(("pending".into(), txn, sum))
    } else {
        Ok(("failed".into(), txn, sum))
    }
}

// ---------- flow: start, settle, callbacks ----------

pub async fn latest_payment(order_id: &str) -> Option<Payment> {
    find_vec(&col::<Payment>(PAYMENTS), doc! { "order_id": order_id }, Some(doc! { "created_at": -1 }), Some(1))
        .await
        .ok()
        .and_then(|v| v.into_iter().next())
}

async fn payment_by_ref(gateway: &str, reference: &str) -> Option<Payment> {
    if reference.is_empty() {
        return None;
    }
    col::<Payment>(PAYMENTS)
        .find_one(doc! { "gateway": gateway, "gateway_ref": reference })
        .await
        .ok()
        .flatten()
}

async fn payment_by_id(id: &str) -> Option<Payment> {
    col::<Payment>(PAYMENTS).find_one(doc! { "_id": id }).await.ok().flatten()
}

async fn save_payment(p: &Payment) {
    let mut p = p.clone();
    p.updated_at = now_ms();
    if let Err(e) = col::<Payment>(PAYMENTS).replace_one(doc! { "_id": &p.id }, &p).await {
        eprintln!("payment save failed {}: {e}", p.id);
    }
}

/// Move a payment row + its order to `state` (paid|failed|expired|pending).
/// Paid is sticky: a later fail/cancel callback never un-pays an order.
pub async fn settle(payment: &Payment, state: &str, txn_id: &str, risky: bool, raw: &str) -> String {
    let mut p = payment.clone();
    if p.status == "paid" && state != "paid" {
        return "paid".into();
    }
    if !can_transition(&p.status, state) {
        return p.status.clone();
    }
    p.status = state.to_string();
    if !txn_id.is_empty() {
        p.gateway_txn_id = txn_id.to_string();
    }
    if risky {
        p.risky = true;
    }
    if !raw.is_empty() {
        p.raw_summary = clean(raw, 500);
    }
    if state == "paid" && p.paid_at == 0 {
        p.paid_at = now_ms();
    }
    save_payment(&p).await;

    // Mirror onto the order, unless a newer attempt already paid it.
    for _ in 0..2 {
        let Some(mut order) = orders::find(&p.order_id).await else { break };
        let info = order.payment.get_or_insert_with(Default::default);
        if info.state == "paid" && state != "paid" {
            break;
        }
        info.gateway = p.gateway.clone();
        info.state = state.to_string();
        if state == "pending" {
            info.transaction_id.clear();
            info.risky = false;
        }
        info.payment_id = p.id.clone();
        info.expires_at = p.expires_at;
        if risky {
            info.risky = true;
        }
        if !p.gateway_txn_id.is_empty() {
            info.transaction_id = p.gateway_txn_id.clone();
        }
        if state == "paid" {
            info.status = "verified".into();
            info.paid_amount = p.amount;
            info.paid_at = p.paid_at;
            info.verified_at = p.paid_at;
            info.verified_by = Actor { id: "gateway".into(), name: gateway_name(&p.gateway).into(), role: "system".into() };
        }
        order.payment_method = format!("online-{}", p.gateway);
        match orders::save(&mut order).await {
            Ok(()) => break,
            Err(_) => continue, // version conflict: reload and retry once
        }
    }
    state.to_string()
}

/// Start (or retry) an online payment for an order. The caller proves the order is
/// theirs with the order phone, a signed-in owner session, or staff.
pub async fn start(order_id: &str, gateway: &str, phone: &str, headers: Option<&HeaderMap>) -> Result<StartPaymentResult, String> {
    let gateway = gateway.trim().to_lowercase();
    if !GATEWAYS.contains(&gateway.as_str()) {
        return Err(format!("Unknown gateway: {gateway}"));
    }
    let pay_settings = settings::load_payment().await.map_err(|e| e.to_string())?;
    let g = configured(&pay_settings, &gateway)?.clone();
    if g.visibility == "nowhere" {
        return Err(format!("gateway not configured: {} is not shown to shoppers. Set its visibility in Payment settings.", gateway_name(&gateway)));
    }
    let order = orders::find(order_id.trim()).await.ok_or("Order not found")?;
    let user = super::auth::current_user().await;
    let owns = user.as_ref().map(|u| u.is_staff() || (!order.customer_id.is_empty() && u.id == order.customer_id)).unwrap_or(false);
    if !owns && phone_key(phone) != order.phone_digits {
        return Err("Order not found".into());
    }
    if order.status == "Cancelled" {
        return Err("This order was cancelled. Please place a new order.".into());
    }
    if order.status == "Delivered" {
        return Err("This order is already delivered.".into());
    }
    // Online payment only for orders placed as online: a COD/manual order
    // must not also collect online (double payment), and an abandoned attempt
    // must not make a COD order expiry-sweep eligible. Staff may convert.
    let is_staff = user.as_ref().map(|u| u.is_staff()).unwrap_or(false);
    if !is_staff && !order.payment_method.starts_with("online-") {
        return Err("This order was not placed with online payment.".into());
    }
    // Gateway must be visible where the order came from.
    let want = if order.source.starts_with("landing:") { "landing" } else { "checkout" };
    if !is_staff && g.visibility != want {
        return Err(format!("gateway not configured: {} is not shown for this order.", gateway_name(&gateway)));
    }
    if let Some(info) = &order.payment {
        if info.state == "paid" || info.status == "verified" {
            return Err("This order is already paid.".into());
        }
    }
    let amount = amount_for(order.total, order.delivery_fee, &pay_settings.pay_mode);
    if amount <= 0 {
        return Err("Nothing to pay online for this order.".into());
    }
    let now = now_ms();
    let payment = Payment {
        id: new_id(),
        order_id: order.order_id.clone(),
        gateway: gateway.clone(),
        mode: g.mode.clone(),
        amount,
        status: "pending".into(),
        expires_at: now + pay_settings.unpaid_expiry_minutes.max(1) * 60_000,
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    col::<Payment>(PAYMENTS).insert_one(&payment).await.map_err(|e| e.to_string())?;
    // Point the order at this attempt before leaving for the gateway, so the expiry
    // sweep and the account page see the pending state even if the tab closes.
    settle(&payment, "pending", "", false, "").await;

    let site = site_url(headers);
    let created = match gateway.as_str() {
        "bkash" => bkash_create(&g, &order, &payment, &site).await,
        "sslcommerz" => ssl_create(&g, &order, &payment, &site).await,
        _ => nagad_create(&g, &order, &payment, &site).await,
    };
    match created {
        Ok((redirect_url, reference, raw)) => {
            let mut p = payment.clone();
            p.gateway_ref = reference;
            p.raw_summary = raw;
            save_payment(&p).await;
            Ok(StartPaymentResult { order_id: order.order_id, payment_id: payment.id, gateway, amount, redirect_url })
        }
        Err(e) => {
            settle(&payment, "failed", "", false, &e).await;
            Err(e)
        }
    }
}

fn result_redirect(order_id: &str, state: &str) -> String {
    format!("/payment/result?order={order_id}&status={state}")
}

/// GET /api/payments/bkash/callback?paymentID=&status=success|failure|cancel
pub async fn bkash_callback(params: &HashMap<String, String>) -> String {
    let reference = params.get("paymentID").cloned().unwrap_or_default();
    let Some(payment) = payment_by_ref("bkash", &reference).await else {
        return result_redirect("", "failed");
    };
    if payment.status == "paid" {
        return result_redirect(&payment.order_id, "paid");
    }
    match bkash_callback_outcome(params.get("status").map(String::as_str).unwrap_or("")) {
        "execute" => match gateway_settings("bkash").await {
            Ok(g) => match bkash_settle(&g, &payment).await {
                Ok((state, txn, raw)) => result_redirect(&payment.order_id, &settle(&payment, &state, &txn, false, &raw).await),
                Err(e) => {
                    eprintln!("bkash callback settle failed {}: {e}", payment.id);
                    result_redirect(&payment.order_id, "pending")
                }
            },
            Err(_) => result_redirect(&payment.order_id, "pending"),
        },
        _ => {
            let raw = summary_map(params, &["paymentID", "status"]);
            result_redirect(&payment.order_id, &settle(&payment, "failed", "", false, &raw).await)
        }
    }
}

/// GET /api/payments/nagad/callback?payment_ref_id=&status=&order_id=
pub async fn nagad_callback(params: &HashMap<String, String>) -> String {
    let reference = params
        .get("payment_ref_id")
        .or_else(|| params.get("paymentRefId"))
        .or_else(|| params.get("payment_reference_id"))
        .cloned()
        .unwrap_or_default();
    let payment = match payment_by_ref("nagad", &reference).await {
        Some(p) => Some(p),
        None => match params.get("order_id") {
            Some(id) => payment_by_id(id).await.filter(|p| p.gateway == "nagad"),
            None => None,
        },
    };
    let Some(payment) = payment else { return result_redirect("", "failed") };
    if payment.status == "paid" {
        return result_redirect(&payment.order_id, "paid");
    }
    // Never trust the callback status alone: verify with Nagad server-side.
    match gateway_settings("nagad").await {
        Ok(g) => match nagad_verify(&g, &payment).await {
            Ok((state, txn, raw)) => result_redirect(&payment.order_id, &settle(&payment, &state, &txn, false, &raw).await),
            Err(e) => {
                eprintln!("nagad callback verify failed {}: {e}", payment.id);
                result_redirect(&payment.order_id, "pending")
            }
        },
        Err(_) => result_redirect(&payment.order_id, "pending"),
    }
}

/// POST /api/payments/sslcommerz/ipn|success|fail|cancel (form body).
/// Returns the redirect for browser returns; IPN callers ignore it and answer 200.
pub async fn ssl_callback(kind: &str, params: &HashMap<String, String>) -> String {
    let tran_id = params.get("tran_id").cloned().unwrap_or_default();
    let Some(mut payment) = payment_by_id(&tran_id).await.filter(|p| p.gateway == "sslcommerz") else {
        return result_redirect("", "failed");
    };
    if payment.status == "paid" {
        return result_redirect(&payment.order_id, "paid");
    }
    if matches!(kind, "fail" | "cancel") {
        let raw = summary_map(params, &["tran_id", "status", "error"]);
        return result_redirect(&payment.order_id, &settle(&payment, "failed", "", false, &raw).await);
    }
    let val_id = params.get("val_id").cloned().unwrap_or_default();
    if !val_id.is_empty() && payment.val_id != val_id {
        payment.val_id = val_id.clone();
        save_payment(&payment).await;
    }
    match gateway_settings("sslcommerz").await {
        Ok(g) => match ssl_validate(&g, &payment, &val_id).await {
            Ok((state, txn, risky, _found_val, raw)) => {
                result_redirect(&payment.order_id, &settle(&payment, &state, &txn, risky, &raw).await)
            }
            Err(e) => {
                eprintln!("sslcommerz {kind} validation failed {}: {e}", payment.id);
                result_redirect(&payment.order_id, "pending")
            }
        },
        Err(_) => result_redirect(&payment.order_id, "pending"),
    }
}

async fn gateway_settings(gateway: &str) -> Result<GatewaySettings, String> {
    let pay = settings::load_payment().await.map_err(|e| e.to_string())?;
    Ok(configured(&pay, gateway)?.clone())
}

/// Current state view for an order (result page / retry UI), phone-checked by caller.
pub fn state_view(order: &Order, payment: Option<&Payment>) -> PaymentStateView {
    let info = order.payment.clone().unwrap_or_default();
    PaymentStateView {
        order_id: order.order_id.clone(),
        gateway: if info.gateway.is_empty() { payment.map(|p| p.gateway.clone()).unwrap_or_default() } else { info.gateway.clone() },
        state: if info.state.is_empty() { payment.map(|p| p.status.clone()).unwrap_or_default() } else { info.state.clone() },
        amount: payment.map(|p| p.amount).unwrap_or(0),
        paid_amount: info.paid_amount,
        transaction_id: info.transaction_id.clone(),
        risky: info.risky,
        expires_at: info.expires_at,
        message: String::new(),
    }
}

/// Admin "check status": ask the gateway about the latest attempt and settle.
pub async fn check_status(order_id: &str) -> Result<PaymentStateView, String> {
    let order = orders::find(order_id.trim()).await.ok_or("Order not found")?;
    let Some(payment) = latest_payment(&order.order_id).await else {
        let mut v = state_view(&order, None);
        v.message = "No online payment attempt for this order yet.".into();
        return Ok(v);
    };
    if payment.status == "paid" {
        let mut v = state_view(&order, Some(&payment));
        v.message = "Already paid and verified.".into();
        return Ok(v);
    }
    let g = gateway_settings(&payment.gateway).await?;
    let (state, txn, risky, raw) = match payment.gateway.as_str() {
        "bkash" => {
            let (s, t, r) = bkash_settle(&g, &payment).await?;
            (s, t, false, r)
        }
        "sslcommerz" => {
            let (s, t, risky, _v, r) = ssl_validate(&g, &payment, &payment.val_id).await?;
            (s, t, risky, r)
        }
        _ => {
            let (s, t, r) = nagad_verify(&g, &payment).await?;
            (s, t, false, r)
        }
    };
    let settled = settle(&payment, &state, &txn, risky, &raw).await;
    let order = orders::find(&order.order_id).await.unwrap_or(order);
    let payment = payment_by_id(&payment.id).await.unwrap_or(payment);
    let mut v = state_view(&order, Some(&payment));
    v.state = settled.clone();
    v.message = format!("{} reports: {settled}.", gateway_name(&payment.gateway));
    Ok(v)
}

// ---------- connection test (settings page) ----------

/// Honest per-gateway test: bKash really grants a token; Nagad parses both RSA keys
/// and seals/opens a probe payload locally (no Nagad endpoint is hit — Nagad has no
/// credential-only ping); SSLCommerz checks credentials are present and the gateway
/// host answers, without creating a session/charge. Returns (ok, message).
pub async fn run_test(gateway: &str, pay: &PaymentSettings) -> (bool, String) {
    let Some(g) = pay.gateway(gateway) else {
        return (false, "Unknown gateway".into());
    };
    let missing = missing_fields(gateway, g);
    if !missing.is_empty() {
        return (false, format!("Credentials missing for {}: {}. Save them first, then test.", gateway_name(gateway), missing.join(", ")));
    }
    match gateway {
        "bkash" => match bkash_token(g).await {
            Ok(_) => (true, format!("bKash {} token granted. Credentials work.", g.mode)),
            Err(e) => (false, e),
        },
        "nagad" => {
            let private = match nagad_private_key(cred(g, "private_key")) {
                Ok(k) => k,
                Err(e) => return (false, e),
            };
            let pg_public = match nagad_public_key(cred(g, "pg_public_key")) {
                Ok(k) => k,
                Err(e) => return (false, e),
            };
            // Seal with the PG key + sign, and open a self-encrypted probe with the
            // merchant key: proves both keys parse and the crypto path works.
            let probe = json!({ "merchantId": cred(g, "merchant_id"), "probe": true });
            if let Err(e) = nagad_seal(&pg_public, &private, &probe) {
                return (false, e);
            }
            let self_sealed = rsa::RsaPublicKey::from(&private)
                .encrypt(&mut rand::rngs::OsRng, rsa::Pkcs1v15Encrypt, probe.to_string().as_bytes())
                .map(|b| B64.encode(b));
            match self_sealed {
                Ok(b64) => match nagad_open(&private, &b64) {
                    Ok(_) => (true, format!(
                        "Nagad keys parse and RSA sign/encrypt/decrypt works ({} mode). Nagad has no credential-only ping, so no Nagad server was contacted; the first real order proves the merchant id/number.",
                        g.mode
                    )),
                    Err(e) => (false, e),
                },
                Err(e) => (false, format!("Nagad key probe failed: {e}")),
            }
        }
        _ => {
            // SSLCommerz: reachability only — a session init would create a payable
            // transaction, so credentials themselves are proven by the first order.
            let url = format!("{}/", ssl_base(&g.mode));
            match client() {
                Ok(c) => match c.get(&url).timeout(Duration::from_secs(10)).send().await {
                    Ok(resp) => (true, format!(
                        "SSLCommerz {} host reachable (HTTP {}) and store credentials are saved. No session was created, so the store id/password are proven by the first real payment.",
                        g.mode,
                        resp.status().as_u16()
                    )),
                    Err(e) => (false, format!("SSLCommerz {} host could not be reached: {}", g.mode, e.without_url())),
                },
                Err(e) => (false, e),
            }
        }
    }
}

// ---------- expiry sweep ----------

/// Cancel unpaid online orders past their expiry and release stock. Guard: only
/// orders whose online payment is still pending/failed, never manually verified,
/// never shipped/delivered/cancelled. Returns how many orders were cancelled.
pub async fn sweep_once() -> usize {
    let now = now_ms();
    let expiry_ms = settings::load_payment().await.map(|s| s.unpaid_expiry_minutes.max(1) * 60_000).unwrap_or(60 * 60_000);
    let candidates = find_vec(
        &col::<Order>(ORDERS),
        doc! { "payment.state": { "$in": ["pending", "failed"] }, "status": { "$nin": ["Cancelled", "Shipped", "Delivered"] } },
        Some(doc! { "created_at": 1 }),
        Some(200),
    )
    .await
    .unwrap_or_default();
    let mut cancelled = 0;
    for mut order in candidates {
        let Some(info) = order.payment.clone() else { continue };
        if info.gateway.is_empty() || info.status == "verified" || info.state == "paid" {
            continue; // manually verified or already paid: never sweep
        }
        let deadline = if info.expires_at > 0 { info.expires_at } else { order.created_at + expiry_ms };
        if deadline > now {
            continue;
        }
        if let Some(p) = latest_payment(&order.order_id).await {
            if p.status == "paid" {
                continue;
            }
            settle(&p, "expired", "", false, "expired by sweep").await;
            // settle() saved its own copy of the order; reload before cancelling.
            if let Some(fresh) = orders::find(&order.order_id).await {
                order = fresh;
            }
        } else if let Some(info) = &mut order.payment {
            info.state = "expired".into();
        }
        let by = Actor { id: "system".into(), name: "Payment expiry".into(), role: "system".into() };
        match orders::change_status(&mut order, "Cancelled", by, "Online payment expired").await {
            Ok(_) => {
                cancelled += 1;
                eprintln!("payment sweep: cancelled unpaid online order {}", order.order_id);
            }
            Err(e) => eprintln!("payment sweep: could not cancel {}: {e}", order.order_id),
        }
    }
    // Attempts left pending on orders cancelled some other way also expire.
    let stale = find_vec(
        &col::<Payment>(PAYMENTS),
        doc! { "status": { "$in": ["pending", "failed"] }, "expires_at": { "$gt": 0, "$lt": now } },
        None,
        Some(200),
    )
    .await
    .unwrap_or_default();
    for p in stale {
        if let Some(order) = orders::find(&p.order_id).await {
            if order.status == "Cancelled" {
                settle(&p, "expired", "", false, "expired by sweep").await;
            }
        }
    }
    cancelled
}

/// Background task started from main: first sweep shortly after boot, then minutely.
pub fn spawn_sweep() {
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            sweep_once().await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts() {
        assert_eq!(amount_for(1000, 70, "full"), 1000);
        assert_eq!(amount_for(1000, 70, "delivery_charge"), 70);
        assert_eq!(amount_for(1000, 0, "delivery_charge"), 1000);
        assert_eq!(amount_for(50, 70, "delivery_charge"), 50);
        assert_eq!(format_amount(123), "123.00");
        assert_eq!(parse_paisa("123"), Some(12300));
        assert_eq!(parse_paisa("123.0"), Some(12300));
        assert_eq!(parse_paisa("123.00"), Some(12300));
        assert_eq!(parse_paisa("123.5"), Some(12350));
        assert_eq!(parse_paisa("123.505"), None);
        assert_eq!(parse_paisa("abc"), None);
        assert_eq!(parse_paisa(""), None);
        assert!(amount_matches("70.00", 70));
        assert!(!amount_matches("70.50", 70));
        assert!(!amount_matches("700.00", 70));
    }

    #[test]
    fn transitions() {
        assert!(can_transition("pending", "paid"));
        assert!(can_transition("pending", "failed"));
        assert!(can_transition("pending", "expired"));
        assert!(can_transition("failed", "paid")); // late verified callback
        assert!(can_transition("expired", "paid"));
        assert!(!can_transition("paid", "failed"));
        assert!(!can_transition("paid", "expired"));
        assert!(can_transition("failed", "expired")); // retry window ran out
        assert!(can_transition("pending", "pending"));
    }

    #[test]
    fn callback_parsing() {
        assert_eq!(bkash_callback_outcome("success"), "execute");
        assert_eq!(bkash_callback_outcome("cancel"), "cancelled");
        assert_eq!(bkash_callback_outcome("failure"), "failed");
        assert_eq!(bkash_callback_outcome(""), "failed");
        assert!(ssl_paid_status("VALID") && ssl_paid_status("VALIDATED"));
        assert!(!ssl_paid_status("FAILED") && !ssl_paid_status("UNATTEMPTED"));
        assert!(nagad_paid_status("Success") && nagad_paid_status("SUCCESS"));
        assert!(!nagad_paid_status("Aborted"));
        assert_eq!(bkash_base("sandbox"), "https://tokenized.sandbox.bka.sh/v1.2.0-beta");
        assert_eq!(bkash_base("live"), "https://tokenized.pay.bka.sh/v1.2.0-beta");
        assert_eq!(ssl_base("live"), "https://securepay.sslcommerz.com");
        assert!(nagad_base("sandbox").contains("sandbox.mynagad.com"));
        // 2026-12-29 17:44 Dhaka = 11:44 UTC.
        assert_eq!(nagad_datetime(1798544640000).len(), 14);
    }

    #[test]
    fn bkash_completed_checks_amount() {
        let v = json!({ "transactionStatus": "Completed", "trxID": "ABC123", "amount": "70.00" });
        assert_eq!(bkash_completed(&v, 70).unwrap().0, "paid");
        assert_eq!(bkash_completed(&v, 71).unwrap().0, "failed");
        let v = json!({ "transactionStatus": "Initiated" });
        assert!(bkash_completed(&v, 70).is_none());
    }

    #[test]
    fn nagad_rsa_roundtrip_and_bare_base64_keys() {
        use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey};
        let private = rsa::RsaPrivateKey::new(&mut rand::rngs::OsRng, 1024).unwrap();
        let public = rsa::RsaPublicKey::from(&private);
        // Bare base64 (no PEM headers), as Nagad hands keys over.
        let priv_b64 = B64.encode(private.to_pkcs8_der().unwrap().as_bytes());
        let pub_b64 = B64.encode(public.to_public_key_der().unwrap().as_bytes());
        let parsed_priv = nagad_private_key(&priv_b64).unwrap();
        let parsed_pub = nagad_public_key(&pub_b64).unwrap();
        let payload = json!({ "merchantId": "123", "orderId": "abc", "amount": "70.00" });
        let (sensitive, signature) = nagad_seal(&parsed_pub, &parsed_priv, &payload).unwrap();
        assert_eq!(nagad_open(&parsed_priv, &sensitive).unwrap(), payload);
        // Signature verifies against the public key.
        use sha2::{Digest, Sha256};
        let sig = B64.decode(signature).unwrap();
        parsed_pub
            .verify(rsa::Pkcs1v15Sign::new::<Sha256>(), &Sha256::digest(payload.to_string().as_bytes()), &sig)
            .unwrap();
        assert!(nagad_private_key("not-a-key").is_err());
        assert!(nagad_public_key("not-a-key").is_err());
    }

    #[test]
    fn summary_hides_unlisted_fields() {
        let v = json!({ "status": "VALID", "store_passwd": "secret", "amount": "70.00" });
        let s = summary(&v, &["status", "amount"]);
        assert_eq!(s, "status=VALID amount=70.00");
    }
}
