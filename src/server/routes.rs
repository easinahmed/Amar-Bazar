//! Plain HTTP routes that server functions do not fit: multipart image upload and CSV download.

use super::auth::user_from_headers;
use super::db::{col, find_vec, FINANCE_ENTRIES, ORDERS};
use crate::api::finance::EntryQuery;
use crate::api::orders::OrderQuery;
use crate::model::{FinanceEntry, Order};
use crate::rules;
use axum::extract::{Form, Multipart, Query};
use std::collections::HashMap;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;

const MAX_UPLOAD: usize = 10 * 1024 * 1024;
const TYPES: [&str; 4] = ["image/jpeg", "image/jpg", "image/png", "image/webp"];

#[derive(serde::Deserialize)]
pub struct UploadTo {
    folder: String,
}

fn fail(code: StatusCode, msg: &str) -> Response {
    (code, Json(serde_json::json!({ "message": msg }))).into_response()
}

/// POST /api/upload?folder=products|categories|brands|reviews|combos|cms|heroes|landing|notifications, multipart field "file".
/// Staff may upload anywhere; a signed-in customer only review photos.
pub async fn upload(headers: HeaderMap, Query(to): Query<UploadTo>, mut form: Multipart) -> Response {
    let Some(user) = user_from_headers(&headers).await else { return fail(StatusCode::UNAUTHORIZED, "Please sign in") };
    if !matches!(to.folder.as_str(), "products" | "categories" | "brands" | "reviews" | "combos" | "cms" | "heroes" | "landing" | "notifications") {
        return fail(StatusCode::BAD_REQUEST, "Unknown upload folder");
    }
    if to.folder != "reviews" && !user.is_staff() {
        return fail(StatusCode::FORBIDDEN, "Admin access required");
    }
    let field = match form.next_field().await {
        Ok(Some(f)) => f,
        _ => return fail(StatusCode::BAD_REQUEST, "Choose an image"),
    };
    let mime = field.content_type().unwrap_or("").to_string();
    if !TYPES.contains(&mime.as_str()) {
        return fail(StatusCode::BAD_REQUEST, "Only JPEG, PNG, and WEBP images are allowed");
    }
    let name = field.file_name().unwrap_or("image").to_string();
    let bytes = match field.bytes().await {
        Ok(b) if b.len() <= MAX_UPLOAD => b.to_vec(),
        Ok(_) => return fail(StatusCode::PAYLOAD_TOO_LARGE, "Images can be at most 10 MB"),
        Err(_) => return fail(StatusCode::BAD_REQUEST, "Upload failed"),
    };
    match super::cloudinary::upload(bytes, name, mime, &format!("amar-bazar/{}", to.folder)).await {
        Ok(url) => Json(serde_json::json!({ "url": url })).into_response(),
        Err(e) => fail(StatusCode::SERVICE_UNAVAILABLE, &e),
    }
}

/// GET /api/orders/export.csv with the order list's filters. BOM so Excel reads Bangla.
pub async fn export_csv(headers: HeaderMap, Query(q): Query<OrderQuery>) -> Response {
    match user_from_headers(&headers).await {
        Some(u) if u.is_staff() => {}
        _ => return fail(StatusCode::FORBIDDEN, "Admin access required"),
    }
    let (_, filter) = super::orders::filters(&q);
    // shortcut: builds the file in memory; stream it if exports grow past tens of thousands of orders.
    let orders = match find_vec(&col::<Order>(ORDERS), filter, Some(super::orders::sort_of(&q.sort)), None).await {
        Ok(o) => o,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let mut body = String::from("\u{FEFF}");
    body += &rules::csv_line(&rules::CSV_HEADER.map(String::from));
    for o in &orders {
        body += &rules::csv_line(&rules::order_csv_row(o));
    }
    let day = rules::dhaka_date(super::db::now_ms());
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"orders-{day}.csv\"")),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    )
        .into_response()
}

