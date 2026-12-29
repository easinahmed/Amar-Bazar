//! Courier integration: Steadfast + Pathao settings (credentials masked like payment
//! settings), dispatch, status refresh, Pathao area lists, and the fraud check.
//! With no credentials saved every action fails with a clear "courier not configured"
//! error and no order is touched; with credentials the real provider APIs are called
//! and failures come back as plain messages.

use super::db::{col, find_vec, now_ms, COURIER_SETTINGS, FRAUD_CHECKS, ORDERS};
use super::orders;
use crate::model::*;
use crate::rules::{self, clean};
use bson::doc;
use leptos::prelude::ServerFnError;
use serde_json::{json, Value};
use std::time::Duration;

fn db_err(e: impl std::fmt::Display) -> ServerFnError {
    eprintln!("database error: {e}");
    ServerFnError::new("Something went wrong. Please try again.")
}

fn err(msg: impl std::fmt::Display) -> ServerFnError {
    ServerFnError::new(msg.to_string())
}

pub const PROVIDERS: [&str; 2] = ["steadfast", "pathao"];

fn default_base(provider: &str) -> &'static str {
    match provider {
        "steadfast" => "https://portal.steadfast.com.bd/api/v1",
        _ => "https://api-hermes.pathao.com",
    }
}

fn base_url(s: &CourierSettings) -> String {
    let b = s.base_url.trim().trim_end_matches('/');
    if b.is_empty() { default_base(&s.id).to_string() } else { b.to_string() }
}

fn cred<'a>(s: &'a CourierSettings, key: &str) -> &'a str {
    s.credentials.get(key).map(|v| v.trim()).unwrap_or("")
}

// ---------- settings ----------

pub async fn load(provider: &str) -> Result<CourierSettings, ServerFnError> {
    if courier_fields(provider).is_none() {
        return Err(err("Unknown courier provider"));
    }
    Ok(col::<CourierSettings>(COURIER_SETTINGS)
        .find_one(doc! { "_id": provider })
        .await
        .map_err(db_err)?
        .unwrap_or_else(|| CourierSettings::new(provider)))
}

/// Both providers, masked — the only form that may reach the client.
pub async fn load_all_masked() -> Result<Vec<CourierSettings>, ServerFnError> {
    let mut out = vec![];
    for p in PROVIDERS {
        out.push(load(p).await?.masked());
    }
    Ok(out)
}

