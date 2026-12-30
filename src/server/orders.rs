//! The single path for saving an order and changing its status, plus the admin list filters.

use super::db::{col, find_vec, new_id, now_ms, regex_escape, COMBOS, ORDERS, PRODUCTS};
use super::stock;
use crate::api::orders::{OrderInput, OrderQuery};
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
    order.status_history.push(StatusEvent { status: next.to_string(), at: now_ms(), by: by.clone(), reason: note });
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
    if next == "Delivered" && prev != "Delivered" {
        // Finance auto-booking (sale income + COGS); best-effort, never blocks delivery.
        super::finance::on_order_delivered(order, &by).await;
    }
    // Customer push / shipped SMS (Phase 10): spawned so a slow push service or
    // SMS gateway can never delay or fail the status change itself.
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        let (order, status) = (order.clone(), next.to_string());
        handle.spawn(super::notifications::on_order_status(order, status));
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
    // Stat tile wins; the old status tab still works for saved links.
    let statuses: &[&str] = if !q.tile.is_empty() { rules::tile_statuses(&q.tile) } else { rules::tab_statuses(&q.status) };
    let mut all = and;
    if !statuses.is_empty() {
        all.push(Bson::Document(doc! { "status": { "$in": statuses.to_vec() } }));
    }
    if q.tile == "today" {
        all.push(Bson::Document(doc! { "created_at": { "$gte": rules::dhaka_day_floor(now_ms()) } }));
    }
    let filter = if all.is_empty() { doc! {} } else { doc! { "$and": all } };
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

/// Staff overrides for a panel-created order; defaults are the storefront checkout's.
#[derive(Clone, Debug, Default)]
pub struct CreateOpts {
    /// None = fee by district.
    pub delivery_fee: Option<i64>,
    /// None = coupon discount.
    pub discount: Option<i64>,
    /// cash-on-delivery | bkash | nagad (manual) | online-bkash | online-nagad | online-sslcommerz
    pub payment_method: String,
    pub transaction_id: String,
    pub sender_number: String,
    /// Starting status; empty = Processing (storefront).
    pub status: String,
    pub staff_note: String,
    /// Who created it, for the status history (panel orders).
    pub by: Actor,
    /// "" (storefront) | "landing:<slug>".
    pub source: String,
    pub campaign: String,
    pub ad: String,
}