/// GET /api/finance/entries.csv with the transaction list's filters. Admin only,
/// like every finance surface (moderators never see the books).
pub async fn export_finance_csv(headers: HeaderMap, Query(q): Query<EntryQuery>) -> Response {
    match user_from_headers(&headers).await {
        Some(u) if u.role == "admin" => {}
        _ => return fail(StatusCode::FORBIDDEN, "Only an admin can do this"),
    }
    let filter = super::finance::entry_filter(&q);
    let entries = match find_vec(
        &col::<FinanceEntry>(FINANCE_ENTRIES),
        filter,
        Some(bson::doc! { "date_ms": -1, "created_at": -1, "_id": -1 }),
        None,
    )
    .await
    {
        Ok(e) => e,
        Err(e) => return fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let names = super::finance::account_names().await;
    let name_of = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
    let mut body = String::from("\u{FEFF}");
    body += &rules::csv_line(
        &["Date (Dhaka)", "Type", "Category", "Account", "To account", "Amount (taka)", "Note", "Source", "Order", "Kind", "Voided", "By"]
            .map(String::from),
    );
    for e in &entries {
        body += &rules::csv_line(&vec![
            rules::dhaka_datetime(e.date_ms),
            e.entry_type.clone(),
            e.category.clone(),
            name_of(&e.account_id),
            name_of(&e.to_account_id),
            e.amount.to_string(),
            e.note.clone(),
            e.source.clone(),
            e.order_id.clone(),
            e.kind.clone(),
            if e.voided { "yes".into() } else { String::new() },
            e.actor.name.clone(),
        ]);
    }
    let day = rules::dhaka_date(super::db::now_ms());
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"finance-entries-{day}.csv\"")),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    )
        .into_response()
}

/// Gateway callbacks (Phase 9). Each verifies server-side in `server::payments`,
/// settles the payment/order, then sends the shopper to /payment/result.
pub async fn bkash_callback(Query(params): Query<HashMap<String, String>>) -> Response {
    axum::response::Redirect::to(&super::payments::bkash_callback(&params).await).into_response()
}

pub async fn nagad_callback(Query(params): Query<HashMap<String, String>>) -> Response {
    axum::response::Redirect::to(&super::payments::nagad_callback(&params).await).into_response()
}

pub async fn ssl_ipn(Form(params): Form<HashMap<String, String>>) -> Response {
    // Server-to-server: settle, then answer plain 200 (no redirect to follow).
    let _ = super::payments::ssl_callback("ipn", &params).await;
    (StatusCode::OK, "OK").into_response()
}

pub async fn ssl_success(Form(params): Form<HashMap<String, String>>) -> Response {
    axum::response::Redirect::to(&super::payments::ssl_callback("success", &params).await).into_response()
}

pub async fn ssl_fail(Form(params): Form<HashMap<String, String>>) -> Response {
    axum::response::Redirect::to(&super::payments::ssl_callback("fail", &params).await).into_response()
}

pub async fn ssl_cancel(Form(params): Form<HashMap<String, String>>) -> Response {
    axum::response::Redirect::to(&super::payments::ssl_callback("cancel", &params).await).into_response()
}

// ---------- Admin sign-in (plain form, no hydration needed) ----------

#[derive(serde::Deserialize)]
pub struct AdminLoginForm {
    email: String,
    password: String,
}

/// POST /api/admin-login — the admin sign-in form posts here directly instead
/// of calling the `login` server function from hydrated WASM. The form is
/// server-rendered and clickable long before the multi-MB WASM bundle loads
/// (especially over a slow proxy); a submit in that window used to fall back
/// to a native GET reload of /admin with no credentials sent, landing the
/// user back on the sign-in page with no error. A plain form POST works
/// with or without hydration: success sets the session cookie and redirects
/// to /admin (SSR then renders the dashboard), failure redirects back with
/// ?error= so the page can say what went wrong.
pub async fn admin_login(Form(form): Form<AdminLoginForm>) -> Response {
    use super::auth::{session_cookie, verify_password, UserDoc};
    use super::db::{col, USERS};
    let back = |err: &str| axum::response::Redirect::to(&format!("/admin?error={err}")).into_response();
    let user = col::<UserDoc>(USERS)
        .find_one(bson::doc! { "email": form.email.trim().to_lowercase() })
        .await
        .ok()
        .flatten()
        .filter(|u| verify_password(&form.password, &u.password_hash));
    let Some(user) = user else { return back("invalid") };
    if !user.is_active {
        return back("disabled");
    }
    let mut resp = axum::response::Redirect::to("/admin").into_response();
    if let Ok(v) = axum::http::HeaderValue::from_str(&session_cookie(&user)) {
        resp.headers_mut().append(header::SET_COOKIE, v);
    }
    resp
}

// ---------- Shopper sign-in / sign-up (plain forms, no hydration needed) ----------

#[derive(serde::Deserialize, Default)]
pub struct CustomerAuthForm {
    #[serde(default)]
    full_name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    password: String,
}

