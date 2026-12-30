use crate::model::PublicUser;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

/// The signed-in account, if any.
#[server(input = Json)]
pub async fn me() -> Result<Option<PublicUser>, ServerFnError> {
    Ok(crate::server::auth::current_user().await.map(|u| u.public()))
}

#[server(input = Json)]
pub async fn login(email: String, password: String) -> Result<PublicUser, ServerFnError> {
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let user = col::<UserDoc>(USERS)
        .find_one(bson::doc! { "email": email.trim().to_lowercase() })
        .await
        .map_err(super::db_err)?;
    let Some(user) = user.filter(|u| verify_password(&password, &u.password_hash)) else {
        return Err(super::err("Invalid email or password"));
    };
    if !user.is_active {
        return Err(super::err("Your account has been disabled. Please contact support."));
    }
    start_session(&user);
    Ok(user.public())
}

#[server(input = Json)]
pub async fn logout() -> Result<(), ServerFnError> {
    crate::server::auth::end_session();
    Ok(())
}

#[server(input = Json)]
pub async fn register(full_name: String, email: String, password: String, phone: String) -> Result<PublicUser, ServerFnError> {
    use crate::rules::*;
    use crate::server::auth::*;
    use crate::server::db::{col, new_id, now_ms, USERS};
    let email = email.trim().to_lowercase();
    if full_name.trim().is_empty() || !is_email(&email) {
        return Err(super::err("Enter your name and a valid email address"));
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(super::err(format!("Password must be at least {MIN_PASSWORD} characters")));
    }
    if !phone.trim().is_empty() && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX), or leave it empty"));
    }
    let users = col::<UserDoc>(USERS);
    if users.find_one(bson::doc! { "email": &email }).await.map_err(super::db_err)?.is_some() {
        return Err(super::err("An account with this email already exists"));
    }
    let user = UserDoc {
        id: new_id(),
        full_name: clean(&full_name, 100),
        email,
        password_hash: hash_password(&password),
        phone: clean(&phone, 20),
        role: "customer".into(),
        is_active: true,
        created_at: now_ms(),
        ..Default::default()
    };
    users.insert_one(&user).await.map_err(super::db_err)?;
    start_session(&user);
    // Verification link, best-effort: signup succeeds whether email works or not.
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        let user = user.clone();
        handle.spawn(async move {
            let _ = issue_auth_link(&user, "verify").await;
        });
    }
    Ok(user.public())
}

#[server(input = Json)]
pub async fn update_profile(full_name: String, phone: String, address: String) -> Result<PublicUser, ServerFnError> {
    use crate::rules::{clean, valid_mobile};
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    if !phone.trim().is_empty() && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX), or leave it empty"));
    }
    let mut u = require_user().await?;
    if !full_name.trim().is_empty() {
        u.full_name = clean(&full_name, 100);
    }
    u.phone = clean(&phone, 20);
    u.address = clean(&address, 300);
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &u.id }, bson::doc! { "$set": { "full_name": &u.full_name, "phone": &u.phone, "address": &u.address } })
        .await
        .map_err(super::db_err)?;
    Ok(u.public())
}

/// Changing the password ends every other session (token version bump) and renews this one.
#[server(input = Json)]
pub async fn change_password(current: String, new_password: String) -> Result<(), ServerFnError> {
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let mut u = require_user().await?;
    if !verify_password(&current, &u.password_hash) {
        return Err(super::err("Your current password is wrong"));
    }
    if new_password.chars().count() < crate::rules::MIN_PASSWORD {
        return Err(super::err("Password must be at least 8 characters"));
    }
    u.password_hash = hash_password(&new_password);
    u.token_version += 1;
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &u.id }, bson::doc! { "$set": { "password_hash": &u.password_hash, "token_version": u.token_version } })
        .await
        .map_err(super::db_err)?;
    start_session(&u);
    Ok(())
}