async fn store(s: &CourierSettings) -> Result<(), ServerFnError> {
    col::<CourierSettings>(COURIER_SETTINGS)
        .replace_one(doc! { "_id": &s.id }, s)
        .upsert(true)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Validates the incoming settings and merges credentials over the stored ones:
/// an empty or masked field keeps the saved secret.
fn merge(incoming: &CourierSettings, stored: &CourierSettings) -> Result<CourierSettings, String> {
    let fields = courier_fields(&incoming.id).ok_or("Unknown courier provider")?;
    let base = incoming.base_url.trim();
    if !base.is_empty() && !base.starts_with("https://") && !base.starts_with("http://") {
        return Err("Base URL must start with https://".into());
    }
    let mut credentials = stored.credentials.clone();
    for (key, value) in &incoming.credentials {
        if !fields.contains(&key.as_str()) {
            return Err(format!("Unknown {} credential field: {key}", incoming.id));
        }
        let value = value.trim();
        if !value.is_empty() && !value.starts_with("••••") {
            credentials.insert(key.clone(), clean(value, 1000));
        }
    }
    Ok(CourierSettings {
        id: incoming.id.clone(),
        enabled: incoming.enabled,
        is_default: incoming.is_default,
        credentials,
        base_url: clean(base, 300),
        weight_kg: if incoming.weight_kg > 0.0 { incoming.weight_kg.min(50.0) } else { 0.5 },
        // Test history is server-owned; the client cannot forge it.
        last_test_at: stored.last_test_at,
        last_test_result: stored.last_test_result.clone(),
        updated_at: now_ms(),
        updated_by: stored.updated_by.clone(),
    })
}

pub async fn save(incoming: CourierSettings, actor: &str) -> Result<Vec<CourierSettings>, ServerFnError> {
    let stored = load(&incoming.id).await?;
    let mut saved = merge(&incoming, &stored).map_err(err)?;
    saved.updated_by = actor.to_string();
    store(&saved).await?;
    if saved.is_default {
        // Only one default: clear the flag on the other provider.
        for p in PROVIDERS.iter().filter(|p| **p != saved.id) {
            col::<CourierSettings>(COURIER_SETTINGS)
                .update_one(doc! { "_id": p }, doc! { "$set": { "is_default": false } })
                .await
                .map_err(db_err)?;
        }
    }
    load_all_masked().await
}

/// The settings to dispatch with, or a clear not-configured error. Checked before any
/// order is loaded or changed.
async fn configured(provider: &str) -> Result<CourierSettings, String> {
    let s = load(provider).await.map_err(|e| e.to_string())?;
    let name = courier_name(provider);
    if !s.enabled {
        return Err(format!("courier not configured: {name} is switched off. Enable it and save its credentials on the Courier page first."));
    }
    let missing = s.missing();
    if !missing.is_empty() {
        return Err(format!(
            "courier not configured: {name} credentials missing ({}). Save them on the Courier page first.",
            missing.join(", ")
        ));
    }
    Ok(s)
}

/// Provider to use when the panel did not pick one: the default, else the only enabled one.
async fn default_provider() -> Result<String, String> {
    let mut enabled = vec![];
    for p in PROVIDERS {
        let s = load(p).await.map_err(|e| e.to_string())?;
        if s.is_default && s.configured() {
            return Ok(p.to_string());
        }
        if s.configured() {
            enabled.push(p);
        }
    }
    match enabled.as_slice() {
        [only] => Ok(only.to_string()),
        _ => Err("courier not configured: no default courier is set up. Save credentials and mark a default on the Courier page first.".into()),
    }
}

async fn resolve_provider(provider: &str) -> Result<CourierSettings, String> {
    let provider = provider.trim().to_lowercase();
    if provider.is_empty() || provider == "default" {
        let p = default_provider().await?;
        configured(&p).await
    } else if courier_fields(&provider).is_some() {
        configured(&provider).await
    } else {
        Err(format!("Unknown courier provider: {provider}"))
    }
}

// ---------- HTTP helpers ----------

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|e| format!("Courier request failed: {e}"))
}

/// Sends a request and parses JSON; provider error messages are surfaced, never swallowed.
async fn send_json(req: reqwest::RequestBuilder, provider: &str) -> Result<Value, String> {
    let name = courier_name(provider);
    let resp = req.send().await.map_err(|e| format!("{name} could not be reached: {e}"))?;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = body
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| body.get("error").and_then(Value::as_str))
            .unwrap_or("");
        return Err(if msg.is_empty() {
            format!("{name} request failed (HTTP {})", status.as_u16())
        } else {
            format!("{name}: {msg} (HTTP {})", status.as_u16())
        });
    }
    Ok(body)
}

