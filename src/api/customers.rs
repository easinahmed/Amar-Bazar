use crate::model::*;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

/// One row per account, plus one per guest phone number that never signed up.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomerRow {
    /// Account id, or "guest:<phone>".
    pub id: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role: String,
    pub is_active: bool,
    pub guest: bool,
    pub joined_at: i64,
    pub stats: CustomerStats,
    /// Cancelled share of finished orders, percent; -1 when nothing has finished.
    pub risk_pct: i64,
    /// Phone is in sms_opt_outs: no SMS campaigns to this customer.
    pub sms_opt_out: bool,
}

/// Segment tile counts over every customer (before search/segment filtering).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SegmentCounts {
    pub all: i64,
    pub guests: i64,
    pub new_this_month: i64,
    pub returning: i64,
    pub risky: i64,
    pub blocked: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomerList {
    pub rows: Vec<CustomerRow>,
    pub counts: SegmentCounts,
}

pub const SEGMENTS: [&str; 6] = ["all", "guests", "new", "returning", "risky", "blocked"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomerDetail {
    pub customer: CustomerRow,
    pub address: String,
    pub orders: Vec<Order>,
}

pub const ROLES: [&str; 3] = ["customer", "moderator", "admin"];

#[cfg(feature = "ssr")]
fn row(u: &crate::server::auth::UserDoc, stats: CustomerStats) -> CustomerRow {
    let risk_pct = crate::rules::risk_pct(stats.delivered, stats.cancelled);
    CustomerRow {
        id: u.id.clone(),
        name: u.full_name.clone(),
        email: u.email.clone(),
        phone: u.phone.clone(),
        role: u.role.clone(),
        is_active: u.is_active,
        guest: false,
        joined_at: u.created_at,
        stats,
        risk_pct,
        sms_opt_out: false,
    }
}

/// Which segment tile a row belongs to. Returning = ordered more than once;
/// risky = a cancellation and at least half of finished orders cancelled.
#[cfg(feature = "ssr")]
fn in_segment(r: &CustomerRow, segment: &str, month_start: i64) -> bool {
    match segment {
        "guests" => r.guest,
        "new" => r.joined_at >= month_start,
        "returning" => r.stats.total_orders >= 2,
        "risky" => crate::rules::is_risky(r.stats.delivered, r.stats.cancelled),
        "blocked" => !r.guest && !r.is_active,
        _ => true,
    }
}

/// Accounts and guests, newest activity first. `q` matches name, email or phone;
/// `segment` is one of SEGMENTS. Tile counts cover everyone, unfiltered.
/// shortcut: loads all users and orders into memory; paginate in Mongo past ~50k orders.
#[server(input = Json)]
pub async fn admin_customers(q: String, segment: String) -> Result<CustomerList, ServerFnError> {
    use crate::rules::phone_key;
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    use crate::server::orders::stats_of;
    use std::collections::HashMap;
    crate::server::auth::require_staff().await?;
    let users = find_vec(&col::<UserDoc>(USERS), bson::doc! {}, None, None).await.map_err(super::db_err)?;
    let orders = find_vec(&col::<Order>(ORDERS), bson::doc! {}, None, None).await.map_err(super::db_err)?;
    let mut by_user: HashMap<&str, Vec<&Order>> = HashMap::new();
    let mut by_phone: HashMap<&str, Vec<&Order>> = HashMap::new();
    for o in &orders {
        if !o.customer_id.is_empty() {
            by_user.entry(o.customer_id.as_str()).or_default().push(o);
        } else if !o.phone_digits.is_empty() {
            by_phone.entry(o.phone_digits.as_str()).or_default().push(o);
        }
    }
    let account_phones: std::collections::HashSet<String> = users.iter().map(|u| phone_key(&u.phone)).filter(|p| !p.is_empty()).collect();
    let mut rows: Vec<CustomerRow> = users
        .iter()
        .map(|u| row(u, stats_of(by_user.get(u.id.as_str()).map(|v| v.iter().copied()).into_iter().flatten())))
        .collect();
    for (phone, list) in by_phone {
        if account_phones.contains(phone) {
            continue;
        }
        let latest = list.iter().max_by_key(|o| o.created_at).unwrap();
        let stats = stats_of(list.iter().copied());
        let risk_pct = crate::rules::risk_pct(stats.delivered, stats.cancelled);
        rows.push(CustomerRow {
            id: format!("guest:{phone}"),
            name: latest.customer_name.clone(),
            email: latest.email.clone(),
            phone: phone.to_string(),
            role: "customer".into(),
            is_active: true,
            guest: true,
            joined_at: list.iter().map(|o| o.created_at).min().unwrap_or(0),
            stats,
            risk_pct,
            sms_opt_out: false,
        });
    }
    let opt_outs: std::collections::HashSet<String> = find_vec(&col::<SmsOptOut>(SMS_OPT_OUTS), bson::doc! {}, None, None)
        .await
        .map_err(super::db_err)?
        .into_iter()
        .map(|o| o.phone)
        .collect();
    for r in &mut rows {
        r.sms_opt_out = opt_outs.contains(&phone_key(&r.phone));
    }
    let month_start = crate::rules::dhaka_month_floor(now_ms());
    let mut counts = SegmentCounts { all: rows.len() as i64, ..Default::default() };
    for r in &rows {
        counts.guests += i64::from(in_segment(r, "guests", month_start));
        counts.new_this_month += i64::from(in_segment(r, "new", month_start));
        counts.returning += i64::from(in_segment(r, "returning", month_start));
        counts.risky += i64::from(in_segment(r, "risky", month_start));
        counts.blocked += i64::from(in_segment(r, "blocked", month_start));
    }
    let q = q.trim().to_lowercase();
    let qd = crate::server::orders::phone_digits_query(&q);
    rows.retain(|r| {
        in_segment(r, &segment, month_start)
            && (q.is_empty() || r.name.to_lowercase().contains(&q) || r.email.to_lowercase().contains(&q) || (!qd.is_empty() && phone_key(&r.phone).contains(&qd)))
    });
    rows.sort_by(|a, b| b.stats.last_order_at.max(b.joined_at).cmp(&a.stats.last_order_at.max(a.joined_at)));
    Ok(CustomerList { rows, counts })
}

#[server(input = Json)]
pub async fn admin_customer(id: String) -> Result<CustomerDetail, ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    use crate::server::orders::stats_of;
    crate::server::auth::require_staff().await?;
    let orders_col = col::<Order>(ORDERS);
    let newest = Some(bson::doc! { "created_at": -1 });
    if let Some(phone) = id.strip_prefix("guest:") {
        let orders = find_vec(&orders_col, bson::doc! { "phone_digits": phone, "customer_id": "" }, newest, None).await.map_err(super::db_err)?;
        let Some(latest) = orders.first() else { return Err(super::err("Customer not found")) };
        let stats = stats_of(orders.iter());
        let mut customer = CustomerRow {
            id: id.clone(),
            name: latest.customer_name.clone(),
            email: latest.email.clone(),
            phone: phone.to_string(),
            role: "customer".into(),
            is_active: true,
            guest: true,
            joined_at: orders.last().map(|o| o.created_at).unwrap_or(0),
            risk_pct: crate::rules::risk_pct(stats.delivered, stats.cancelled),
            stats,
            sms_opt_out: false,
        };
        customer.sms_opt_out = sms_opted_out(&customer.phone).await;
        return Ok(CustomerDetail { customer, address: latest.shipping.address.clone(), orders });
    }
    let u = col::<UserDoc>(USERS).find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Customer not found"))?;
    let orders = find_vec(&orders_col, bson::doc! { "customer_id": &u.id }, newest, None).await.map_err(super::db_err)?;
    let mut customer = row(&u, stats_of(orders.iter()));
    customer.sms_opt_out = sms_opted_out(&customer.phone).await;
    Ok(CustomerDetail { customer, address: u.address.clone(), orders })
}

