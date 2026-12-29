//! Manual stock adjustments and their audit log. One change = one conditional pipeline
//! update (never below 0), then a `stock_movements` row with the delta actually applied,
//! so clamping is visible in the history instead of silently swallowing units.

use super::db::{col, new_id, now_ms, PRODUCTS, STOCK_MOVEMENTS};
use crate::model::{Actor, Product, StockMovement};
use bson::doc;

/// What one applied change did.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub product_name: String,
    pub variant_label: String,
    pub delta: i64,
    pub stock_after: i64,
    /// Unit cost of what moved (variant cost, else product cost); finance books purchases from it.
    pub unit_cost: i64,
}

/// Current stock of a product, or of one variant (`variant_id` empty = the product itself).
fn stock_of(p: &Product, variant_id: &str) -> Option<i64> {
    if variant_id.is_empty() {
        Some(p.stock)
    } else {
        p.variants.iter().find(|v| v.id == variant_id).map(|v| v.stock)
    }
}

/// Apply `mode` ("delta" adds `value`, "set" makes the stock `value`), clamp at 0,
/// log the movement and return what happened. Errors are staff-readable strings.
pub async fn apply_change(
    product_id: &str,
    variant_id: &str,
    mode: &str,
    value: i64,
    reason: &str,
    actor: &Actor,
) -> Result<Applied, String> {
    if !matches!(mode, "delta" | "set") {
        return Err("Adjustment mode must be delta or set".into());
    }
    let products = col::<Product>(PRODUCTS);
    let before = products
        .find_one(doc! { "_id": product_id })
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Product not found".to_string())?;
    if variant_id.is_empty() && !before.variants.is_empty() {
        return Err(format!("{} has combinations; adjust a combination instead", before.name));
    }
    let current = stock_of(&before, variant_id).ok_or_else(|| "Combination not found".to_string())?;
    let target = if mode == "set" { value.max(0) } else { (current + value).max(0) };
    let delta = target - current;
    let variant_label = before
        .variants
        .iter()
        .find(|v| v.id == variant_id)
        .map(|v| v.label.clone())
        .unwrap_or_default();
    let unit_cost = before
        .variants
        .iter()
        .find(|v| v.id == variant_id)
        .map(|v| if v.cost_price > 0 { v.cost_price } else { before.cost_price })
        .unwrap_or(before.cost_price)
        .max(0);
    if delta == 0 {
        return Ok(Applied { product_name: before.name, variant_label, delta: 0, stock_after: current, unit_cost });
    }
    // Conditional on the stock we read, so a sale landing in between is never overwritten:
    // on a clash the caller reports the failure and staff retry with fresh numbers.
    let (filter, stages) = if variant_id.is_empty() {
        (
            doc! { "_id": product_id, "stock": current },
            vec![doc! { "$set": { "stock": target, "updated_at": now_ms() } }],
        )
    } else {
        (
            doc! { "_id": product_id, "variants": { "$elemMatch": { "id": variant_id, "stock": current } } },
            vec![
                doc! { "$set": { "variants": { "$map": { "input": "$variants", "as": "v", "in": { "$cond": [
                    { "$eq": ["$$v.id", variant_id] },
                    { "$mergeObjects": ["$$v", { "stock": target }] },
                    "$$v"
                ] } } }, "updated_at": now_ms() } },
                doc! { "$set": { "stock": { "$sum": "$variants.stock" } } },
            ],
        )
    };
    let r = products.update_one(filter, stages).await.map_err(|e| e.to_string())?;
    if r.matched_count == 0 {
        return Err(format!("Stock of {} just changed; reload and try again", before.name));
    }
    let movement = StockMovement {
        id: new_id(),
        product_id: product_id.to_string(),
        product_name: before.name.clone(),
        variant_id: variant_id.to_string(),
        variant_label: variant_label.clone(),
        delta,
        stock_after: target,
        reason: crate::rules::clean(reason, 200),
        actor: actor.clone(),
        created_at: now_ms(),
    };
    if let Err(e) = col::<StockMovement>(STOCK_MOVEMENTS).insert_one(&movement).await {
        // The stock already moved; a lost log row must not fail the adjustment.
        eprintln!("stock movement log failed for {product_id}: {e}");
    }
    if delta > 0 {
        // Finance auto-booking (stock purchase expense); best-effort, never blocks stock.
        super::finance::on_stock_increase(&before.name, &variant_label, delta, unit_cost, actor).await;
    }
    Ok(Applied { product_name: before.name, variant_label, delta, stock_after: target, unit_cost })
}

/// Log a movement for an adjustment applied elsewhere (the products page +/- buttons).
pub async fn log_movement(
    product_id: &str,
    product_name: &str,
    variant_id: &str,
    variant_label: &str,
    delta: i64,
    stock_after: i64,
    reason: &str,
    actor: &Actor,
) {
    if delta == 0 {
        return;
    }
    let movement = StockMovement {
        id: new_id(),
        product_id: product_id.to_string(),
        product_name: product_name.to_string(),
        variant_id: variant_id.to_string(),
        variant_label: variant_label.to_string(),
        delta,
        stock_after,
        reason: crate::rules::clean(reason, 200),
        actor: actor.clone(),
        created_at: now_ms(),
    };
    if let Err(e) = col::<StockMovement>(STOCK_MOVEMENTS).insert_one(&movement).await {
        eprintln!("stock movement log failed for {product_id}: {e}");
    }
}