/// Renames the signed-in account only (Settings account card); phone/address untouched.
#[server(input = Json)]
pub async fn update_name(full_name: String) -> Result<PublicUser, ServerFnError> {
    use crate::rules::clean;
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let mut u = require_user().await?;
    if full_name.trim().is_empty() {
        return Err(super::err("Name is required"));
    }
    u.full_name = clean(&full_name, 100);
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &u.id }, bson::doc! { "$set": { "full_name": &u.full_name } })
        .await
        .map_err(super::db_err)?;
    Ok(u.public())
}

// ---------- Phase 10: password reset, email verification, Google ----------

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AuthLinkResult {
    pub message: String,
    /// False when SMTP is not configured: the link was logged server-side only.
    pub email_sent: bool,
}

/// Whether the Google sign-in button should show (env-gated).
#[server(input = Json)]
pub async fn google_enabled() -> Result<bool, ServerFnError> {
    Ok(crate::server::routes::google_configured())
}

#[cfg(feature = "ssr")]
fn public_base() -> String {
    for key in ["APP_URL", "SITE_URL"] {
        if let Ok(url) = std::env::var(key) {
            let url = url.trim().trim_end_matches('/');
            if !url.is_empty() {
                return url.to_string();
            }
        }
    }
    String::new()
}

/// Creates a single-use emailed token (only its SHA-256 hash is stored) and sends
/// the link. Unconfigured email: the link goes to the server log only, and the
/// result says so honestly instead of pretending it was emailed.
#[cfg(feature = "ssr")]
pub(crate) async fn issue_auth_link(user: &crate::server::auth::UserDoc, kind: &str) -> AuthLinkResult {
    use crate::model::AuthToken;
    use crate::server::db::{col, new_id, now_ms, AUTH_TOKENS};
    use sha2::Digest;
    let raw: [u8; 32] = rand::random();
    let token = crate::server::push::b64url(&raw);
    let token_hash = hex::encode(sha2::Sha256::digest(token.as_bytes()));
    let now = now_ms();
    let doc = AuthToken {
        id: new_id(),
        user_id: user.id.clone(),
        email: user.email.clone(),
        kind: kind.to_string(),
        token_hash,
        expires_at: now + if kind == "reset" { 3600_000 } else { 24 * 3600_000 },
        used_at: 0,
        created_at: now,
    };
    if let Err(e) = col::<AuthToken>(AUTH_TOKENS).insert_one(&doc).await {
        eprintln!("auth token insert failed ({kind}): {e}");
        return AuthLinkResult { message: "Something went wrong. Please try again.".into(), email_sent: false };
    }
    let (path, subject, intro) = if kind == "reset" {
        ("/reset-password", "Reset your Amar Bazar password", "Use this link within 1 hour to set a new password:")
    } else {
        ("/verify-email", "Verify your Amar Bazar email", "Use this link within 24 hours to verify your email address:")
    };
    let link = format!("{}{path}?token={token}", public_base());
    let settings = crate::server::notifications::load_settings().await;
    let outcome = crate::server::email::send_email(
        &settings,
        &user.email,
        subject,
        &format!("Hello {},\n\n{intro}\n{link}\n\nIf you did not ask for this, ignore this email.\n\nAmar Bazar", user.full_name),
        if kind == "reset" { "password_reset" } else { "email_verify" },
    )
    .await;
    if outcome.sent() {
        AuthLinkResult { message: format!("Link sent to {}", user.email), email_sent: true }
    } else {
        // Server log only — never returned to the browser.
        eprintln!("auth link for {} ({kind}, email {}): {link}", user.email, outcome.status);
        AuthLinkResult {
            message: "Email sending is not set up on this shop yet, so the link could not be emailed. Please contact the shop for help.".into(),
            email_sent: false,
        }
    }
}

/// Finds and burns a token; returns its user id. Expired/used/unknown all read the same.
#[cfg(feature = "ssr")]
async fn consume_auth_token(token: &str, kind: &str) -> Result<String, ServerFnError> {
    use crate::model::AuthToken;
    use crate::server::db::{col, now_ms, AUTH_TOKENS};
    use sha2::Digest;
    let token_hash = hex::encode(sha2::Sha256::digest(token.trim().as_bytes()));
    let doc = col::<AuthToken>(AUTH_TOKENS)
        .find_one(bson::doc! { "token_hash": &token_hash, "kind": kind })
        .await
        .map_err(super::db_err)?;
    let Some(doc) = doc.filter(|d| d.used_at == 0 && d.expires_at > now_ms()) else {
        return Err(super::err("This link is invalid or has expired. Ask for a new one."));
    };
    col::<AuthToken>(AUTH_TOKENS)
        .update_one(bson::doc! { "_id": &doc.id }, bson::doc! { "$set": { "used_at": now_ms() } })
        .await
        .map_err(super::db_err)?;
    Ok(doc.user_id)
}

