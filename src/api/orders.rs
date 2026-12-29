use crate::model::*;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CartLine {
    pub product_id: String,
    pub variant_id: String,
    pub quantity: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderInput {
    pub items: Vec<CartLine>,
    pub shipping: Shipping,
    pub notes: String,
    pub coupon_code: String,
}

/// The admin list's filters; also the CSV export's query string.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderQuery {
    pub q: String,
    /// Tab: processing | shipped | delivered | cancelled | "" (all).
    pub status: String,
    /// YYYY-MM-DD in Dhaka.
    pub from: String,
    pub to: String,
    pub payment: String,
    /// -created_at (default) | created_at | -total | total
    pub sort: String,
    pub page: u64,
    pub limit: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TabCounts {
    pub all: u64,
    pub processing: u64,
    pub shipped: u64,
    pub delivered: u64,
    pub cancelled: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderPage {
    pub items: Vec<Order>,
    pub total: u64,
    pub page: u64,
    pub limit: i64,
    pub counts: TabCounts,
}

/// What staff see of one order: the order, the statuses it may move to, the phone's history.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderDetail {
    pub order: Order,
    pub allowed: Vec<String>,
    pub stats: CustomerStats,
}

/// Staff edits; `None` leaves a field as it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderPatch {
    pub delivery_fee: Option<i64>,
    pub discount: Option<i64>,
    pub notes: Option<String>,
    pub staff_note: Option<String>,
    pub shipping: Option<Shipping>,
    /// verified | unverified (manual bKash / Nagad payments only).
    pub payment_status: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BulkResult {
    pub id: String,
    pub ok: bool,
    pub changed: bool,
    pub error: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BulkReport {
    pub results: Vec<BulkResult>,
    pub ok: usize,
    pub failed: usize,
}

pub const MAX_BULK: usize = 100;

// ---------- storefront ----------

/// Prices, delivery fee and discount come from the server only; stock is reserved atomically.
#[server(input = Json)]
pub async fn place_order(input: OrderInput) -> Result<Order, ServerFnError> {
    use crate::rules::*;
    use crate::server::db::*;
    use crate::server::{auth, orders, stock};
    use std::collections::HashMap;
    let user = auth::current_user().await;
    if input.items.is_empty() {
        return Err(super::err("Your cart is empty"));
    }
    if input.items.len() > MAX_ORDER_LINES {
        return Err(super::err("Too many items in one order"));
    }
    if input.items.iter().any(|i| i.quantity < 1 || i.quantity > MAX_ITEM_QUANTITY) {
        return Err(super::err(format!("Quantity must be between 1 and {MAX_ITEM_QUANTITY}")));
    }
    let ids: Vec<String> = input.items.iter().map(|i| i.product_id.clone()).collect();
    let products = find_vec(&col::<Product>(PRODUCTS), bson::doc! { "_id": { "$in": &ids }, "is_active": true }, None, None)
        .await
        .map_err(super::db_err)?;
    let by_id: HashMap<&str, &Product> = products.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut items = vec![];
    for line in &input.items {
        let Some(p) = by_id.get(line.product_id.as_str()) else {
            return Err(super::err("Some products in your cart are no longer available. Please update your cart."));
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
                return Err(super::err(format!("Choose the options for {}", p.name)));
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

    let s = input.shipping;
    let shipping = Shipping {
        full_name: clean(&s.full_name, 100),
        phone: phone_key(&s.phone),
        email: clean(&s.email, 254).to_lowercase(),
        address: clean(&s.address, 300),
        district: clean(&s.district, 60),
        thana: clean(&s.thana, 60),
    };
    if shipping.full_name.is_empty() || shipping.address.len() < 5 || shipping.district.is_empty() {
        return Err(super::err("Name, phone, address and district are required"));
    }
    if !valid_mobile(&shipping.phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX)"));
    }
    if !shipping.email.is_empty() && !is_email(&shipping.email) {
        return Err(super::err("Please enter a valid email address"));
    }
    let subtotal: i64 = items.iter().map(|i| i.price * i.quantity).sum();
    let delivery = delivery_fee(&shipping.district);
    let discount = coupon_discount(&input.coupon_code, subtotal).min(subtotal);

    stock::reserve(&stock::merge_lines(&items)).await.map_err(super::err)?;
    let now = now_ms();
    let mut order = Order {
        id: new_id(),
        order_id: orders::new_order_id(),
        customer_id: user.as_ref().map(|u| u.id.clone()).unwrap_or_default(),
        customer_name: shipping.full_name.clone(),
        phone: shipping.phone.clone(),
        phone_digits: shipping.phone.clone(),
        email: shipping.email.clone(),
        shipping,
        items,
        subtotal,
        delivery_fee: delivery,
        discount,
        coupon_code: if discount > 0 { input.coupon_code.trim().to_uppercase() } else { String::new() },
        total: subtotal + delivery - discount,
        status: "Processing".into(),
        payment_method: "cash-on-delivery".into(),
        notes: clean(&input.notes, 500),
        stock_reserved: true,
        status_history: vec![StatusEvent { status: "Processing".into(), at: now, ..Default::default() }],
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    if let Err(e) = col::<Order>(ORDERS).insert_one(&order).await {
        stock::release(&stock::merge_lines(&order.items)).await;
        return Err(super::db_err(e));
    }
    order.version = 0;
    Ok(customer_view(order))
}

/// The signed-in customer's orders, newest first.
#[server(input = Json)]
pub async fn my_orders() -> Result<Vec<Order>, ServerFnError> {
    use crate::server::db::*;
    let u = crate::server::auth::require_user().await?;
    let list = find_vec(&col::<Order>(ORDERS), bson::doc! { "customer_id": &u.id }, Some(bson::doc! { "created_at": -1 }), Some(100))
        .await
        .map_err(super::db_err)?;
    Ok(list.into_iter().map(crate::rules::customer_view).collect())
}

/// Track by order ID; the phone must match, so order IDs alone reveal nothing.
#[server(input = Json)]
pub async fn track_order(order_id: String, phone: String) -> Result<Order, ServerFnError> {
    let o = crate::server::orders::find(order_id.trim()).await.ok_or_else(|| super::err("Order not found"))?;
    if o.phone_digits != crate::rules::phone_key(&phone) {
        return Err(super::err("Order not found"));
    }
    Ok(crate::rules::public_view(o))
}

#[server(input = Json)]
pub async fn cancel_my_order(id: String, reason: String) -> Result<Order, ServerFnError> {
    use crate::server::orders;
    let u = crate::server::auth::require_user().await?;
    let mut o = orders::find(&id).await.ok_or_else(|| super::err("Order not found"))?;
    if o.customer_id != u.id {
        return Err(super::err("Not authorized to update this order"));
    }
    if !crate::rules::customer_can_cancel(&o.status) {
        return Err(super::err("This order can no longer be cancelled"));
    }
    orders::change_status(&mut o, "Cancelled", orders::actor(&u), &reason).await.map_err(super::err)?;
    Ok(crate::rules::customer_view(o))
}

// ---------- admin ----------

#[server(input = Json)]
pub async fn admin_orders(query: OrderQuery) -> Result<OrderPage, ServerFnError> {
    use crate::server::db::*;
    use crate::server::orders::{filters, sort_of};
    crate::server::auth::require_staff().await?;
    let (base, filter) = filters(&query);
    let page = query.page.max(1);
    let limit = if query.limit > 0 { query.limit.min(100) } else { 20 };
    let orders = col::<Order>(ORDERS);
    let items = {
        use futures::TryStreamExt;
        orders
            .find(filter.clone())
            .sort(sort_of(&query.sort))
            .skip((page - 1) * limit as u64)
            .limit(limit)
            .await
            .map_err(super::db_err)?
            .try_collect::<Vec<_>>()
            .await
            .map_err(super::db_err)?
    };
    let total = orders.count_documents(filter).await.map_err(super::db_err)?;
    let mut counts = TabCounts::default();
    let rows = {
        use futures::TryStreamExt;
        orders
            .aggregate(vec![bson::doc! { "$match": base }, bson::doc! { "$group": { "_id": "$status", "n": { "$sum": 1 } } }])
            .await
            .map_err(super::db_err)?
            .try_collect::<Vec<_>>()
            .await
            .map_err(super::db_err)?
    };
    for r in rows {
        let n = r.get_i32("n").map(|n| n as u64).or_else(|_| r.get_i64("n").map(|n| n as u64)).unwrap_or(0);
        counts.all += n;
        match crate::rules::status_tab(r.get_str("_id").unwrap_or("")) {
            "processing" => counts.processing += n,
            "shipped" => counts.shipped += n,
            "delivered" => counts.delivered += n,
            "cancelled" => counts.cancelled += n,
            _ => {}
        }
    }
    Ok(OrderPage { items, total, page, limit, counts })
}

#[server(input = Json)]
pub async fn admin_order(id: String) -> Result<OrderDetail, ServerFnError> {
    use crate::server::orders;
    crate::server::auth::require_staff().await?;
    let order = orders::find(&id).await.ok_or_else(|| super::err("Order not found"))?;
    let stats = orders::stats_for_phone(&order.phone_digits).await;
    let allowed = crate::rules::allowed_next(&order.status).into_iter().map(String::from).collect();
    Ok(OrderDetail { order, allowed, stats })
}

#[server(input = Json)]
pub async fn set_order_status(id: String, status: String, reason: String) -> Result<Order, ServerFnError> {
    use crate::server::orders;
    let u = crate::server::auth::require_staff().await?;
    let mut o = orders::find(&id).await.ok_or_else(|| super::err("Order not found"))?;
    orders::change_status(&mut o, &status, orders::actor(&u), &reason).await.map_err(super::err)?;
    Ok(o)
}

/// Delivery fee and discount are frozen once Delivered (the money is final).
#[server(input = Json)]
pub async fn update_order(id: String, patch: OrderPatch) -> Result<Order, ServerFnError> {
    use crate::rules::clean;
    use crate::server::{db::now_ms, orders};
    let u = crate::server::auth::require_staff().await?;
    let mut o = orders::find(&id).await.ok_or_else(|| super::err("Order not found"))?;
    let delivered = o.status == "Delivered";
    let fee = patch.delivery_fee.map(|f| f.max(0)).unwrap_or(o.delivery_fee);
    let discount = patch.discount.map(|d| d.max(0)).unwrap_or(o.discount);
    if delivered && (fee != o.delivery_fee || discount != o.discount) {
        return Err(super::err("This order is delivered, so its delivery fee and discount can no longer change."));
    }
    if let Some(ps) = &patch.payment_status {
        if !matches!(ps.as_str(), "verified" | "unverified") {
            return Err(super::err("Payment status is verified or unverified"));
        }
        let Some(p) = o.payment.as_mut().filter(|p| !p.transaction_id.is_empty()) else {
            return Err(super::err("This order has no bKash or Nagad payment to verify"));
        };
        p.status = ps.clone();
        let verified = ps == "verified";
        p.verified_at = if verified { now_ms() } else { 0 };
        p.verified_by = if verified { orders::actor(&u) } else { Default::default() };
    }
    o.delivery_fee = fee;
    o.discount = discount;
    if let Some(n) = patch.notes {
        o.notes = clean(&n, 500);
    }
    if let Some(n) = patch.staff_note {
        o.staff_note = clean(&n, 1000);
    }
    if let Some(s) = patch.shipping {
        o.shipping = Shipping {
            full_name: clean(&s.full_name, 100),
            phone: clean(&s.phone, 20),
            email: clean(&s.email, 254),
            address: clean(&s.address, 300),
            district: clean(&s.district, 60),
            thana: clean(&s.thana, 60),
        };
        o.customer_name = o.shipping.full_name.clone();
        o.phone = o.shipping.phone.clone();
    }
    if !delivered {
        o.subtotal = o.items.iter().map(|i| i.price * i.quantity).sum();
        o.total = (o.subtotal + o.delivery_fee - o.discount).max(0);
    }
    orders::save(&mut o).await.map_err(super::err)?;
    Ok(o)
}

/// One order at a time, each loaded fresh; one failure never stops the rest.
#[server(input = Json)]
pub async fn bulk_order_status(ids: Vec<String>, status: String, reason: String) -> Result<BulkReport, ServerFnError> {
    use crate::server::orders;
    let u = crate::server::auth::require_staff().await?;
    let mut ids: Vec<String> = ids.into_iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect();
    ids.dedup();
    if ids.is_empty() || ids.len() > MAX_BULK {
        return Err(super::err(format!("Send between 1 and {MAX_BULK} order ids")));
    }
    if !crate::rules::is_status(&status) {
        return Err(super::err("Invalid order status"));
    }
    let mut report = BulkReport::default();
    for id in ids {
        let r = match orders::find(&id).await {
            None => BulkResult { id, error: "Order not found".into(), ..Default::default() },
            Some(mut o) => match orders::change_status(&mut o, &status, orders::actor(&u), &reason).await {
                Ok(changed) => BulkResult { id: o.order_id, ok: true, changed, ..Default::default() },
                Err(e) => BulkResult { id: o.order_id, error: e, ..Default::default() },
            },
        };
        if r.ok { report.ok += 1 } else { report.failed += 1 }
        report.results.push(r);
    }
    Ok(report)
}
