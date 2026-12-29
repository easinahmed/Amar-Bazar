//! Plain HTTP routes that server functions do not fit: multipart image upload and CSV download.

use super::auth::user_from_headers;
use super::db::{col, find_vec, ORDERS};
use crate::api::orders::OrderQuery;
use crate::model::Order;
use crate::rules;
use axum::extract::{Multipart, Query};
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

/// POST /api/upload?folder=products|categories|brands|reviews, multipart field "file".
/// Staff may upload anywhere; a signed-in customer only review photos.
pub async fn upload(headers: HeaderMap, Query(to): Query<UploadTo>, mut form: Multipart) -> Response {
    let Some(user) = user_from_headers(&headers).await else { return fail(StatusCode::UNAUTHORIZED, "Please sign in") };
    if !matches!(to.folder.as_str(), "products" | "categories" | "brands" | "reviews") {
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