/// Block / unblock an account. Blocking signs it out everywhere. Nobody blocks themselves.
#[server(input = Json)]
pub async fn set_customer_active(id: String, active: bool) -> Result<(), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    if me.id == id {
        return Err(super::err("You cannot block your own account"));
    }
    let users = col::<UserDoc>(USERS);
    let target = users.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Customer not found"))?;
    if target.is_staff() && me.role != "admin" {
        return Err(super::err("Only an admin can block staff"));
    }
    let mut set = bson::doc! { "$set": { "is_active": active } };
    if !active {
        set.insert("$inc", bson::doc! { "token_version": 1 });
    }
    users.update_one(bson::doc! { "_id": &id }, set).await.map_err(super::db_err)?;
    Ok(())
}

/// Admin only. Changing a role signs that account out everywhere.
#[server(input = Json)]
pub async fn set_customer_role(id: String, role: String) -> Result<(), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    let me = crate::server::auth::require_admin().await?;
    if !ROLES.contains(&role.as_str()) {
        return Err(super::err("Unknown role"));
    }
    if me.id == id {
        return Err(super::err("You cannot change your own role"));
    }
    let r = col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &id }, bson::doc! { "$set": { "role": &role }, "$inc": { "token_version": 1 } })
        .await
        .map_err(super::db_err)?;
    if r.matched_count == 0 {
        return Err(super::err("Customer not found"));
    }
    Ok(())
}

