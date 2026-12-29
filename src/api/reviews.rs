use crate::model::Review;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

/// Tiles + star distribution over every review, whatever the list filter shows.
/// `distribution` counts 5, 4, 3, 2, 1 stars in that order.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ReviewStats {
    pub all: i64,
    pub pending: i64,
    pub approved: i64,
    pub rejected: i64,
    pub average: f64,
    pub distribution: [i64; 5],
}

pub const MAX_REVIEW_PHOTOS: usize = 3;

/// Approved reviews of one product, newest first.
#[server(input = Json)]
pub async fn product_reviews(product_id: String) -> Result<Vec<Review>, ServerFnError> {
    use crate::server::db::*;
    find_vec(&col::<Review>(REVIEWS), bson::doc! { "product_id": &product_id, "status": "approved" }, Some(bson::doc! { "created_at": -1 }), Some(200))
        .await
        .map_err(super::db_err)
}

/// Anyone may review; it shows after staff approve it. Signed-in names come from the account.
#[server(input = Json)]
pub async fn submit_review(product_id: String, name: String, rating: i64, comment: String, images: Vec<String>) -> Result<(), ServerFnError> {
    use crate::model::Product;
    use crate::rules::clean;
    use crate::server::db::*;
    if !(1..=5).contains(&rating) {
        return Err(super::err("Choose a rating from 1 to 5"));
    }
    let comment = clean(&comment, 2000);
    if comment.chars().count() < 3 {
        return Err(super::err("Write a few words about the product"));
    }
    if images.len() > MAX_REVIEW_PHOTOS || !images.iter().all(|u| crate::server::cloudinary::is_allowed_image_url(u) && u.starts_with("https://")) {
        return Err(super::err("Up to 3 uploaded photos"));
    }
    let p = col::<Product>(PRODUCTS)
        .find_one(bson::doc! { "_id": &product_id, "is_active": true })
        .await
        .map_err(super::db_err)?
        .ok_or_else(|| super::err("Product not found"))?;
    let user = crate::server::auth::current_user().await;
    let reviewer_name = match &user {
        Some(u) => u.full_name.clone(),
        None => clean(&name, 60),
    };
    if reviewer_name.is_empty() {
        return Err(super::err("Enter your name"));
    }
    let r = Review {
        id: new_id(),
        product_id: p.id,
        product_name: p.name,
        user_id: user.map(|u| u.id).unwrap_or_default(),
        reviewer_name,
        rating,
        comment,
        images,
        status: "pending".into(),
        created_at: now_ms(),
    };
    col::<Review>(REVIEWS).insert_one(r).await.map_err(super::db_err)?;
    Ok(())
}

/// Staff moderation list; `status` "" means all, `q` matches reviewer/product/comment,
/// `stars` 0 means any rating.
#[server(input = Json)]
pub async fn admin_reviews(status: String, q: String, stars: i64) -> Result<Vec<Review>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let mut and: Vec<bson::Bson> = vec![];
    if !status.is_empty() {
        and.push(bson::Bson::Document(bson::doc! { "status": &status }));
    }
    if (1..=5).contains(&stars) {
        and.push(bson::Bson::Document(bson::doc! { "rating": stars }));
    }
    let q = q.trim();
    if !q.is_empty() {
        let re = bson::Regex { pattern: regex_escape(q), options: "i".into() };
        let or: Vec<bson::Bson> = ["reviewer_name", "product_name", "comment"]
            .iter()
            .map(|f| bson::Bson::Document(bson::doc! { *f: re.clone() }))
            .collect();
        and.push(bson::Bson::Document(bson::doc! { "$or": or }));
    }
    let f = if and.is_empty() { bson::doc! {} } else { bson::doc! { "$and": and } };
    find_vec(&col::<Review>(REVIEWS), f, Some(bson::doc! { "created_at": -1 }), Some(500)).await.map_err(super::db_err)
}

/// Counts, average and star distribution for the reviews page tiles.
#[server(input = Json)]
pub async fn review_summary() -> Result<ReviewStats, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    // shortcut: loads every review to count; aggregate in Mongo past ~50k reviews.
    let all = find_vec(&col::<Review>(REVIEWS), bson::doc! {}, None, None).await.map_err(super::db_err)?;
    let mut summary = ReviewStats { all: all.len() as i64, ..Default::default() };
    let mut total = 0i64;
    for r in &all {
        match r.status.as_str() {
            "pending" => summary.pending += 1,
            "approved" => summary.approved += 1,
            "rejected" => summary.rejected += 1,
            _ => {}
        }
        total += r.rating;
        if (1..=5).contains(&r.rating) {
            summary.distribution[(5 - r.rating) as usize] += 1;
        }
    }
    summary.average = if summary.all == 0 { 0.0 } else { (total as f64 / summary.all as f64 * 10.0).round() / 10.0 };
    Ok(summary)
}

#[cfg(feature = "ssr")]
async fn recount(product_id: &str) -> Result<(), ServerFnError> {
    use crate::model::Product;
    use crate::server::db::*;
    let approved = find_vec(&col::<Review>(REVIEWS), bson::doc! { "product_id": product_id, "status": "approved" }, None, None).await.map_err(super::db_err)?;
    let n = approved.len() as i64;
    let avg = if n == 0 { 0.0 } else { (approved.iter().map(|r| r.rating).sum::<i64>() as f64 / n as f64 * 10.0).round() / 10.0 };
    col::<Product>(PRODUCTS)
        .update_one(bson::doc! { "_id": product_id }, bson::doc! { "$set": { "rating": avg, "reviews": n } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

/// approved | rejected | pending. Keeps the product's star average in step.
#[server(input = Json)]
pub async fn set_review_status(id: String, status: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    if !matches!(status.as_str(), "approved" | "rejected" | "pending") {
        return Err(super::err("Unknown review status"));
    }
    let reviews = col::<Review>(REVIEWS);
    let r = reviews.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Review not found"))?;
    reviews.update_one(bson::doc! { "_id": &id }, bson::doc! { "$set": { "status": &status } }).await.map_err(super::db_err)?;
    recount(&r.product_id).await
}

#[server(input = Json)]
pub async fn delete_review(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let reviews = col::<Review>(REVIEWS);
    let r = reviews.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Review not found"))?;
    reviews.delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    recount(&r.product_id).await
}
