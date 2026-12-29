use bson::{doc, Document};
use mongodb::{options::IndexOptions, Client, Collection, Database, IndexModel};
use serde::{de::DeserializeOwned, Serialize};
use std::sync::OnceLock;

static DB: OnceLock<Database> = OnceLock::new();

pub async fn connect() -> mongodb::error::Result<()> {
    let uri = std::env::var("MONGODB_URI").unwrap_or_else(|_| "mongodb://127.0.0.1:27017".into());
    let name = std::env::var("MONGODB_DB").unwrap_or_else(|_| "amar_bazar".into());
    let db = Client::with_uri_str(&uri).await?.database(&name);
    db.run_command(doc! { "ping": 1 }).await?;
    ensure_indexes(&db).await?;
    let _ = DB.set(db);
    Ok(())
}

pub fn db() -> &'static Database {
    DB.get().expect("database not connected")
}

pub fn col<T: Send + Sync>(name: &str) -> Collection<T> {
    db().collection(name)
}

pub const PRODUCTS: &str = "products";
pub const CATEGORIES: &str = "categories";
pub const BRANDS: &str = "brands";
pub const ORDERS: &str = "orders";
pub const USERS: &str = "users";
pub const REVIEWS: &str = "reviews";
pub const PAYMENT_SETTINGS: &str = "payment_settings";
pub const SHOP_SETTINGS: &str = "shop_settings";
pub const COURIER_SETTINGS: &str = "courier_settings";
pub const FRAUD_CHECKS: &str = "fraud_checks";

async fn index(db: &Database, col: &str, keys: Document, unique: bool) -> mongodb::error::Result<()> {
    let opts = IndexOptions::builder().unique(unique).build();
    db.collection::<Document>(col).create_index(IndexModel::builder().keys(keys).options(opts).build()).await?;
    Ok(())
}

async fn ensure_indexes(db: &Database) -> mongodb::error::Result<()> {
    index(db, PRODUCTS, doc! { "slug": 1 }, true).await?;
    index(db, PRODUCTS, doc! { "is_active": 1, "featured": -1, "created_at": -1 }, false).await?;
    index(db, PRODUCTS, doc! { "category": 1 }, false).await?;
    index(db, CATEGORIES, doc! { "slug": 1 }, true).await?;
    index(db, BRANDS, doc! { "slug": 1 }, true).await?;
    index(db, ORDERS, doc! { "order_id": 1 }, true).await?;
    index(db, ORDERS, doc! { "status": 1, "created_at": -1 }, false).await?;
    index(db, ORDERS, doc! { "phone_digits": 1 }, false).await?;
    index(db, ORDERS, doc! { "customer_id": 1, "created_at": -1 }, false).await?;
    index(db, USERS, doc! { "email": 1 }, true).await?;
    index(db, REVIEWS, doc! { "product_id": 1, "status": 1 }, false).await?;
    index(db, ORDERS, doc! { "courier.provider": 1, "created_at": -1 }, false).await?;
    index(db, FRAUD_CHECKS, doc! { "phone": 1, "checked_at": -1 }, false).await?;
    Ok(())
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// 24 hex characters, like a Mongo ObjectId: 4 bytes of seconds, then 8 random bytes.
pub fn new_id() -> String {
    let secs = (now_ms() / 1000) as u32;
    format!("{secs:08x}{:016x}", rand::random::<u64>())
}

pub fn to_doc<T: Serialize>(v: &T) -> Document {
    bson::to_document(v).expect("serializable")
}

pub async fn find_vec<T: DeserializeOwned + Send + Sync>(
    col: &Collection<T>,
    filter: Document,
    sort: Option<Document>,
    limit: Option<i64>,
) -> mongodb::error::Result<Vec<T>> {
    use futures::TryStreamExt;
    let mut q = col.find(filter);
    if let Some(s) = sort {
        q = q.sort(s);
    }
    if let Some(l) = limit {
        q = q.limit(l);
    }
    q.await?.try_collect().await
}

/// Case-insensitive exact match for a user-typed value.
pub fn ci_exact(value: &str) -> bson::Regex {
    bson::Regex { pattern: format!("^{}$", regex_escape(value.trim())), options: "i".into() }
}

pub fn regex_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if ".*+?^${}()|[]\\/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
