//! Combo deals: component snapshots and the separately-bought price are always derived
//! from the live catalog, so a component price change updates every combo's saving.

use super::db::{col, find_vec, COMBOS, PRODUCTS};
use crate::model::{Combo, Product};
use bson::doc;
use std::collections::HashMap;

/// Refresh each combo's item snapshots, `separately_price` and `cost_price` from the
/// catalog. A component that no longer exists keeps its last snapshot.
pub async fn price_combos(combos: &mut [Combo]) {
    if combos.is_empty() {
        return;
    }
    let ids: Vec<String> = combos.iter().flat_map(|c| c.items.iter().map(|i| i.product_id.clone())).collect();
    let products = find_vec(&col::<Product>(PRODUCTS), doc! { "_id": { "$in": &ids } }, None, None)
        .await
        .unwrap_or_default();
    let by_id: HashMap<&str, &Product> = products.iter().map(|p| (p.id.as_str(), p)).collect();
    for combo in combos.iter_mut() {
        price_combo(combo, &by_id);
    }
}

fn price_combo(combo: &mut Combo, by_id: &HashMap<&str, &Product>) {
    let mut separately = 0i64;
    let mut cost = 0i64;
    for item in &mut combo.items {
        if let Some(p) = by_id.get(item.product_id.as_str()) {
            item.name = p.name.clone();
            if item.variant_id.is_empty() {
                item.variant_label.clear();
                item.price = p.price;
                cost += p.cost_price.max(0) * item.qty;
            } else if let Some(v) = p.variants.iter().find(|v| v.id == item.variant_id) {
                item.variant_label = v.label.clone();
                item.price = v.price;
                let unit_cost = if v.cost_price > 0 { v.cost_price } else { p.cost_price };
                cost += unit_cost.max(0) * item.qty;
            }
        }
        separately += item.price.max(0) * item.qty;
    }
    combo.separately_price = separately;
    combo.cost_price = cost;
}

/// Validate a combo being saved and price it. Every component must be a live product,
/// and a chosen variant must exist and be active.
pub async fn validate_and_price(combo: &mut Combo) -> Result<(), String> {
    combo.name = crate::rules::clean(&combo.name, 120);
    if combo.name.is_empty() {
        return Err("Combo name is required".into());
    }
    if combo.price < 0 || combo.stock < 0 {
        return Err("Price and stock must be 0 or more".into());
    }
    combo.items.retain(|i| !i.product_id.is_empty() && i.qty > 0);
    if combo.items.is_empty() {
        return Err("Add at least one product to the combo".into());
    }
    if combo.items.len() > 20 {
        return Err("A combo can hold at most 20 lines".into());
    }
    // Merge duplicate component lines so stock math and display stay simple.
    let mut merged: Vec<crate::model::ComboItem> = vec![];
    for item in combo.items.drain(..) {
        match merged.iter_mut().find(|m| m.product_id == item.product_id && m.variant_id == item.variant_id) {
            Some(m) => m.qty += item.qty,
            None => merged.push(item),
        }
    }
    combo.items = merged;
    let ids: Vec<String> = combo.items.iter().map(|i| i.product_id.clone()).collect();
    let products = find_vec(&col::<Product>(PRODUCTS), doc! { "_id": { "$in": &ids } }, None, None)
        .await
        .map_err(|e| e.to_string())?;
    let by_id: HashMap<&str, &Product> = products.iter().map(|p| (p.id.as_str(), p)).collect();
    for item in &combo.items {
        let Some(p) = by_id.get(item.product_id.as_str()) else {
            return Err("One of the combo products no longer exists".into());
        };
        if !item.variant_id.is_empty() && !p.variants.iter().any(|v| v.id == item.variant_id && v.is_active) {
            return Err(format!("Choose a live combination for {}", p.name));
        }
        if item.variant_id.is_empty() && !p.variants.is_empty() {
            return Err(format!("Choose the options for {}", p.name));
        }
    }
    price_combo(combo, &by_id);
    Ok(())
}

/// What a shopper may see: never what the combo costs the shop.
pub fn public_combo(mut c: Combo) -> Combo {
    c.cost_price = 0;
    c
}

pub async fn find_combo(slug_or_id: &str, active_only: bool) -> Option<Combo> {
    let mut q = doc! { "$or": [{ "slug": slug_or_id }, { "_id": slug_or_id }] };
    if active_only {
        q.insert("is_active", true);
    }
    let mut combo = col::<Combo>(COMBOS).find_one(q).await.ok().flatten()?;
    price_combos(std::slice::from_mut(&mut combo)).await;
    Some(combo)
}
