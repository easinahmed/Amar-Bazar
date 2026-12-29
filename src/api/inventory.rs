use crate::model::{Product, StockMovement};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

/// One product on the inventory page, with its stock value at cost.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InventoryRow {
    pub product: Product,
    /// Combination count (0 = plain product).
    pub variants: i64,
    pub stock: i64,
    pub value_at_cost: i64,
    /// Stock held with no cost price anywhere: the value above understates it.
    pub missing_cost: bool,
    /// in | low | out
    pub status: String,
}

/// Tiles over the whole catalog, whatever the search/filter shows.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InventorySummary {
    pub products: i64,
    pub units: i64,
    pub value_at_cost: i64,
    pub missing_cost_products: i64,
    pub in_stock: i64,
    pub low: i64,
    pub out: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InventoryPage {
    pub rows: Vec<InventoryRow>,
    pub summary: InventorySummary,
}

/// One line of a bulk adjustment: mode "delta" adds `value`, "set" makes stock `value`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StockChange {
    pub product_id: String,
    pub variant_id: String,
    pub mode: String,
    pub value: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StockChangeResult {
    pub product_id: String,
    pub variant_id: String,
    pub label: String,
    pub ok: bool,
    pub delta: i64,
    pub stock_after: i64,
    pub error: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StockReport {
    pub results: Vec<StockChangeResult>,
    pub ok: usize,
    pub failed: usize,
}

pub const MAX_STOCK_CHANGES: usize = 200;

/// Every product (hidden included) with stock status and value at cost.
/// `status`: "" (all) | in | low | out. Tiles always cover the whole catalog.
#[server(input = Json)]
pub async fn inventory_list(q: String, status: String) -> Result<InventoryPage, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let products = find_vec(&col::<Product>(PRODUCTS), bson::doc! {}, Some(bson::doc! { "name": 1 }), None)
        .await
        .map_err(super::db_err)?;
    let low_at = super::dashboard::LOW_STOCK_AT;
    let mut summary = InventorySummary::default();
    let mut rows = vec![];
    let q = q.trim().to_lowercase();
    for p in products {
        let stock: i64 = if p.variants.is_empty() { p.stock } else { p.variants.iter().map(|v| v.stock).sum() };
        let (value, missing) = crate::rules::product_stock_value(&p);
        let st = crate::rules::stock_status(stock, low_at);
        summary.products += 1;
        summary.units += stock.max(0);
        summary.value_at_cost += value;
        summary.missing_cost_products += i64::from(missing);
        match st {
            "in" => summary.in_stock += 1,
            "low" => summary.low += 1,
            _ => summary.out += 1,
        }
        let matches_q = q.is_empty()
            || format!("{} {} {} {}", p.name, p.brand, p.category, p.slug).to_lowercase().contains(&q)
            || p.variants.iter().any(|v| v.sku.to_lowercase().contains(&q));
        if matches_q && (status.is_empty() || status == st) {
            rows.push(InventoryRow {
                variants: p.variants.len() as i64,
                stock,
                value_at_cost: value,
                missing_cost: missing,
                status: st.to_string(),
                product: p,
            });
        }
    }
    // Out and low first: the rows that need action.
    rows.sort_by_key(|r| match r.status.as_str() {
        "out" => 0,
        "low" => 1,
        _ => 2,
    });
    Ok(InventoryPage { rows, summary })
}

/// Apply many adjustments at once; each is logged to stock_movements and one failure
/// never stops the rest. The report says exactly what moved.
#[server(input = Json)]
pub async fn bulk_adjust_stock(changes: Vec<StockChange>, reason: String) -> Result<StockReport, ServerFnError> {
    let me = crate::server::auth::require_staff().await?;
    if changes.is_empty() || changes.len() > MAX_STOCK_CHANGES {
        return Err(super::err(format!("Send between 1 and {MAX_STOCK_CHANGES} stock changes")));
    }
    let actor = crate::server::orders::actor(&me);
    let reason = if reason.trim().is_empty() { "Manual adjustment".to_string() } else { reason };
    let mut report = StockReport::default();
    for change in changes {
        let result = match crate::server::inventory::apply_change(
            &change.product_id,
            &change.variant_id,
            &change.mode,
            change.value,
            &reason,
            &actor,
        )
        .await
        {
            Ok(a) => StockChangeResult {
                product_id: change.product_id.clone(),
                variant_id: change.variant_id.clone(),
                label: if a.variant_label.is_empty() {
                    a.product_name
                } else {
                    format!("{} — {}", a.product_name, a.variant_label)
                },
                ok: true,
                delta: a.delta,
                stock_after: a.stock_after,
                error: String::new(),
            },
            Err(e) => StockChangeResult {
                product_id: change.product_id.clone(),
                variant_id: change.variant_id.clone(),
                ok: false,
                error: e,
                ..Default::default()
            },
        };
        if result.ok {
            report.ok += 1;
        } else {
            report.failed += 1;
        }
        report.results.push(result);
    }
    Ok(report)
}

/// Movement history, newest first. Empty `product_id` = the whole shop.
#[server(input = Json)]
pub async fn stock_movements(product_id: String, limit: i64) -> Result<Vec<StockMovement>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let filter = if product_id.is_empty() {
        bson::doc! {}
    } else {
        bson::doc! { "product_id": &product_id }
    };
    let limit = if limit > 0 { limit.min(500) } else { 100 };
    find_vec(&col::<StockMovement>(STOCK_MOVEMENTS), filter, Some(bson::doc! { "created_at": -1, "_id": -1 }), Some(limit))
        .await
        .map_err(super::db_err)
}
