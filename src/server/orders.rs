//! The single path for saving an order and changing its status, plus the admin list filters.

use super::db::{col, now_ms, regex_escape, ORDERS};
use super::stock;
use crate::api::orders::OrderQuery;
use crate::model::*;
use crate::rules;
use bson::{doc, Bson, Document};

/// Saves with the optimistic lock: refused when someone saved this order after we loaded it.
pub async fn save(order: &mut Order) -> Result<(), String> {
    let prev = order.version;
    order.version += 1;
    order.updated_at = now_ms();
    order.phone_digits = rules::phone_key(if order.shipping.phone.is_empty() { &order.phone } else { &order.shipping.phone });
    let res = col::<Order>(ORDERS)
        .replace_one(doc! { "_id": &order.id, "version": prev }, &*order)
        .await
        .map_err(|e| e.to_string())?;
    if res.matched_count == 0 {
        order.version = prev;
        return Err("This order was just changed by someone else. Reload it and try again.".into());
    }
    Ok(())
}

pub fn actor(u: &super::auth::UserDoc) -> Actor {
    Actor { id: u.id.clone(), name: u.full_name.clone(), role: u.role.clone() }
}

/// Validates the move, records history, saves, and moves stock (cancel gives it back,
/// reopening takes it again). Always saves, so callers' other edits are never lost.
pub async fn change_status(order: &mut Order, next: &str, by: Actor, reason: &str) -> Result<bool, String> {
    let prev = order.status.clone();
    rules::check_transition(&prev, next)?;
    if prev == next {
        save(order).await?;
        return Ok(false);
    }
    let mut reserved_here = false;
    if prev == "Cancelled" {
        reserved_here = stock::reserve_order(order)
            .await
            .map_err(|e| format!("{e}. Restock it before reopening this order."))?;
    }
    let note = rules::clean(reason, 500);
    order.status = next.to_string();
    if next == "Cancelled" && !note.is_empty() {
        order.cancel_reason = note.clone();
    }
    order.status_history.push(StatusEvent { status: next.to_string(), at: now_ms(), by, reason: note });
    if let Err(e) = save(order).await {
        if reserved_here {
            let _ = stock::release_order(order).await;
        }
        return Err(e);
    }
    if next == "Cancelled" {
        if let Err(e) = stock::release_order(order).await {
            eprintln!("Stock release failed for cancelled order {}: {e}", order.order_id);
        }
    }
    Ok(true)
}

pub async fn find(id: &str) -> Option<Order> {
    col::<Order>(ORDERS).find_one(doc! { "$or": [{ "_id": id }, { "order_id": id }] }).await.ok().flatten()
}

/// Order history for one phone number: COD shops use it to spot customers who often refuse parcels.
pub async fn stats_for_phone(key: &str) -> CustomerStats {
    if key.is_empty() {
        return CustomerStats::default();
    }
    let orders = super::db::find_vec(&col::<Order>(ORDERS), doc! { "phone_digits": key }, None, None).await.unwrap_or_default();
    stats_of(orders.iter())
}

pub fn stats_of<'a>(orders: impl Iterator<Item = &'a Order>) -> CustomerStats {
    let mut s = CustomerStats::default();
    for o in orders {
        s.total_orders += 1;
        match o.status.as_str() {
            "Delivered" => {
                s.delivered += 1;
                s.total_spent += o.total;
            }
            "Cancelled" => s.cancelled += 1,
            _ => {}
        }
        s.last_order_at = s.last_order_at.max(o.created_at);
    }
    s
}

/// A query that looks like a phone number -> digits to search for.
pub fn phone_digits_query(q: &str) -> String {
    if !q.chars().all(|c| c.is_ascii_digit() || " ()+-".contains(c)) {
        return String::new();
    }
    let mut d: String = q.chars().filter(char::is_ascii_digit).collect();
    if d.len() > 11 && d.starts_with("88") {
        d = d[2..].to_string();
    }
    if d.len() >= 3 { d } else { String::new() }
}

