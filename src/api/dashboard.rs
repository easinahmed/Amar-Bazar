use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

/// A headline number with the previous period and one value per chart bucket.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Kpi {
    pub value: f64,
    pub previous: f64,
    /// None when the previous period was zero.
    pub change_pct: Option<f64>,
    pub spark: Vec<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Kpis {
    pub revenue: Kpi,
    pub orders: Kpi,
    pub aov: Kpi,
    pub new_customers: Kpi,
    pub cancel_rate: Kpi,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TrendPoint {
    pub key: String,
    pub revenue: i64,
    pub orders: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NamedTotal {
    pub name: String,
    pub orders: i64,
    pub revenue: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TopProduct {
    pub product_id: String,
    pub name: String,
    pub image: String,
    pub qty: i64,
    pub revenue: i64,
}

/// dow 0 = Sunday, hour 0..23, Dhaka time.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HeatCell {
    pub dow: u32,
    pub hour: u32,
    pub orders: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LowStock {
    pub id: String,
    pub name: String,
    pub image: String,
    pub stock: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RecentOrder {
    pub order_id: String,
    pub customer_name: String,
    pub total: i64,
    pub status: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Analytics {
    pub range: String,
    pub monthly: bool,
    pub kpis: Kpis,
    pub trend: Vec<TrendPoint>,
    pub status: Vec<NamedTotal>,
    pub top_products: Vec<TopProduct>,
    /// `orders` holds units sold here.
    pub categories: Vec<NamedTotal>,
    pub districts: Vec<NamedTotal>,
    pub payments: Vec<NamedTotal>,
    pub heatmap: Vec<HeatCell>,
    pub new_customers: i64,
    pub returning_customers: i64,
    pub low_stock: Vec<LowStock>,
    pub recent_orders: Vec<RecentOrder>,
}

/// Top-bar counters.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Summary {
    pub pending_orders: u64,
    pub pending_reviews: u64,
    pub low_stock: u64,
    pub products: u64,
    pub customers: u64,
    /// Needs-attention panel (Phase 11): open tasks and chats waiting on staff.
    pub open_tasks: u64,
    pub unread_chats: u64,
}

pub const LOW_STOCK_AT: i64 = 5;

/// range: 7d | 30d | 90d | 12m
#[server(input = Json)]
pub async fn get_analytics(range: String) -> Result<Analytics, ServerFnError> {
    use crate::model::{Order, Product};
    use crate::server::analytics::{compute, window};
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let win = window(&range, now_ms());
    let orders = find_vec(&col::<Order>(ORDERS), bson::doc! { "created_at": { "$lt": win.to } }, None, None).await.map_err(super::db_err)?;
    let products = find_vec(&col::<Product>(PRODUCTS), bson::doc! {}, None, None).await.map_err(super::db_err)?;
    Ok(compute(&win, &orders, &products, LOW_STOCK_AT))
}

#[server(input = Json)]
pub async fn get_summary() -> Result<Summary, ServerFnError> {
    use crate::model::{Order, Product, Review};
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let pending_orders = col::<Order>(ORDERS)
        .count_documents(bson::doc! { "status": { "$in": ["pending", "confirmed", "Processing"] } })
        .await
        .map_err(super::db_err)?;
    let pending_reviews = col::<Review>(REVIEWS).count_documents(bson::doc! { "status": "pending" }).await.map_err(super::db_err)?;
    let products = col::<Product>(PRODUCTS);
    let low_stock = products.count_documents(bson::doc! { "is_active": true, "stock": { "$lte": LOW_STOCK_AT } }).await.map_err(super::db_err)?;
    let product_count = products.count_documents(bson::doc! {}).await.map_err(super::db_err)?;
    let customers = col::<UserDoc>(USERS).count_documents(bson::doc! { "role": "customer" }).await.map_err(super::db_err)?;
    let open_tasks = col::<crate::model::Task>(TASKS)
        .count_documents(bson::doc! { "status": { "$ne": "done" } })
        .await
        .map_err(super::db_err)?;
    let unread_chats = col::<crate::model::Conversation>(CONVERSATIONS)
        .count_documents(bson::doc! { "unread_staff": { "$gt": 0 } })
        .await
        .map_err(super::db_err)?;
    Ok(Summary { pending_orders, pending_reviews, low_stock, products: product_count, customers, open_tasks, unread_chats })
}
