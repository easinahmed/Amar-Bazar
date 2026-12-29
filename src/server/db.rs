use bson::{doc, Document};
use mongodb::{options::IndexOptions, Client, Collection, Database, IndexModel};
use serde::{de::DeserializeOwned, Serialize};
use std::sync::OnceLock;

static DB: OnceLock<Database> = OnceLock::new();

pub async fn connect() -> mongodb::error::Result<()> {
    let uri = std::env::var("MONGODB_URI").unwrap_or_else(|_| "mongodb://127.0.0.1:27017".into());
    let name = std::env::var("MONGODB_DB").unwrap_or_else(|_| "amar_bazar".into());
    // Bounded timeouts: a stuck Mongo must error, never hang a request
    // (and with it an SSR Suspense/Transition boundary) forever.
    let mut opts = mongodb::options::ClientOptions::parse(&uri).await?;
    opts.server_selection_timeout = Some(std::time::Duration::from_secs(5));
    opts.connect_timeout = Some(std::time::Duration::from_secs(5));
    let db = Client::with_options(opts)?.database(&name);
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
pub const COMBOS: &str = "combos";
pub const STOCK_MOVEMENTS: &str = "stock_movements";
pub const SMS_OPT_OUTS: &str = "sms_opt_outs";
pub const FINANCE_ACCOUNTS: &str = "finance_accounts";
pub const FINANCE_ENTRIES: &str = "finance_entries";
pub const FINANCE_SETTINGS: &str = "finance_settings";
pub const ADMIN_NOTIFICATIONS: &str = "admin_notifications";
pub const TASKS: &str = "tasks";
pub const CONVERSATIONS: &str = "conversations";
pub const MESSAGES: &str = "messages";
pub const SUPPORT_SETTINGS: &str = "support_settings";
pub const SITE_CONTENT: &str = "site_content";
pub const SITE_PAGES: &str = "site_pages";
pub const HOMEPAGE_SECTIONS: &str = "homepage_sections";
pub const LANDING_PAGES: &str = "landing_pages";
pub const LANDING_VIEWS: &str = "landing_views";
pub const PAYMENTS: &str = "payments";
pub const PUSH_SUBSCRIPTIONS: &str = "push_subscriptions";
pub const NOTIFICATION_CAMPAIGNS: &str = "notification_campaigns";
pub const NOTIFICATION_SETTINGS: &str = "notification_settings";
pub const EMAIL_LOGS: &str = "email_logs";
pub const AUTH_TOKENS: &str = "auth_tokens";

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
    index(db, COMBOS, doc! { "slug": 1 }, true).await?;
    index(db, COMBOS, doc! { "is_active": 1, "created_at": -1 }, false).await?;
    index(db, STOCK_MOVEMENTS, doc! { "created_at": -1 }, false).await?;
    index(db, STOCK_MOVEMENTS, doc! { "product_id": 1, "created_at": -1 }, false).await?;
    index(db, FINANCE_ENTRIES, doc! { "date_ms": -1, "created_at": -1 }, false).await?;
    index(db, FINANCE_ENTRIES, doc! { "order_id": 1, "kind": 1, "voided": 1 }, false).await?;
    index(db, FINANCE_ENTRIES, doc! { "account_id": 1, "date_ms": -1 }, false).await?;
    index(db, ADMIN_NOTIFICATIONS, doc! { "created_at": -1 }, false).await?;
    index(db, TASKS, doc! { "status": 1, "created_at": -1 }, false).await?;
    index(db, TASKS, doc! { "assignee_id": 1, "status": 1 }, false).await?;
    index(db, CONVERSATIONS, doc! { "status": 1, "last_message_at": -1 }, false).await?;
    index(db, CONVERSATIONS, doc! { "guest_token": 1 }, false).await?;
    index(db, MESSAGES, doc! { "conversation_id": 1, "at": 1 }, false).await?;
    index(db, SITE_CONTENT, doc! { "page": 1, "section": 1 }, true).await?;
    index(db, SITE_PAGES, doc! { "slug": 1 }, true).await?;
    index(db, HOMEPAGE_SECTIONS, doc! { "key": 1 }, true).await?;
    index(db, HOMEPAGE_SECTIONS, doc! { "sort": 1 }, false).await?;
    index(db, LANDING_PAGES, doc! { "slug": 1 }, true).await?;
    index(db, LANDING_PAGES, doc! { "status": 1, "updated_at": -1 }, false).await?;
    index(db, LANDING_VIEWS, doc! { "page_id": 1, "day": -1 }, false).await?;
    index(db, ORDERS, doc! { "source": 1, "created_at": -1 }, false).await?;
    index(db, PAYMENTS, doc! { "order_id": 1, "created_at": -1 }, false).await?;
    index(db, PAYMENTS, doc! { "gateway_ref": 1 }, false).await?;
    index(db, PAYMENTS, doc! { "status": 1, "expires_at": 1 }, false).await?;
    index(db, ORDERS, doc! { "payment.state": 1, "payment.expires_at": 1 }, false).await?;
    index(db, PUSH_SUBSCRIPTIONS, doc! { "endpoint": 1 }, true).await?;
    index(db, PUSH_SUBSCRIPTIONS, doc! { "customer_id": 1 }, false).await?;
    index(db, PUSH_SUBSCRIPTIONS, doc! { "phone": 1 }, false).await?;
    index(db, NOTIFICATION_CAMPAIGNS, doc! { "created_at": -1 }, false).await?;
    index(db, EMAIL_LOGS, doc! { "created_at": -1 }, false).await?;
    index(db, AUTH_TOKENS, doc! { "token_hash": 1 }, true).await?;
    index(db, AUTH_TOKENS, doc! { "email": 1, "kind": 1, "created_at": -1 }, false).await?;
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