fn signed_in_redirect(user: &super::auth::UserDoc) -> Response {
    use super::auth::session_cookie;
    let dest = if user.is_staff() { "/admin" } else { "/account" };
    let mut resp = axum::response::Redirect::to(dest).into_response();
    if let Ok(v) = axum::http::HeaderValue::from_str(&session_cookie(user)) {
        resp.headers_mut().append(header::SET_COOKIE, v);
    }
    resp
}

/// POST /api/customer-login — same pre-hydration reason as admin_login: the
/// shop /login form must work before the WASM bundle loads.
pub async fn customer_login(Form(form): Form<CustomerAuthForm>) -> Response {
    use super::auth::{verify_password, UserDoc};
    use super::db::{col, USERS};
    let back = |err: &str| axum::response::Redirect::to(&format!("/login?error={err}")).into_response();
    let user = col::<UserDoc>(USERS)
        .find_one(bson::doc! { "email": form.email.trim().to_lowercase() })
        .await
        .ok()
        .flatten()
        .filter(|u| verify_password(&form.password, &u.password_hash));
    let Some(user) = user else { return back("invalid") };
    if !user.is_active {
        return back("disabled");
    }
    signed_in_redirect(&user)
}

/// POST /api/customer-register — plain-form twin of the `register` server fn.
pub async fn customer_register(Form(form): Form<CustomerAuthForm>) -> Response {
    use super::auth::{hash_password, UserDoc};
    use super::db::{col, new_id, now_ms, USERS};
    let back = |err: &str| axum::response::Redirect::to(&format!("/login?mode=signup&error={err}")).into_response();
    let email = form.email.trim().to_lowercase();
    if form.full_name.trim().is_empty() || !rules::is_email(&email) {
        return back("badinput");
    }
    if form.password.chars().count() < rules::MIN_PASSWORD {
        return back("weak");
    }
    if !form.phone.trim().is_empty() && !rules::valid_mobile(&form.phone) {
        return back("badphone");
    }
    let users = col::<UserDoc>(USERS);
    if users.find_one(bson::doc! { "email": &email }).await.ok().flatten().is_some() {
        return back("exists");
    }
    let user = UserDoc {
        id: new_id(),
        full_name: rules::clean(&form.full_name, 100),
        email,
        password_hash: hash_password(&form.password),
        phone: rules::clean(&form.phone, 20),
        role: "customer".into(),
        is_active: true,
        created_at: now_ms(),
        ..Default::default()
    };
    if users.insert_one(&user).await.is_err() {
        return back("failed");
    }
    // Verification link, best-effort (same as the server fn).
    let verify_user = user.clone();
    tokio::spawn(async move {
        let _ = crate::api::auth::issue_auth_link(&verify_user, "verify").await;
    });
    signed_in_redirect(&user)
}

// ---------- Phase 10: service worker + Google sign-in ----------

/// GET /sw.js — the push service worker, served from the root so its scope is the
/// whole shop. Source of truth is `public/sw.js` (also copied by cargo-leptos).
pub async fn service_worker() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8".to_string()),
            (header::CACHE_CONTROL, "no-cache".to_string()),
            (header::HeaderName::from_static("service-worker-allowed"), "/".to_string()),
        ],
        include_str!("../../public/sw.js"),
    )
        .into_response()
}

/// Google sign-in is env-gated: no client id/secret, no button, routes bounce home.
pub fn google_configured() -> bool {
    std::env::var("GOOGLE_CLIENT_ID").map(|v| !v.trim().is_empty()).unwrap_or(false)
        && std::env::var("GOOGLE_CLIENT_SECRET").map(|v| !v.trim().is_empty()).unwrap_or(false)
}