/// The one order-creation path: storefront checkout and the panel's manual order both land
/// here. Prices come from the catalog, stock is reserved atomically, and a failed insert
/// gives the stock back.
pub async fn create_order(input: &OrderInput, customer_id: &str, opts: &CreateOpts) -> Result<Order, String> {
    use std::collections::HashMap;
    if input.items.is_empty() {
        return Err("Your cart is empty".into());
    }
    if input.items.len() > rules::MAX_ORDER_LINES {
        return Err("Too many items in one order".into());
    }
    if input.items.iter().any(|i| i.quantity < 1 || i.quantity > rules::MAX_ITEM_QUANTITY) {
        return Err(format!("Quantity must be between 1 and {}", rules::MAX_ITEM_QUANTITY));
    }
    // Cap applies per product+variant+combo after merging split lines.
    {
        let mut merged: std::collections::HashMap<(&str, &str, &str), i64> = std::collections::HashMap::new();
        for i in &input.items {
            *merged.entry((&i.product_id, &i.variant_id, &i.combo_id)).or_default() += i.quantity;
        }
        if merged.values().any(|q| *q > rules::MAX_ITEM_QUANTITY) {
            return Err(format!("Quantity must be between 1 and {}", rules::MAX_ITEM_QUANTITY));
        }
    }
    let ids: Vec<String> = input.items.iter().filter(|i| i.combo_id.is_empty()).map(|i| i.product_id.clone()).collect();
    let products = find_vec(&col::<Product>(PRODUCTS), doc! { "_id": { "$in": &ids }, "is_active": true }, None, None)
        .await
        .map_err(|e| e.to_string())?;
    let by_id: HashMap<&str, &Product> = products.iter().map(|p| (p.id.as_str(), p)).collect();
    let combo_ids: Vec<String> = input.items.iter().filter(|i| !i.combo_id.is_empty()).map(|i| i.combo_id.clone()).collect();
    let mut combos = find_vec(&col::<Combo>(COMBOS), doc! { "_id": { "$in": &combo_ids }, "is_active": true }, None, None)
        .await
        .map_err(|e| e.to_string())?;
    super::combos::price_combos(&mut combos).await;
    let combo_by_id: HashMap<&str, &Combo> = combos.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut items = vec![];
    for line in &input.items {
        if !line.combo_id.is_empty() {
            let Some(c) = combo_by_id.get(line.combo_id.as_str()) else {
                return Err("Some combo deals in your cart are no longer available. Please update your cart.".into());
            };
            items.push(OrderItem {
                product_id: c.id.clone(),
                name: c.name.clone(),
                image: c.images.first().cloned().unwrap_or_default(),
                price: c.price,
                quantity: line.quantity,
                cost_price: c.cost_price,
                combo_id: c.id.clone(),
                combo_items: c.items.clone(),
                ..Default::default()
            });
            continue;
        }
        let Some(p) = by_id.get(line.product_id.as_str()) else {
            return Err("Some products in your cart are no longer available. Please update your cart.".into());
        };
        let mut item = OrderItem {
            product_id: p.id.clone(),
            name: p.name.clone(),
            image: p.images.first().cloned().unwrap_or_default(),
            price: p.price,
            quantity: line.quantity,
            cost_price: p.cost_price,
            ..Default::default()
        };
        if !p.variants.is_empty() {
            let Some(v) = p.variants.iter().find(|v| v.id == line.variant_id && v.is_active) else {
                return Err(format!("Choose the options for {}", p.name));
            };
            let kind = |k: &str| p.options.iter().find(|o| o.kind == k).and_then(|o| v.attrs.get(&o.name)).cloned().unwrap_or_default();
            item.variant_id = v.id.clone();
            item.variant_label = v.label.clone();
            item.sku = v.sku.clone();
            item.price = v.price;
            item.size = kind("size");
            item.color = kind("color");
            item.cost_price = if v.cost_price > 0 { v.cost_price } else { p.cost_price };
            if let Some(img) = v.images.first() {
                item.image = img.clone();
            }
        }
        items.push(item);
    }

    let s = &input.shipping;
    let shipping = Shipping {
        full_name: rules::clean(&s.full_name, 100),
        phone: rules::phone_key(&s.phone),
        email: rules::clean(&s.email, 254).to_lowercase(),
        address: rules::clean(&s.address, 300),
        district: rules::clean(&s.district, 60),
        thana: rules::clean(&s.thana, 60),
    };
    if shipping.full_name.is_empty() || shipping.address.len() < 5 || shipping.district.is_empty() {
        return Err("Name, phone, address and district are required".into());
    }
    if !rules::valid_mobile(&shipping.phone) {
        return Err("Enter a valid mobile number (01XXXXXXXXX)".into());
    }
    if !shipping.email.is_empty() && !rules::is_email(&shipping.email) {
        return Err("Please enter a valid email address".into());
    }
    let subtotal: i64 = items.iter().map(|i| i.price * i.quantity).sum();
    let delivery = opts.delivery_fee.map(|f| f.max(0)).unwrap_or_else(|| rules::delivery_fee(&shipping.district));
    let discount = opts.discount.map(|d| d.max(0)).unwrap_or_else(|| rules::coupon_discount(&input.coupon_code, subtotal)).min(subtotal);
    let payment_method = if opts.payment_method.is_empty() { "cash-on-delivery".to_string() } else { opts.payment_method.clone() };
    let payment = if matches!(payment_method.as_str(), "bkash" | "nagad") && !opts.transaction_id.trim().is_empty() {
        Some(PaymentInfo {
            status: "unverified".into(),
            transaction_id: rules::clean(&opts.transaction_id, 60),
            number: rules::phone_key(&opts.sender_number),
            ..Default::default()
        })
    } else if let Some(gateway) = payment_method.strip_prefix("online-") {
        // Online gateway chosen at checkout/landing: pending until start_payment +
        // the gateway callback settle it (expiry sweep guards the unpaid window).
        Some(PaymentInfo { gateway: gateway.to_string(), state: "pending".into(), ..Default::default() })
    } else {
        None
    };
    let status = if opts.status.is_empty() { "Processing".to_string() } else { opts.status.clone() };

    stock::reserve(&stock::merge_lines(&items)).await.map_err(|e| e.to_string())?;
    let now = now_ms();
    let order = Order {
        id: new_id(),
        order_id: new_order_id(),
        customer_id: customer_id.to_string(),
        customer_name: shipping.full_name.clone(),
        phone: shipping.phone.clone(),
        phone_digits: shipping.phone.clone(),
        email: shipping.email.clone(),
        shipping,
        items,
        subtotal,
        delivery_fee: delivery,
        discount,
        coupon_code: if discount > 0 && opts.discount.is_none() { input.coupon_code.trim().to_uppercase() } else { String::new() },
        total: subtotal + delivery - discount,
        status: status.clone(),
        payment_method,
        payment,
        notes: rules::clean(&input.notes, 500),
        staff_note: rules::clean(&opts.staff_note, 1000),
        source: rules::clean(&opts.source, 160),
        campaign: rules::clean(&opts.campaign, 120),
        ad: rules::clean(&opts.ad, 120),
        stock_reserved: true,
        status_history: vec![StatusEvent { status, at: now, by: opts.by.clone(), ..Default::default() }],
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    if let Err(e) = col::<Order>(ORDERS).insert_one(&order).await {
        stock::release(&stock::merge_lines(&order.items)).await;
        return Err(e.to_string());
    }
    // Bell for storefront orders only; panel-created orders already have staff on them.
    if opts.by.id.is_empty() {
        super::notify::notify_admins(
            "order",
            &format!("New order {}", order.order_id),
            &format!("{} · {}", order.customer_name, crate::model::tk(order.total)),
            &format!("/admin/orders/{}", order.id),
        )
        .await;
    }
    Ok(order)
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
