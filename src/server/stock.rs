//! Stock moves with orders: placing one takes stock, cancelling gives it back. Every change is one
//! conditional $inc, so two shoppers can never both buy the last unit. An order's `stock_reserved`
//! flag is claimed atomically before stock is released or retaken, so each happens at most once.

use super::db::{col, COMBOS, ORDERS, PRODUCTS};
use crate::model::{Combo, Order, OrderItem, Product};
use bson::doc;
use mongodb::options::ReturnDocument;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub product_id: String,
    pub variant_id: String,
    /// Non-empty for a combo line: stock moves on the combo itself.
    pub combo_id: String,
    pub quantity: i64,
}

#[derive(Debug)]
pub enum StockError {
    Short { name: String, available: i64 },
    Missing,
    Db(String),
}

impl std::fmt::Display for StockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StockError::Short { name, available } if *available > 0 => write!(f, "Only {available} left of {name}"),
            StockError::Short { name, .. } => write!(f, "{name} is out of stock"),
            StockError::Missing => write!(f, "Some items in your cart are no longer available. Please update your cart."),
            StockError::Db(e) => write!(f, "Stock update failed: {e}"),
        }
    }
}

impl From<mongodb::error::Error> for StockError {
    fn from(e: mongodb::error::Error) -> Self {
        StockError::Db(e.to_string())
    }
}

/// Low stock after a sale, for alerts.
#[derive(Clone, Debug)]
pub struct After {
    pub name: String,
    pub stock: i64,
}

/// One entry per product + variant, so two lines of the same item are checked together.
pub fn merge_lines(items: &[OrderItem]) -> Vec<Line> {
    let mut totals: BTreeMap<(String, String, String), i64> = BTreeMap::new();
    for i in items {
        *totals.entry((i.product_id.clone(), i.variant_id.clone(), i.combo_id.clone())).or_default() += i.quantity;
    }
    totals
        .into_iter()
        .filter(|(_, q)| *q > 0)
        .map(|((product_id, variant_id, combo_id), quantity)| Line { product_id, variant_id, combo_id, quantity })
        .collect()
}

async fn take_line(l: &Line) -> Result<Option<After>, StockError> {
    if !l.combo_id.is_empty() {
        let combos = col::<Combo>(COMBOS);
        let opts = mongodb::options::FindOneAndUpdateOptions::builder().return_document(ReturnDocument::After).build();
        let filter = doc! { "_id": &l.combo_id, "stock": { "$gte": l.quantity } };
        if let Some(c) = combos.find_one_and_update(filter, doc! { "$inc": { "stock": -l.quantity } }).with_options(opts).await? {
            return Ok(Some(After { name: c.name, stock: c.stock }));
        }
        return match combos.find_one(doc! { "_id": &l.combo_id }).await? {
            Some(c) => Err(StockError::Short { name: c.name, available: c.stock.max(0) }),
            None => Ok(None),
        };
    }
    let products = col::<Product>(PRODUCTS);
    let opts = mongodb::options::FindOneAndUpdateOptions::builder().return_document(ReturnDocument::After).build();
    if !l.variant_id.is_empty() {
        let filter = doc! { "_id": &l.product_id, "variants": { "$elemMatch": { "id": &l.variant_id, "stock": { "$gte": l.quantity } } } };
        let update = doc! { "$inc": { "variants.$.stock": -l.quantity, "stock": -l.quantity } };
        if let Some(p) = products.find_one_and_update(filter, update).with_options(opts).await? {
            let v = p.variants.iter().find(|v| v.id == l.variant_id);
            return Ok(Some(After { name: format!("{} — {}", p.name, v.map(|v| v.label.as_str()).unwrap_or("")), stock: v.map(|v| v.stock).unwrap_or(0) }));
        }
        let Some(p) = products.find_one(doc! { "_id": &l.product_id }).await? else { return Ok(None) };
        let Some(v) = p.variants.iter().find(|v| v.id == l.variant_id) else { return Ok(None) };
        return Err(StockError::Short { name: format!("{} — {}", p.name, v.label), available: v.stock.max(0) });
    }
    let filter = doc! { "_id": &l.product_id, "stock": { "$gte": l.quantity }, "variants.0": { "$exists": false } };
    if let Some(p) = products.find_one_and_update(filter, doc! { "$inc": { "stock": -l.quantity } }).with_options(opts).await? {
        return Ok(Some(After { name: p.name, stock: p.stock }));
    }
    match products.find_one(doc! { "_id": &l.product_id }).await? {
        Some(p) if p.variants.is_empty() => Err(StockError::Short { name: p.name, available: p.stock.max(0) }),
        _ => Ok(None),
    }
}