/// Public origin for OAuth redirect_uri: APP_URL, else SITE_URL, else the
/// forwarded host (Vercel proxy), else Host. The redirect_uri sent to Google
/// must byte-match one registered in Google Console, e.g.
/// https://amar-bazar-rust.vercel.app/api/auth/google/callback — behind the
/// Vercel rewrite the plain Host is the Render domain, so APP_URL/SITE_URL
/// (render.yaml) or x-forwarded-host has to win.
pub fn app_base(headers: &HeaderMap) -> String {
    for key in ["APP_URL", "SITE_URL"] {
        if let Ok(url) = std::env::var(key) {
            let url = url.trim().trim_end_matches('/');
            if !url.is_empty() {
                return url.to_string();
            }
        }
    }
    let host = headers
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| headers.get(header::HOST).and_then(|v| v.to_str().ok()))
        .unwrap_or("127.0.0.1:3000");
    let scheme = if host.starts_with("127.0.0.1") || host.starts_with("localhost") { "http" } else { "https" };
    format!("{scheme}://{host}")
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// GET /api/auth/google — authorization-code flow start (state in a short cookie).
pub async fn google_start(headers: HeaderMap) -> Response {
    if !google_configured() {
        return axum::response::Redirect::to("/login?google=unavailable").into_response();
    }
    let client_id = std::env::var("GOOGLE_CLIENT_ID").unwrap_or_default();
    let state = super::push::b64url(&rand::random::<[u8; 16]>());
    let redirect_uri = format!("{}/api/auth/google/callback", app_base(&headers));
    let url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&prompt=select_account",
        url_encode(client_id.trim()),
        url_encode(&redirect_uri),
        url_encode("openid email profile"),
        url_encode(&state),
    );
    let mut resp = axum::response::Redirect::to(&url).into_response();
    let secure = if std::env::var("COOKIE_SECURE").as_deref() == Ok("1") { "; Secure" } else { "" };
    if let Ok(v) = axum::http::HeaderValue::from_str(&format!("google_state={state}; HttpOnly; Path=/api/auth; Max-Age=600; SameSite=Lax{secure}")) {
        resp.headers_mut().insert(header::SET_COOKIE, v);
    }
    resp
}

/// GET /api/auth/google/callback — exchange the code, read the profile, sign in
/// (creating the customer account on first Google sign-in), land on /account.
pub async fn google_callback(headers: HeaderMap, Query(params): Query<HashMap<String, String>>) -> Response {
    let fail = || axum::response::Redirect::to("/login?google=failed").into_response();
    if !google_configured() {
        return fail();
    }
    let cookie_state = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix("google_state=").map(str::to_string));
    let (Some(code), Some(state)) = (params.get("code"), params.get("state")) else { return fail() };
    if cookie_state.as_deref() != Some(state.as_str()) {
        return fail();
    }
    let client = match reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).build() {
        Ok(c) => c,
        Err(_) => return fail(),
    };
    let redirect_uri = format!("{}/api/auth/google/callback", app_base(&headers));
    let token: serde_json::Value = match client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code.as_str()),
            ("client_id", std::env::var("GOOGLE_CLIENT_ID").unwrap_or_default().trim()),
            ("client_secret", std::env::var("GOOGLE_CLIENT_SECRET").unwrap_or_default().trim()),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(v) => v,
            Err(_) => return fail(),
        },
        Err(_) => return fail(),
    };
    let Some(access) = token["access_token"].as_str() else { return fail() };
    let profile: serde_json::Value = match client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(access)
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(v) => v,
            Err(_) => return fail(),
        },
        Err(_) => return fail(),
    };
    let email = profile["email"].as_str().unwrap_or_default().trim().to_lowercase();
    let google_id = profile["sub"].as_str().unwrap_or_default().to_string();
    if email.is_empty() || profile["email_verified"].as_bool() != Some(true) {
        return fail();
    }
    use super::auth::UserDoc;
    use super::db::{col, new_id, now_ms, USERS};
    let users = col::<UserDoc>(USERS);
    let existing = users.find_one(bson::doc! { "email": &email }).await.ok().flatten();
    let user = match existing {
        Some(mut u) => {
            if !u.is_active {
                return fail();
            }
            if u.google_id.is_empty() || !u.email_verified {
                u.google_id = google_id;
                u.email_verified = true;
                let _ = users
                    .update_one(
                        bson::doc! { "_id": &u.id },
                        bson::doc! { "$set": { "google_id": &u.google_id, "email_verified": true } },
                    )
                    .await;
            }
            u
        }
        None => {
            let u = UserDoc {
                id: new_id(),
                full_name: crate::rules::clean(profile["name"].as_str().unwrap_or_default(), 100),
                email,
                role: "customer".into(),
                is_active: true,
                email_verified: true,
                google_id,
                created_at: now_ms(),
                ..Default::default()
            };
            if users.insert_one(&u).await.is_err() {
                return fail();
            }
            u
        }
    };
    let secure = if std::env::var("COOKIE_SECURE").as_deref() == Ok("1") { "; Secure" } else { "" };
    let dest = if user.is_staff() { "/admin" } else { "/account" };
    let mut resp = axum::response::Redirect::to(dest).into_response();
    let cookie = format!(
        "token={}; HttpOnly; Path=/; Max-Age={}; SameSite=Lax{secure}",
        super::auth::issue_token(&user),
        7 * 86400
    );
    if let Ok(v) = axum::http::HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, v);
    }
    resp
}
