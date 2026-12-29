use crate::model::*;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CartLine {
    pub product_id: String,
    pub variant_id: String,
    /// Non-empty when the line is a combo deal (`product_id` then mirrors it).
    pub combo_id: String,
    pub quantity: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderInput {
    pub items: Vec<CartLine>,
    pub shipping: Shipping,
    pub notes: String,
    pub coupon_code: String,
    /// cash-on-delivery | bkash | nagad (manual) | online-<gateway>; empty = COD.
    pub payment_method: String,
    /// Manual bKash/Nagad only.
    pub transaction_id: String,
    pub sender_number: String,
}

/// Panel-created order: same lines/shipping as checkout, plus staff choices.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ManualOrderInput {
    pub items: Vec<CartLine>,
    pub shipping: Shipping,
    pub notes: String,
    /// None = fee by district.
    pub delivery_fee: Option<i64>,
    pub discount: i64,
    /// cash-on-delivery | bkash | nagad
    pub payment_method: String,
    pub transaction_id: String,
    pub sender_number: String,
    /// pending | confirmed | Processing
    pub status: String,
}

/// The admin list's filters; also the CSV export's query string.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderQuery {
    pub q: String,
    /// Tab: processing | shipped | delivered | cancelled | "" (all). Legacy; tile wins.
    pub status: String,
    /// Stat tile: "" (all) | today | to_pack | with_courier | reached | wont_deliver.
    pub tile: String,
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
    /// Stat tiles: created today (Dhaka), confirmed+Processing, Shipped, Delivered, Cancelled.
    pub today: u64,
    pub to_pack: u64,
    pub with_courier: u64,
    pub reached: u64,
    pub wont_deliver: u64,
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
    let user = crate::server::auth::current_user().await;
    let customer_id = user.as_ref().map(|u| u.id.clone()).unwrap_or_default();
    // Payment choice is checked against shop/payment settings, never trusted.
    let public = crate::server::payments::public_shop().await.map_err(super::err)?;
    let method = if input.payment_method.trim().is_empty() { "cash-on-delivery" } else { input.payment_method.trim() };
    match method {
        "cash-on-delivery" if public.cod_enabled => {}
        "bkash" if !public.manual_bkash_number.trim().is_empty() => {}
        "nagad" if !public.manual_nagad_number.trim().is_empty() => {}
        m if m.strip_prefix("online-").map(|gw| public.gateways_for("checkout").iter().any(|g| g.gateway == gw)).unwrap_or(false) => {}
        _ => return Err(super::err("Choose a payment method available at checkout")),
    }
    if matches!(method, "bkash" | "nagad") {
        if input.transaction_id.trim().is_empty() {
            return Err(super::err("Enter the Transaction ID after sending the money"));
        }
        if !crate::rules::valid_mobile(&input.sender_number) {
            return Err(super::err("Enter the number you sent the money from"));
        }
    }
    let opts = crate::server::orders::CreateOpts {
        payment_method: method.to_string(),
        transaction_id: input.transaction_id.clone(),
        sender_number: input.sender_number.clone(),
        ..Default::default()
    };
    let order = crate::server::orders::create_order(&input, &customer_id, &opts).await.map_err(super::err)?;
    Ok(crate::rules::customer_view(order))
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
            .aggregate(vec![bson::doc! { "$match": base.clone() }, bson::doc! { "$group": { "_id": "$status", "n": { "$sum": 1 } } }])
            .await
            .map_err(super::db_err)?
            .try_collect::<Vec<_>>()
            .await
            .map_err(super::db_err)?
    };
    for r in rows {
        let n = r.get_i32("n").map(|n| n as u64).or_else(|_| r.get_i64("n").map(|n| n as u64)).unwrap_or(0);
        counts.all += n;
        let status = r.get_str("_id").unwrap_or("");
        match crate::rules::status_tab(status) {
            "processing" => counts.processing += n,
            "shipped" => counts.shipped += n,
            "delivered" => counts.delivered += n,
            "cancelled" => counts.cancelled += n,
            _ => {}
        }
        if matches!(status, "confirmed" | "Processing") {
            counts.to_pack += n;
        }
    }
    counts.with_courier = counts.shipped;
    counts.reached = counts.delivered;
    counts.wont_deliver = counts.cancelled;
    // Today = created since Dhaka midnight, within the same base filters.
    let today_from = crate::rules::dhaka_day_floor(now_ms());
    let today_filter = if base.is_empty() {
        bson::doc! { "created_at": { "$gte": today_from } }
    } else {
        bson::doc! { "$and": [base, { "created_at": { "$gte": today_from } }] }
    };
    counts.today = orders.count_documents(today_filter).await.map_err(super::db_err)?;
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
        let Some(p) = o.payment.as_mut().filter(|p| p.gateway.is_empty() && !p.transaction_id.is_empty()) else {
            return Err(super::err("This order has no manual bKash or Nagad payment to verify (online payments verify via the gateway)"));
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

/// Staff create an order by hand (phone/Facebook orders). Reuses the checkout core:
/// catalog prices, atomic stock reservation; delivery charge and payment are staff-set.
#[server(input = Json)]
pub async fn manual_create_order(input: ManualOrderInput) -> Result<Order, ServerFnError> {
    use crate::server::orders::{self, CreateOpts};
    let me = crate::server::auth::require_staff().await?;
    if !matches!(input.payment_method.as_str(), "cash-on-delivery" | "bkash" | "nagad") {
        return Err(super::err("Payment method must be cash on delivery, bKash or Nagad"));
    }
    if !matches!(input.status.as_str(), "pending" | "confirmed" | "Processing") {
        return Err(super::err("A new order starts as pending, confirmed or Processing"));
    }
    if input.delivery_fee.map(|f| f < 0).unwrap_or(false) || input.discount < 0 {
        return Err(super::err("Delivery charge and discount cannot be negative"));
    }
    let order_input = OrderInput { items: input.items, shipping: input.shipping, notes: input.notes, ..Default::default() };
    let opts = CreateOpts {
        delivery_fee: input.delivery_fee,
        discount: Some(input.discount),
        payment_method: input.payment_method,
        transaction_id: input.transaction_id,
        sender_number: input.sender_number,
        status: input.status,
        staff_note: format!("Manual order created by {}", me.full_name),
        by: orders::actor(&me),
        source: String::new(),
        campaign: String::new(),
        ad: String::new(),
    };
    orders::create_order(&order_input, "", &opts).await.map_err(super::err)
}

/// Admin only. Stock goes back only when the goods never left (pending/confirmed/
/// Processing); shipped or delivered parcels are gone, so deleting must not restock them.
#[server(input = Json)]
pub async fn delete_order(id: String) -> Result<(), ServerFnError> {
    use crate::server::{db::*, orders, stock};
    crate::server::auth::require_admin().await?;
    let mut o = orders::find(&id).await.ok_or_else(|| super::err("Order not found"))?;
    if matches!(o.status.as_str(), "pending" | "confirmed" | "Processing") && o.stock_reserved {
        stock::release_order(&mut o).await.map_err(|e| super::err(e.to_string()))?;
    }
    col::<Order>(ORDERS).delete_one(bson::doc! { "_id": &o.id }).await.map_err(super::db_err)?;
    Ok(())
}

/// Orders for the print pages, in the order the ids were given. Staff only.
#[server(input = Json)]
pub async fn print_orders(ids: Vec<String>) -> Result<Vec<Order>, ServerFnError> {
    use crate::server::orders;
    crate::server::auth::require_staff().await?;
    let ids: Vec<String> = ids.into_iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).take(MAX_BULK).collect();
    let mut out = vec![];
    for id in ids {
        if let Some(o) = orders::find(&id).await {
            out.push(o);
        }
    }
    Ok(out)
}