/// Always answers the same way, account or not (no email enumeration). Rate
/// limited to 3 reset links per email per hour, silently.
#[server(input = Json)]
pub async fn forgot_password(email: String) -> Result<AuthLinkResult, ServerFnError> {
    use crate::model::AuthToken;
    use crate::server::auth::UserDoc;
    use crate::server::db::{col, now_ms, AUTH_TOKENS, USERS};
    let email = email.trim().to_lowercase();
    let generic = AuthLinkResult {
        message: "If an account exists for this email, a password reset link is on its way.".into(),
        email_sent: true,
    };
    if !crate::rules::is_email(&email) {
        return Ok(generic);
    }
    let recent = col::<AuthToken>(AUTH_TOKENS)
        .count_documents(bson::doc! { "email": &email, "kind": "reset", "created_at": { "$gt": now_ms() - 3600_000 } })
        .await
        .map_err(super::db_err)?;
    if recent >= 3 {
        return Ok(generic);
    }
    let user = col::<UserDoc>(USERS).find_one(bson::doc! { "email": &email }).await.map_err(super::db_err)?;
    match user.filter(|u| u.is_active && !u.password_hash.is_empty()) {
        Some(user) => {
            let result = issue_auth_link(&user, "reset").await;
            // Keep the generic wording; only the honest email_sent flag differs.
            Ok(AuthLinkResult { message: generic.message, email_sent: result.email_sent })
        }
        None => Ok(generic),
    }
}

#[server(input = Json)]
pub async fn reset_password(token: String, new_password: String) -> Result<(), ServerFnError> {
    use crate::server::auth::*;
    use crate::server::db::{col, now_ms, AUTH_TOKENS, USERS};
    if new_password.chars().count() < crate::rules::MIN_PASSWORD {
        return Err(super::err("Password must be at least 8 characters"));
    }
    let user_id = consume_auth_token(&token, "reset").await?;
    let user = col::<UserDoc>(USERS).find_one(bson::doc! { "_id": &user_id }).await.map_err(super::db_err)?;
    let Some(mut user) = user.filter(|u| u.is_active) else {
        return Err(super::err("This link is invalid or has expired. Ask for a new one."));
    };
    user.password_hash = hash_password(&new_password);
    user.token_version += 1; // every old session dies with the old password
    col::<UserDoc>(USERS)
        .update_one(
            bson::doc! { "_id": &user.id },
            bson::doc! { "$set": { "password_hash": &user.password_hash, "token_version": user.token_version } },
        )
        .await
        .map_err(super::db_err)?;
    // Burn any other outstanding reset links for this account.
    let _ = col::<crate::model::AuthToken>(AUTH_TOKENS)
        .update_many(
            bson::doc! { "user_id": &user.id, "kind": "reset", "used_at": 0 },
            bson::doc! { "$set": { "used_at": now_ms() } },
        )
        .await;
    Ok(())
}

#[server(input = Json)]
pub async fn verify_email(token: String) -> Result<(), ServerFnError> {
    use crate::server::db::{col, USERS};
    let user_id = consume_auth_token(&token, "verify").await?;
    col::<crate::server::auth::UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &user_id }, bson::doc! { "$set": { "email_verified": true } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

/// Signed-in customer asks for a fresh verification link.
#[server(input = Json)]
pub async fn resend_verification() -> Result<AuthLinkResult, ServerFnError> {
    let user = crate::server::auth::require_user().await?;
    if user.email_verified {
        return Ok(AuthLinkResult { message: "Your email is already verified.".into(), email_sent: true });
    }
    Ok(issue_auth_link(&user, "verify").await)
}
