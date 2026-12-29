use crate::model::LandingPage;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingOrderInput {
    pub slug: String,
    pub product_id: String,
    pub variant_id: String,
    pub quantity: i64,
    pub name: String,
    pub phone: String,
    pub address: String,
    pub district: String,
    /// cash-on-delivery | bkash | nagad (manual) | online-<gateway>
    pub payment_method: String,
    pub transaction_id: String,
    pub sender_number: String,
    /// UTM capture: utm_campaign / utm_content.
    pub campaign: String,
    pub ad: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingOrderResult {
    pub order_id: String,
    pub total: i64,
}

// ---------- public ----------

/// One landing page for shoppers. Live pages are public; draft/archived pages
/// need the preview token AND a staff session. A real (non-preview) view bumps
/// the aggregated counter with its UTM campaign/ad.
#[server(input = Json)]
pub async fn landing_get(
    slug: String,
    preview: String,
    campaign: String,
    ad: String,
) -> Result<Option<LandingPage>, ServerFnError> {
    use crate::server::landing;
    let Some(page) = landing::find_by_slug(crate::rules::clean(&slug, 120).as_str()).await else {
        return Ok(None);
    };
    if page.is_live() && preview.is_empty() {
        landing::record_view(&page.id, &campaign, &ad).await;
        return Ok(Some(landing::public_page(&page).await));
    }
    // Preview path (also how staff check a live page without counting a view):
    // token must match and the caller must be staff.
    let staff = crate::server::auth::current_user().await.map(|u| u.is_staff()).unwrap_or(false);
    if staff && !preview.is_empty() && preview == page.preview_token {
        return Ok(Some(landing::public_page(&page).await));
    }
    if page.is_live() {
        landing::record_view(&page.id, &campaign, &ad).await;
        return Ok(Some(landing::public_page(&page).await));
    }
    Ok(None)
}

/// Order from a landing page: same order core as checkout (catalog prices,
/// atomic stock, bell), with the page's offer discount and UTM tags applied.
#[server(input = Json)]
pub async fn landing_order(input: LandingOrderInput) -> Result<LandingOrderResult, ServerFnError> {
    use crate::api::orders::{CartLine, OrderInput};
    use crate::model::Shipping;
    use crate::server::landing;
    use crate::server::orders::{create_order, CreateOpts};

    let page = landing::find_by_slug(crate::rules::clean(&input.slug, 120).as_str())
        .await
        .filter(|p| p.is_live())
        .ok_or_else(|| super::err("This offer page is not live"))?;
    let mut resolved = page.clone();
    landing::resolve_products(&mut resolved).await;
    let item = resolved
        .products
        .iter()
        .find(|p| p.product_id == input.product_id && p.variant_id == input.variant_id)
        .cloned()
        .ok_or_else(|| super::err("Choose a product from this page"))?;
    if !(1..=50).contains(&input.quantity) {
        return Err(super::err("Quantity must be between 1 and 50"));
    }
    // Payment rules come from the page, with shop numbers as fallback.
    let public = landing::public_page(&page).await;
    let method = input.payment_method.as_str();
    // Online needs the page flag AND a gateway shown on landing pages.
    let online_ok = public.payment.online_enabled
        && match method.strip_prefix("online-") {
            Some(gw) => crate::server::payments::public_shop()
                .await
                .map(|shop| shop.gateways_for("landing").iter().any(|g| g.gateway == gw))
                .unwrap_or(false),
            None => false,
        };
    match method {
        "cash-on-delivery" if public.payment.cod_enabled => {}
        "bkash" if !public.payment.bkash_number.trim().is_empty() => {}
        "nagad" if !public.payment.nagad_number.trim().is_empty() => {}
        m if m.starts_with("online-") && online_ok => {}
        _ => return Err(super::err("Choose a payment method available on this page")),
    }
    if matches!(method, "bkash" | "nagad") {
        if input.transaction_id.trim().is_empty() {
            return Err(super::err("Enter the Transaction ID after sending the money"));
        }
        if !crate::rules::valid_mobile(&input.sender_number) {
            return Err(super::err("Enter the number you sent the money from"));
        }
    }
    let campaign = crate::rules::clean(&input.campaign, 120);
    let ad = crate::rules::clean(&input.ad, 120);
    let order_input = OrderInput {
        items: vec![CartLine {
            product_id: item.product_id.clone(),
            variant_id: item.variant_id.clone(),
            combo_id: String::new(),
            quantity: input.quantity,
        }],
        shipping: Shipping {
            full_name: input.name.clone(),
            phone: input.phone.clone(),
            email: String::new(),
            address: input.address.clone(),
            district: input.district.clone(),
            thana: String::new(),
        },
        ..Default::default()
    };
    let opts = CreateOpts {
        delivery_fee: None,
        discount: Some(item.discount_per_unit() * input.quantity),
        payment_method: method.to_string(),
        transaction_id: input.transaction_id.clone(),
        sender_number: input.sender_number.clone(),
        status: String::new(),
        staff_note: format!(
            "Landing page: {} ({}){}{}",
            page.name,
            page.slug,
            if campaign.is_empty() { String::new() } else { format!(" · campaign: {campaign}") },
            if ad.is_empty() { String::new() } else { format!(" · ad: {ad}") }
        ),
        by: Default::default(),
        source: format!("landing:{}", page.slug),
        campaign,
        ad,
    };
    // by is empty, so create_order rings the admin bell like a storefront order.
    let order = create_order(&order_input, "", &opts).await.map_err(super::err)?;
    landing::capi_purchase(&page, &order).await;
    Ok(LandingOrderResult { order_id: order.order_id, total: order.total })
}

// ---------- admin ----------

/// Every page (CAPI token masked) with 30-day views/orders for the list.
#[server(input = Json)]
pub async fn landing_list() -> Result<Vec<LandingPage>, ServerFnError> {
    use crate::server::db::*;
    use crate::server::landing;
    crate::server::auth::require_staff().await?;
    let pages = find_vec(&col::<LandingPage>(LANDING_PAGES), bson::doc! {}, Some(bson::doc! { "updated_at": -1 }), None)
        .await
        .map_err(super::db_err)?;
    let mut out = Vec::with_capacity(pages.len());
    for page in pages {
        let stats = landing::stats_for(&page, 30).await;
        let mut masked = page.masked();
        masked.views_30d = stats.views;
        masked.orders_30d = stats.orders;
        out.push(masked);
    }
    Ok(out)
}

#[server(input = Json)]
pub async fn landing_get_admin(id: String) -> Result<LandingPage, ServerFnError> {
    use crate::server::landing;
    crate::server::auth::require_staff().await?;
    let mut page = landing::find_by_id(&id).await.ok_or_else(|| super::err("Landing page not found"))?;
    landing::resolve_products(&mut page).await;
    Ok(page.masked())
}

#[cfg(feature = "ssr")]
async fn unique_landing_slug(base: &str, except_id: &str) -> Result<String, ServerFnError> {
    use crate::server::db::*;
    let base = if base.is_empty() { "offer".to_string() } else { base.to_string() };
    for n in 0..1000 {
        let slug = if n == 0 { base.clone() } else { format!("{base}-{n}") };
        let taken = col::<LandingPage>(LANDING_PAGES)
            .find_one(bson::doc! { "slug": &slug, "_id": { "$ne": except_id } })
            .await
            .map_err(super::db_err)?;
        if taken.is_none() {
            return Ok(slug);
        }
    }
    Err(super::err("Could not find a free page address"))
}

/// Create or edit. The CAPI token round-trips masked: empty/masked keeps the
/// stored one. Going live is gated by the publish checklist.
#[server(input = Json)]
pub async fn landing_save(page: LandingPage) -> Result<LandingPage, ServerFnError> {
    use crate::server::db::*;
    use crate::server::landing;
    crate::server::auth::require_staff().await?;
    let mut p = page;
    let stored = if p.id.is_empty() {
        None
    } else {
        Some(landing::find_by_id(&p.id).await.ok_or_else(|| super::err("Landing page not found"))?)
    };
    landing::validate_and_clean(&mut p, stored.as_ref()).await.map_err(super::err)?;
    p.slug = unique_landing_slug(&p.slug, &p.id).await?;
    let now = now_ms();
    p.updated_at = now;
    let pages = col::<LandingPage>(LANDING_PAGES);
    if let Some(old) = stored {
        p.created_at = old.created_at;
        pages.replace_one(bson::doc! { "_id": &p.id }, &p).await.map_err(super::db_err)?;
    } else {
        p.id = new_id();
        p.created_at = now;
        pages.insert_one(&p).await.map_err(super::db_err)?;
    }
    Ok(p.masked())
}

#[server(input = Json)]
pub async fn landing_duplicate(id: String) -> Result<LandingPage, ServerFnError> {
    use crate::server::db::*;
    use crate::server::landing;
    crate::server::auth::require_staff().await?;
    let mut p = landing::find_by_id(&id).await.ok_or_else(|| super::err("Landing page not found"))?;
    p.id = new_id();
    p.name = format!("{} (copy)", p.name);
    p.status = "draft".into();
    p.slug = unique_landing_slug(&format!("{}-copy", p.slug), "").await?;
    p.preview_token = format!("{}{}", new_id(), new_id());
    p.last_capi_at = 0;
    p.last_capi_status.clear();
    p.views_30d = 0;
    p.orders_30d = 0;
    let now = now_ms();
    p.created_at = now;
    p.updated_at = now;
    col::<LandingPage>(LANDING_PAGES).insert_one(&p).await.map_err(super::db_err)?;
    Ok(p.masked())
}

#[server(input = Json)]
pub async fn landing_delete(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let r = col::<LandingPage>(LANDING_PAGES).delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    if r.deleted_count == 0 {
        return Err(super::err("Landing page not found"));
    }
    // Its view counters go too; orders keep their source tag for history.
    let _ = col::<crate::model::LandingView>(LANDING_VIEWS).delete_many(bson::doc! { "page_id": &id }).await;
    Ok(())
}

#[server(input = Json)]
pub async fn landing_set_status(id: String, status: String) -> Result<LandingPage, ServerFnError> {
    use crate::server::db::*;
    use crate::server::landing;
    crate::server::auth::require_staff().await?;
    if !crate::model::LANDING_STATUSES.contains(&status.as_str()) {
        return Err(super::err("Status must be draft, live or archived"));
    }
    let mut p = landing::find_by_id(&id).await.ok_or_else(|| super::err("Landing page not found"))?;
    landing::resolve_products(&mut p).await;
    if status == "live" {
        let missing: Vec<&str> = landing::publish_checklist(&p).into_iter().filter(|(_, ok)| !ok).map(|(l, _)| l).collect();
        if !missing.is_empty() {
            return Err(super::err(format!("Before going live: {}", missing.join("; "))));
        }
    }
    p.status = status;
    p.updated_at = now_ms();
    p.views_30d = 0;
    p.orders_30d = 0;
    col::<LandingPage>(LANDING_PAGES).replace_one(bson::doc! { "_id": &p.id }, &p).await.map_err(super::db_err)?;
    Ok(p.masked())
}

#[server(input = Json)]
pub async fn landing_stats(id: String, days: i64) -> Result<crate::model::LandingStats, ServerFnError> {
    use crate::server::landing;
    crate::server::auth::require_staff().await?;
    let page = landing::find_by_id(&id).await.ok_or_else(|| super::err("Landing page not found"))?;
    Ok(landing::stats_for(&page, days).await)
}
