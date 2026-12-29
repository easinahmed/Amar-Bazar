//! JWT sessions (HttpOnly cookie or Bearer header), bcrypt passwords, role guards.
//! Like the original: a token carries the account's `tv` (token version); bumping it revokes them all.

use super::db::{col, USERS};
use crate::model::PublicUser;
use axum::http::{header, HeaderMap, HeaderValue};
use bson::doc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const SESSION_DAYS: i64 = 7;

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UserDoc {
    #[serde(rename = "_id")]
    pub id: String,
    pub full_name: String,
    pub email: String,
    pub password_hash: String,
    pub phone: String,
    pub address: String,
    pub role: String,
    pub is_active: bool,
    /// Bumped on password change, role change, block and team removal: revokes every session.
    pub token_version: i64,
    pub created_at: i64,
    /// When panel access was removed from the Team page (0 = never / restored).
    pub removed_at: i64,
    #[serde(default = "yes")]
    pub notify_new_order: bool,
    #[serde(default = "yes")]
    pub notify_task: bool,
    #[serde(default = "yes")]
    pub notify_message: bool,
    /// Confirmed via verification link or Google sign-in.
    #[serde(default)]
    pub email_verified: bool,
    /// Google account id (`sub`) when signed in with Google; empty otherwise.
    #[serde(default)]
    pub google_id: String,
}

impl Default for UserDoc {
    fn default() -> Self {
        Self {
            id: String::new(),
            full_name: String::new(),
            email: String::new(),
            password_hash: String::new(),
            phone: String::new(),
            address: String::new(),
            role: String::new(),
            is_active: false,
            token_version: 0,
            created_at: 0,
            removed_at: 0,
            notify_new_order: true,
            notify_task: true,
            notify_message: true,
            email_verified: false,
            google_id: String::new(),
        }
    }
}

impl UserDoc {
    pub fn public(&self) -> PublicUser {
        PublicUser {
            id: self.id.clone(),
            full_name: self.full_name.clone(),
            email: self.email.clone(),
            phone: self.phone.clone(),
            address: self.address.clone(),
            role: self.role.clone(),
            is_active: self.is_active,
            created_at: self.created_at,
            notify_new_order: self.notify_new_order,
            notify_task: self.notify_task,
            notify_message: self.notify_message,
            email_verified: self.email_verified,
        }
    }
    pub fn is_staff(&self) -> bool {
        self.role == "admin" || self.role == "moderator"
    }
}

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    /// Token version; tokens issued before this claim existed count as version 0.
    #[serde(default)]
    tv: i64,
    exp: usize,
}

fn secret() -> &'static [u8] {
    static S: OnceLock<Vec<u8>> = OnceLock::new();
    S.get_or_init(|| match std::env::var("JWT_SECRET") {
        Ok(s) if s.len() >= 32 => s.into_bytes(),
        _ => {
            // Dev fallback: sessions end on every restart. Set JWT_SECRET (32+ chars) in production.
            eprintln!("WARNING: JWT_SECRET missing or shorter than 32 chars; using a random per-run secret");
            (0..48).map(|_| rand::random::<u8>()).collect()
        }
    })
}

pub fn issue_token(user: &UserDoc) -> String {
    let exp = (chrono::Utc::now().timestamp() + SESSION_DAYS * 86400) as usize;
    let claims = Claims { sub: user.id.clone(), tv: user.token_version, exp };
    encode(&Header::default(), &claims, &EncodingKey::from_secret(secret())).expect("jwt encodes")
}

pub fn hash_password(pw: &str) -> String {
    bcrypt::hash(pw, 10).expect("bcrypt hashes")
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    !hash.is_empty() && bcrypt::verify(pw, hash).unwrap_or(false)
}

fn token_from(headers: &HeaderMap) -> Option<String> {
    if let Some(b) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) {
        return Some(b.to_string());
    }
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix("token=").map(str::to_string))
}

/// The signed-in, active, non-revoked account behind these headers.
pub async fn user_from_headers(headers: &HeaderMap) -> Option<UserDoc> {
    let token = token_from(headers)?;
    let data = decode::<Claims>(&token, &DecodingKey::from_secret(secret()), &Validation::default()).ok()?;
    let user = col::<UserDoc>(USERS).find_one(doc! { "_id": &data.claims.sub }).await.ok()??;
    (user.is_active && user.token_version == data.claims.tv).then_some(user)
}

pub async fn current_user() -> Option<UserDoc> {
    let headers: HeaderMap = leptos_axum::extract().await.ok()?;
    user_from_headers(&headers).await
}

pub async fn require_user() -> Result<UserDoc, ServerFnError> {
    current_user().await.ok_or_else(|| ServerFnError::new("Please sign in"))
}

pub async fn require_staff() -> Result<UserDoc, ServerFnError> {
    let u = require_user().await?;
    if u.is_staff() { Ok(u) } else { Err(ServerFnError::new("Admin access required")) }
}

pub async fn require_admin() -> Result<UserDoc, ServerFnError> {
    let u = require_user().await?;
    if u.role == "admin" { Ok(u) } else { Err(ServerFnError::new("Only an admin can do this")) }
}

fn set_cookie(value: String) {
    if let Some(resp) = use_context::<leptos_axum::ResponseOptions>() {
        if let Ok(v) = HeaderValue::from_str(&value) {
            resp.append_header(header::SET_COOKIE, v);
        }
    }
}

/// The Set-Cookie value for a fresh session (also used by the plain-form
/// admin login route, which sets it on a redirect response).
pub fn session_cookie(user: &UserDoc) -> String {
    let secure = if std::env::var("COOKIE_SECURE").as_deref() == Ok("1") { "; Secure" } else { "" };
    format!("token={}; HttpOnly; Path=/; Max-Age={}; SameSite=Lax{secure}", issue_token(user), SESSION_DAYS * 86400)
}

pub fn start_session(user: &UserDoc) {
    set_cookie(session_cookie(user));
}

pub fn end_session() {
    set_cookie("token=; HttpOnly; Path=/; Max-Age=0; SameSite=Lax".into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_roundtrip_and_cookie_parsing() {
        let u = UserDoc { id: "abc".into(), token_version: 3, ..Default::default() };
        let t = issue_token(&u);
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_str(&format!("lang=bn; token={t}")).unwrap());
        assert_eq!(token_from(&h).as_deref(), Some(t.as_str()));
        let c = decode::<Claims>(&t, &DecodingKey::from_secret(secret()), &Validation::default()).unwrap().claims;
        assert_eq!((c.sub.as_str(), c.tv), ("abc", 3));
        assert!(verify_password("secret123", &hash_password("secret123")));
        assert!(!verify_password("x", ""));
    }
}