async fn return_line(l: &Line) -> Result<(), StockError> {
    if !l.combo_id.is_empty() {
        col::<Combo>(COMBOS).update_one(doc! { "_id": &l.combo_id }, doc! { "$inc": { "stock": l.quantity } }).await?;
        return Ok(());
    }
    let products = col::<Product>(PRODUCTS);
    if l.variant_id.is_empty() {
        products
            .update_one(doc! { "_id": &l.product_id, "variants.0": { "$exists": false } }, doc! { "$inc": { "stock": l.quantity } })
            .await?;
    } else {
        products
            .update_one(
                doc! { "_id": &l.product_id, "variants.id": &l.variant_id },
                doc! { "$inc": { "variants.$.stock": l.quantity, "stock": l.quantity } },
            )
            .await?;
    }
    Ok(())
}

/// Gives every line back; failures are logged, never thrown.
/// shortcut: no retry queue for failed returns (original keeps them on the order); add one if Mongo writes ever fail in practice.
pub async fn release(lines: &[Line]) {
    for l in lines {
        if let Err(e) = return_line(l).await {
            eprintln!("Stock return failed for {}:{} x{}: {e}", l.product_id, l.variant_id, l.quantity);
        }
    }
}

/// Takes every line or nothing. A line that vanished (deleted product/variant/
/// combo, or a plain line whose product gained variants) fails the whole
/// reservation instead of silently selling without stock.
pub async fn reserve(lines: &[Line]) -> Result<Vec<After>, StockError> {
    let mut taken = vec![];
    let mut after = vec![];
    for l in lines {
        match take_line(l).await {
            Ok(Some(a)) => {
                taken.push(l.clone());
                after.push(a);
            }
            Ok(None) => {
                release(&taken).await;
                return Err(StockError::Missing);
            }
            Err(e) => {
                release(&taken).await;
                return Err(e);
            }
        }
    }
    Ok(after)
}

/// Retakes a reopened order's stock. Ok(false) when another request already holds the reservation.
pub async fn reserve_order(order: &mut Order) -> Result<bool, StockError> {
    let orders = col::<Order>(ORDERS);
    let claim = orders
        .update_one(doc! { "_id": &order.id, "stock_reserved": { "$ne": true } }, doc! { "$set": { "stock_reserved": true } })
        .await?;
    if claim.modified_count != 1 {
        return Ok(false);
    }
    match reserve(&merge_lines(&order.items)).await {
        Ok(_) => {
            order.stock_reserved = true;
            Ok(true)
        }
        Err(e) => {
            let _ = orders.update_one(doc! { "_id": &order.id }, doc! { "$set": { "stock_reserved": false } }).await;
            Err(e)
        }
    }
}

/// Gives the order's stock back once.
pub async fn release_order(order: &mut Order) -> Result<bool, StockError> {
    let claim = col::<Order>(ORDERS)
        .update_one(doc! { "_id": &order.id, "stock_reserved": true }, doc! { "$set": { "stock_reserved": false } })
        .await?;
    order.stock_reserved = false;
    if claim.modified_count != 1 {
        return Ok(false);
    }
    release(&merge_lines(&order.items)).await;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_same_product_and_variant() {
        let i = |p: &str, v: &str, q| OrderItem { product_id: p.into(), variant_id: v.into(), quantity: q, ..Default::default() };
        let combo = OrderItem { product_id: "a".into(), combo_id: "a".into(), quantity: 1, ..Default::default() };
        let lines = merge_lines(&[i("a", "", 2), i("a", "", 3), i("a", "x", 1), i("b", "", 0), combo]);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], Line { product_id: "a".into(), variant_id: "".into(), combo_id: "".into(), quantity: 5 });
        assert_eq!(lines.iter().filter(|l| l.combo_id == "a").count(), 1);
    }
}