/// Staff edit of an account's contact details.
#[server(input = Json)]
pub async fn update_customer(id: String, full_name: String, phone: String, address: String) -> Result<(), ServerFnError> {
    use crate::rules::clean;
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    if full_name.trim().is_empty() {
        return Err(super::err("Name is required"));
    }
    let r = col::<UserDoc>(USERS)
        .update_one(
            bson::doc! { "_id": &id },
            bson::doc! { "$set": { "full_name": clean(&full_name, 100), "phone": clean(&phone, 20), "address": clean(&address, 300) } },
        )
        .await
        .map_err(super::db_err)?;
    if r.matched_count == 0 {
        return Err(super::err("Customer not found"));
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn sms_opted_out(phone: &str) -> bool {
    use crate::server::db::*;
    let key = crate::rules::phone_key(phone);
    !key.is_empty()
        && col::<SmsOptOut>(SMS_OPT_OUTS).find_one(bson::doc! { "_id": &key }).await.ok().flatten().is_some()
}

/// Staff add a customer account (phone orders, walk-ins). Same rules as self-register.
#[server(input = Json)]
pub async fn admin_create_customer(
    full_name: String,
    email: String,
    password: String,
    phone: String,
    address: String,
) -> Result<CustomerRow, ServerFnError> {
    use crate::rules::*;
    use crate::server::auth::*;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let email = email.trim().to_lowercase();
    if full_name.trim().is_empty() || !is_email(&email) {
        return Err(super::err("Enter a name and a valid email address"));
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(super::err(format!("Password must be at least {MIN_PASSWORD} characters")));
    }
    if !phone.trim().is_empty() && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX)"));
    }
    let users = col::<UserDoc>(USERS);
    if users.find_one(bson::doc! { "email": &email }).await.map_err(super::db_err)?.is_some() {
        return Err(super::err("An account with this email already exists"));
    }
    let user = UserDoc {
        id: new_id(),
        full_name: clean(&full_name, 100),
        email,
        password_hash: hash_password(&password),
        phone: clean(&phone, 20),
        address: clean(&address, 300),
        role: "customer".into(),
        is_active: true,
        created_at: now_ms(),
        ..Default::default()
    };
    users.insert_one(&user).await.map_err(super::db_err)?;
    Ok(row(&user, CustomerStats::default()))
}

/// Opt a phone out of SMS (or back in). Stored by normalised number, so guests count too.
#[server(input = Json)]
pub async fn set_sms_opt_out(phone: String, opt_out: bool) -> Result<bool, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let key = crate::rules::phone_key(&phone);
    if !crate::rules::valid_mobile(&key) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX)"));
    }
    let opt_outs = col::<SmsOptOut>(SMS_OPT_OUTS);
    if opt_out {
        let doc = SmsOptOut { id: key.clone(), phone: key, created_at: now_ms() };
        opt_outs
            .update_one(bson::doc! { "_id": &doc.id }, bson::doc! { "$setOnInsert": to_doc(&doc) })
            .upsert(true)
            .await
            .map_err(super::db_err)?;
    } else {
        opt_outs.delete_one(bson::doc! { "_id": &key }).await.map_err(super::db_err)?;
    }
    Ok(opt_out)
}
