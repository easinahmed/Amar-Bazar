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

/// POST /api/upload?folder=products|categories|brands|reviews|combos|cms|heroes|landing, multipart field "file".
/// Staff may upload anywhere; a signed-in customer only review photos.
pub async fn upload(headers: HeaderMap, Query(to): Query<UploadTo>, mut form: Multipart) -> Response {
    let Some(user) = user_from_headers(&headers).await else { return fail(StatusCode::UNAUTHORIZED, "Please sign in") };
    if !matches!(to.folder.as_str(), "products" | "categories" | "brands" | "reviews" | "combos" | "cms" | "heroes" | "landing") {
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