/// (base, filter): base ignores the status tab (it feeds the tab counts).
pub fn filters(q: &OrderQuery) -> (Document, Document) {
    let mut and: Vec<Bson> = vec![];
    let text = q.q.trim();
    if !text.is_empty() {
        let re = bson::Regex { pattern: regex_escape(text), options: "i".into() };
        let mut or: Vec<Bson> = ["order_id", "customer_name", "shipping.full_name", "email", "shipping.email"]
            .iter()
            .map(|f| Bson::Document(doc! { *f: re.clone() }))
            .collect();
        let d = phone_digits_query(text);
        if !d.is_empty() {
            or.push(Bson::Document(doc! { "phone_digits": { "$regex": &d } }));
            or.push(Bson::Document(doc! { "shipping.phone": { "$regex": &d } }));
        }
        and.push(Bson::Document(doc! { "$or": or }));
    }
    let from = rules::dhaka_day_start(&q.from);
    let to = rules::dhaka_day_start(&q.to);
    if from.is_some() || to.is_some() {
        let mut range = doc! {};
        if let Some(f) = from {
            range.insert("$gte", f);
        }
        if let Some(t) = to {
            range.insert("$lt", t + rules::DAY_MS);
        }
        and.push(Bson::Document(doc! { "created_at": range }));
    }
    match q.payment.as_str() {
        "cod" => and.push(Bson::Document(doc! { "payment_method": "cash-on-delivery" })),
        "" => {}
        other => and.push(Bson::Document(doc! { "payment_method": other })),
    }
    let base = if and.is_empty() { doc! {} } else { doc! { "$and": and.clone() } };
    let statuses = rules::tab_statuses(&q.status);
    let filter = if statuses.is_empty() {
        base.clone()
    } else {
        let mut all = and;
        all.push(Bson::Document(doc! { "status": { "$in": statuses.to_vec() } }));
        doc! { "$and": all }
    };
    (base, filter)
}

pub fn sort_of(s: &str) -> Document {
    match s {
        "created_at" => doc! { "created_at": 1, "_id": 1 },
        "-total" => doc! { "total": -1, "_id": -1 },
        "total" => doc! { "total": 1, "_id": 1 },
        _ => doc! { "created_at": -1, "_id": -1 },
    }
}

pub fn new_order_id() -> String {
    let mut n = now_ms() as u64;
    let mut b36 = String::new();
    while n > 0 {
        b36.insert(0, char::from_digit((n % 36) as u32, 36).unwrap().to_ascii_uppercase());
        n /= 36;
    }
    format!("ORD-{b36}{:06X}", rand::random::<u32>() & 0xFF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_queries() {
        assert_eq!(phone_digits_query("+880 1712-345678"), "01712345678");
        assert_eq!(phone_digits_query("ORD-12"), "");
        assert_eq!(phone_digits_query("12"), "");
    }

    #[test]
    fn filter_shapes() {
        let q = OrderQuery { status: "processing".into(), q: "rahim".into(), ..Default::default() };
        let (base, filter) = filters(&q);
        assert_eq!(base.get_array("$and").unwrap().len(), 1);
        assert_eq!(filter.get_array("$and").unwrap().len(), 2);
        let (b, f) = filters(&OrderQuery::default());
        assert!(b.is_empty() && f.is_empty());
    }

    #[test]
    fn order_ids_are_unique_shape() {
        let a = new_order_id();
        assert!(a.starts_with("ORD-") && a.len() > 10);
        assert_ne!(a, new_order_id());
    }

    #[test]
    fn stats() {
        let o = |s: &str, t| Order { status: s.into(), total: t, created_at: t, ..Default::default() };
        let all = [o("Delivered", 100), o("Cancelled", 50), o("Processing", 70)];
        let s = stats_of(all.iter());
        assert_eq!((s.total_orders, s.delivered, s.cancelled, s.total_spent, s.last_order_at), (3, 1, 1, 100, 100));
    }
}