fn str_field(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        match v.get(k) {
            Some(Value::String(s)) if !s.is_empty() => return s.clone(),
            Some(Value::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

// ---------- Steadfast ----------

fn steadfast(req: reqwest::RequestBuilder, s: &CourierSettings) -> reqwest::RequestBuilder {
    req.header("Api-Key", cred(s, "api_key")).header("Secret-Key", cred(s, "secret_key"))
}

async fn steadfast_create(s: &CourierSettings, o: &Order, cod: i64) -> Result<(String, String, String), String> {
    let address = [o.shipping.address.as_str(), o.shipping.thana.as_str(), o.shipping.district.as_str()]
        .iter()
        .filter(|p| !p.trim().is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let body = json!({
        "invoice": o.order_id,
        "recipient_name": o.shipping.full_name,
        "recipient_phone": o.shipping.phone,
        "recipient_address": address,
        "cod_amount": cod,
        "note": o.notes,
    });
    let url = format!("{}/create_order", base_url(s));
    let v = send_json(steadfast(client()?.post(&url).json(&body), s), "steadfast").await?;
    let c = v.get("consignment").cloned().unwrap_or(Value::Null);
    let consignment = str_field(&c, &["consignment_id"]);
    if consignment.is_empty() {
        let msg = v.get("message").and_then(Value::as_str).unwrap_or("no consignment id returned");
        return Err(format!("Steadfast did not accept the order: {msg}"));
    }
    Ok((consignment, str_field(&c, &["tracking_code"]), str_field(&c, &["status"])))
}

async fn steadfast_status(s: &CourierSettings, o: &Order) -> Result<String, String> {
    let url = if !o.courier.consignment_id.is_empty() {
        format!("{}/status_by_cid/{}", base_url(s), o.courier.consignment_id)
    } else {
        format!("{}/status_by_trackingcode/{}", base_url(s), o.courier.tracking_code)
    };
    let v = send_json(steadfast(client()?.get(&url), s), "steadfast").await?;
    let status = str_field(&v, &["delivery_status", "status"]);
    if status.is_empty() {
        return Err("Steadfast returned no delivery status".into());
    }
    Ok(status)
}

/// Steadfast fraud history for a phone: (delivered, cancelled, detail) when the API answers.
async fn steadfast_fraud(s: &CourierSettings, phone: &str) -> Result<(i64, i64, String), String> {
    let url = format!("{}/fraud_check/{}", base_url(s), phone);
    let v = send_json(steadfast(client()?.get(&url), s), "steadfast").await?;
    // Providers nest this differently; look one level down as well as at the top.
    let count = |keys: &[&str]| -> i64 {
        let pick = |o: &Value| keys.iter().find_map(|k| o.get(k).and_then(Value::as_i64));
        pick(&v).or_else(|| v.get("data").and_then(pick)).unwrap_or(0)
    };
    let delivered = count(&["delivered", "total_delivered", "success", "delivered_parcel"]);
    let cancelled = count(&["cancelled", "canceled", "total_cancelled", "returned", "cancelled_parcel"]);
    let total = count(&["total", "total_parcel", "total_orders"]);
    let detail = if total > 0 || delivered > 0 || cancelled > 0 {
        format!("Steadfast history: {delivered} delivered, {cancelled} cancelled/returned of {total} parcels.")
    } else {
        "Steadfast fraud check answered with no parcel history for this number.".to_string()
    };
    Ok((delivered, cancelled, detail))
}

// ---------- Pathao ----------

async fn pathao_token(s: &CourierSettings) -> Result<String, String> {
    let url = format!("{}/aladdin/api/v1/issue-token", base_url(s));
    let body = json!({
        "client_id": cred(s, "client_id"),
        "client_secret": cred(s, "client_secret"),
        "grant_type": "password",
        "username": cred(s, "username"),
        "password": cred(s, "password"),
    });
    let v = send_json(client()?.post(&url).json(&body), "pathao").await?;
    let token = str_field(&v, &["access_token"]);
    if token.is_empty() {
        return Err("Pathao did not return an access token — check the client id/secret and username/password.".into());
    }
    Ok(token)
}

async fn pathao_create(s: &CourierSettings, o: &Order, cod: i64) -> Result<(String, String, String), String> {
    if o.courier.pathao_city_id <= 0 || o.courier.pathao_zone_id <= 0 {
        return Err("Pathao city and zone are not set for this order. Pick them in the order's courier panel first — the order was not changed.".into());
    }
    let store_id: i64 = cred(s, "store_id").parse().map_err(|_| "Pathao store_id must be a number".to_string())?;
    let token = pathao_token(s).await?;
    let address = [o.shipping.address.as_str(), o.shipping.thana.as_str(), o.shipping.district.as_str()]
        .iter()
        .filter(|p| !p.trim().is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let mut body = json!({
        "store_id": store_id,
        "merchant_order_id": o.order_id,
        "recipient_name": o.shipping.full_name,
        "recipient_phone": o.shipping.phone,
        "recipient_address": address,
        "recipient_city": o.courier.pathao_city_id,
        "recipient_zone": o.courier.pathao_zone_id,
        "delivery_type": 48,
        "item_type": 2,
        "special_instruction": o.notes,
        "item_quantity": o.item_count().max(1),
        "item_weight": s.weight_kg,
        "amount_to_collect": cod,
        "item_description": o.items.iter().map(|i| format!("{} x{}", i.name, i.quantity)).collect::<Vec<_>>().join(", "),
    });
    if o.courier.pathao_area_id > 0 {
        body["recipient_area"] = json!(o.courier.pathao_area_id);
    }
    let url = format!("{}/aladdin/api/v1/orders", base_url(s));
    let v = send_json(client()?.post(&url).bearer_auth(&token).json(&body), "pathao").await?;
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let consignment = str_field(&data, &["consignment_id"]);
    if consignment.is_empty() {
        let msg = v.get("message").and_then(Value::as_str).unwrap_or("no consignment id returned");
        return Err(format!("Pathao did not accept the order: {msg}"));
    }
    Ok((consignment.clone(), consignment, str_field(&data, &["order_status", "status"])))
}

async fn pathao_status(s: &CourierSettings, o: &Order) -> Result<String, String> {
    let token = pathao_token(s).await?;
    let url = format!("{}/aladdin/api/v1/orders/{}/info", base_url(s), o.courier.consignment_id);
    let v = send_json(client()?.get(&url).bearer_auth(&token), "pathao").await?;
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let status = str_field(&data, &["order_status", "status"]);
    if status.is_empty() {
        return Err("Pathao returned no order status".into());
    }
    Ok(status)
}

async fn pathao_places(path: &str, id_key: &str, name_key: &str) -> Result<Vec<PathaoPlace>, String> {
    let s = configured("pathao").await?;
    let token = pathao_token(&s).await?;
    let url = format!("{}/aladdin/api/v1/{path}", base_url(&s));
    let v = send_json(client()?.get(&url).bearer_auth(&token), "pathao").await?;
    let list = v
        .get("data")
        .and_then(|d| d.get("data"))
        .or_else(|| v.get("data"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .iter()
        .map(|p| PathaoPlace {
            id: p.get(id_key).and_then(Value::as_i64).unwrap_or(0),
            name: str_field(p, &[name_key, "name"]),
        })
        .filter(|p| p.id > 0)
        .collect())
}

pub async fn pathao_cities() -> Result<Vec<PathaoPlace>, String> {
    pathao_places("city-list", "city_id", "city_name").await
}

pub async fn pathao_zones(city_id: i64) -> Result<Vec<PathaoPlace>, String> {
    pathao_places(&format!("cities/{city_id}/zone-list"), "zone_id", "zone_name").await
}

pub async fn pathao_areas(zone_id: i64) -> Result<Vec<PathaoPlace>, String> {
    pathao_places(&format!("zones/{zone_id}/area-list"), "area_id", "area_name").await
}

// ---------- test connection ----------

/// Missing credentials -> a clear stub result and no network call. With credentials a real
/// lightweight call is attempted and any failure is reported, not hidden.
pub async fn test(provider: &str) -> Result<CourierTestResult, ServerFnError> {
    let mut s = load(provider).await?;
    let name = courier_name(provider);
    let missing = s.missing();
    let result = if !missing.is_empty() {
        CourierTestResult {
            provider: provider.to_string(),
            ok: false,
            message: format!("Credentials missing for {name}: {}. Save them first, then test — nothing was contacted.", missing.join(", ")),
            tested_at: now_ms(),
        }
    } else {
        let attempt = match provider {
            "steadfast" => {
                let url = format!("{}/get_balance", base_url(&s));
                match client() {
                    Ok(c) => send_json(steadfast(c.get(&url), &s), provider).await.map(|v| {
                        let bal = v.get("current_balance").and_then(Value::as_f64);
                        match bal {
                            Some(b) => format!("Connected to Steadfast. Current balance: ৳{b:.0}."),
                            None => "Connected to Steadfast.".to_string(),
                        }
                    }),
                    Err(e) => Err(e),
                }
            }
            _ => pathao_token(&s).await.map(|_| "Connected to Pathao (access token received).".to_string()),
        };
        match attempt {
            Ok(message) => CourierTestResult { provider: provider.to_string(), ok: true, message, tested_at: now_ms() },
            Err(message) => CourierTestResult { provider: provider.to_string(), ok: false, message, tested_at: now_ms() },
        }
    };
    s.last_test_at = result.tested_at;
    s.last_test_result = result.message.clone();
    store(&s).await?;
    Ok(result)
}

// ---------- dispatch / status ----------

/// Cash to collect: the full total, minus what was already paid and verified.
/// Manual verified = paid in full; online delivery-charge-only leaves the rest COD.
fn cod_amount(o: &Order) -> i64 {
    match &o.payment {
        Some(p) if p.status == "verified" && p.paid_amount > 0 => (o.total - p.paid_amount).max(0),
        Some(p) if p.status == "verified" => 0,
        _ => o.total.max(0),
    }
}

/// Hands one order to a courier and marks it Shipped. Any failure before the provider
/// accepts leaves the order exactly as it was.
pub async fn dispatch(order_id: &str, provider: &str, by: Actor) -> Result<Order, String> {
    let s = resolve_provider(provider).await?;
    let mut o = orders::find(order_id).await.ok_or("Order not found")?;
    if !o.courier.consignment_id.is_empty() {
        return Err(format!("Already dispatched via {} (consignment {}).", courier_name(&o.courier.provider), o.courier.consignment_id));
    }
    if !rules::dispatchable(&o.status) {
        return Err(format!("An order that is {} cannot be dispatched.", o.status));
    }
    let cod = cod_amount(&o);
    let (consignment, tracking, status) = match s.id.as_str() {
        "steadfast" => steadfast_create(&s, &o, cod).await?,
        _ => pathao_create(&s, &o, cod).await?,
    };
    o.courier.provider = s.id.clone();
    o.courier.consignment_id = consignment.clone();
    o.courier.tracking_code = tracking;
    o.courier.status = if status.is_empty() { "pending".into() } else { status };
    o.courier.cod_amount = cod;
    o.courier.dispatched_at = now_ms();
    let reason = format!("Dispatched via {} (consignment {consignment})", courier_name(&s.id));
    if let Err(e) = orders::change_status(&mut o, "Shipped", by, &reason).await {
        eprintln!("Courier accepted {} consignment {consignment} but saving the order failed: {e}", o.order_id);
        return Err(format!("{} accepted the parcel (consignment {consignment}) but the order could not be saved: {e}. Reload the order.", courier_name(&s.id)));
    }
    Ok(o)
}

pub async fn refresh_status(order_id: &str) -> Result<Order, String> {
    let mut o = orders::find(order_id).await.ok_or("Order not found")?;
    if o.courier.provider.is_empty() || o.courier.consignment_id.is_empty() {
        return Err("This order has not been dispatched to a courier yet.".into());
    }
    let s = configured(&o.courier.provider.clone()).await?;
    let status = match s.id.as_str() {
        "steadfast" => steadfast_status(&s, &o).await?,
        _ => pathao_status(&s, &o).await?,
    };
    o.courier.status = status;
    orders::save(&mut o).await?;
    Ok(o)
}

#[allow(clippy::too_many_arguments)]
pub async fn set_pathao_location(
    order_id: &str,
    city_id: i64,
    zone_id: i64,
    area_id: i64,
    city_name: &str,
    zone_name: &str,
    area_name: &str,
) -> Result<Order, String> {
    let mut o = orders::find(order_id).await.ok_or("Order not found")?;
    o.courier.pathao_city_id = city_id.max(0);
    o.courier.pathao_zone_id = zone_id.max(0);
    o.courier.pathao_area_id = area_id.max(0);
    o.courier.pathao_city_name = clean(city_name, 80);
    o.courier.pathao_zone_name = clean(zone_name, 80);
    o.courier.pathao_area_name = clean(area_name, 80);
    orders::save(&mut o).await?;
    Ok(o)
}

// ---------- courier page overview ----------

pub async fn overview() -> Result<CourierOverview, ServerFnError> {
    let orders_col = col::<Order>(ORDERS);
    let count = |filter: bson::Document| {
        let c = orders_col.clone();
        async move { c.count_documents(filter).await.map_err(db_err) }
    };
    let ready_filter = doc! { "status": { "$in": ["confirmed", "Processing"] } };
    let quick_dispatch = find_vec(&orders_col, ready_filter.clone(), Some(doc! { "created_at": -1 }), Some(20))
        .await
        .map_err(db_err)?;
    Ok(CourierOverview {
        settings: load_all_masked().await?,
        ready_to_ship: count(ready_filter).await?,
        sent_steadfast: count(doc! { "courier.provider": "steadfast" }).await?,
        sent_pathao: count(doc! { "courier.provider": "pathao" }).await?,
        with_courier: count(doc! { "status": "Shipped" }).await?,
        quick_dispatch,
    })
}

// ---------- fraud check ----------

/// Verdict for one phone from this shop's history, plus Steadfast's fraud API when it is
/// configured. Cached per phone per Dhaka day; `refresh` re-checks and re-caches.
pub async fn fraud_for_phone(phone: &str, refresh: bool) -> Result<FraudCheck, String> {
    let phone = rules::phone_key(phone);
    if phone.is_empty() {
        return Err("This order has no usable phone number to check.".into());
    }
    let day = rules::dhaka_date(now_ms());
    let id = format!("{phone}:{day}");
    if !refresh {
        if let Ok(Some(cached)) = col::<FraudCheck>(FRAUD_CHECKS).find_one(doc! { "_id": &id }).await {
            return Ok(cached);
        }
    }
    let stats = orders::stats_for_phone(&phone).await;
    let (mut verdict, mut reasons) = rules::fraud_verdict(stats.total_orders, stats.delivered, stats.cancelled);
    let mut sources = vec!["own history".to_string()];
    let courier_detail: String;
    if let Ok(s) = configured("steadfast").await {
        match steadfast_fraud(&s, &phone).await {
            Ok((delivered, cancelled, detail)) => {
                sources.push("steadfast".into());
                courier_detail = detail;
                let finished = delivered + cancelled;
                if finished > 0 {
                    let pct = delivered * 100 / finished;
                    if cancelled >= 3 && pct < 50 {
                        verdict = "High risk";
                        reasons.push(format!("Steadfast history is poor: {cancelled} of {finished} parcels cancelled/returned."));
                    } else if verdict == "Safe" && cancelled >= 2 && pct < 70 {
                        verdict = "Call first";
                        reasons.push("Steadfast history has several cancellations — confirm by phone.".into());
                    }
                }
            }
            Err(e) => {
                courier_detail = format!("Steadfast fraud check could not be completed: {e}");
            }
        }
    } else {
        courier_detail = "Courier fraud history not checked: Steadfast is not configured. Verdict uses this shop's history only.".into();
    }
    let finished = stats.delivered + stats.cancelled;
    let check = FraudCheck {
        id: id.clone(),
        phone,
        day,
        verdict: verdict.to_string(),
        reasons,
        own_total: stats.total_orders,
        own_delivered: stats.delivered,
        own_cancelled: stats.cancelled,
        success_pct: if finished > 0 { stats.delivered * 100 / finished } else { -1 },
        courier_detail,
        sources,
        checked_at: now_ms(),
    };
    col::<FraudCheck>(FRAUD_CHECKS)
        .replace_one(doc! { "_id": &id }, &check)
        .upsert(true)
        .await
        .map_err(|e| e.to_string())?;
    Ok(check)
}

pub async fn fraud_for_order(order_id: &str, refresh: bool) -> Result<FraudCheck, String> {
    let o = orders::find(order_id).await.ok_or("Order not found")?;
    fraud_for_phone(&o.phone_digits, refresh).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_masked_secret() {
        let mut stored = CourierSettings::new("pathao");
        stored.credentials.insert("client_secret".into(), "real-secret-1234".into());
        stored.last_test_result = "kept".into();
        let mut incoming = CourierSettings::new("pathao");
        incoming.enabled = true;
        incoming.is_default = true;
        incoming.credentials.insert("client_secret".into(), "••••1234".into());
        incoming.credentials.insert("client_id".into(), " 42 ".into());
        let merged = merge(&incoming, &stored).unwrap();
        assert_eq!(merged.credentials["client_secret"], "real-secret-1234");
        assert_eq!(merged.credentials["client_id"], "42");
        assert_eq!(merged.last_test_result, "kept");
        assert!(merged.enabled && merged.is_default);

        incoming.credentials.insert("bogus".into(), "x".into());
        assert!(merge(&incoming, &stored).is_err());
        let mut bad = CourierSettings::new("steadfast");
        bad.base_url = "ftp://example.com".into();
        assert!(merge(&bad, &CourierSettings::new("steadfast")).is_err());
    }

    #[test]
    fn cod_only_when_unpaid() {
        let mut o = Order { total: 1200, ..Default::default() };
        assert_eq!(cod_amount(&o), 1200);
        o.payment = Some(PaymentInfo { status: "unverified".into(), ..Default::default() });
        assert_eq!(cod_amount(&o), 1200);
        o.payment = Some(PaymentInfo { status: "verified".into(), ..Default::default() });
        assert_eq!(cod_amount(&o), 0);
        // Delivery-charge-only online payment: rest is collected on delivery.
        o.payment = Some(PaymentInfo { status: "verified".into(), state: "paid".into(), paid_amount: 70, ..Default::default() });
        assert_eq!(cod_amount(&o), 1130);
    }
}
