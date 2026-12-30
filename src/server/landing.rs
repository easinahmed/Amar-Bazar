//! Landing pages server logic: validation/cleaning, catalog price snapshots,
//! view counters, stats aggregation and the Meta Conversions API Purchase event.
//! The CAPI token lives only here and in Mongo; clients see it masked or not at all.

use super::db::{col, find_vec, new_id, now_ms, LANDING_PAGES, LANDING_VIEWS, ORDERS, PRODUCTS};
use crate::landing::{is_section_kind, template_sections, valid_hex};
use crate::model::*;
use crate::rules::{clean, dhaka_date, dhaka_day_floor, phone_key, slugify, DAY_MS};
use bson::doc;
use std::collections::HashMap;

pub const MAX_LANDING_PRODUCTS: usize = 4;
pub const MAX_LANDING_PHOTOS: usize = 8;
pub const MAX_LANDING_SECTIONS: usize = 60;

pub async fn find_by_id(id: &str) -> Option<LandingPage> {
    col::<LandingPage>(LANDING_PAGES).find_one(doc! { "_id": id }).await.ok().flatten()
}

pub async fn find_by_slug(slug: &str) -> Option<LandingPage> {
    col::<LandingPage>(LANDING_PAGES).find_one(doc! { "slug": slug }).await.ok().flatten()
}

/// Refresh product snapshots (name/image/live price/stock) from the catalog.
/// A product that vanished or was hidden keeps its snapshot with stock 0, so
/// the page degrades to "out of stock" instead of breaking.
pub async fn resolve_products(page: &mut LandingPage) {
    if page.products.is_empty() {
        return;
    }
    let ids: Vec<String> = page.products.iter().map(|p| p.product_id.clone()).collect();
    let products = find_vec(&col::<Product>(PRODUCTS), doc! { "_id": { "$in": &ids } }, None, None)
        .await
        .unwrap_or_default();
    let by_id: HashMap<&str, &Product> = products.iter().map(|p| (p.id.as_str(), p)).collect();
    for item in &mut page.products {
        match by_id.get(item.product_id.as_str()) {
            Some(p) if p.is_active => {
                item.name = p.name.clone();
                if item.variant_id.is_empty() {
                    item.variant_label.clear();
                    item.price = p.price;
                    item.original_price = p.original_price;
                    item.stock = p.stock;
                    item.image = p.images.first().cloned().unwrap_or_default();
                } else if let Some(v) = p.variants.iter().find(|v| v.id == item.variant_id && v.is_active) {
                    item.variant_label = v.label.clone();
                    item.price = v.price;
                    item.original_price = v.original_price;
                    item.stock = v.stock;
                    item.image = v.images.first().cloned().or_else(|| p.images.first().cloned()).unwrap_or_default();
                } else {
                    item.stock = 0;
                }
            }
            _ => item.stock = 0,
        }
    }
}

/// What a shopper may see: prices resolved, secrets gone, and manual payment
/// numbers falling back to the shop settings when the page leaves them empty.
pub async fn public_page(page: &LandingPage) -> LandingPage {
    let mut out = page.public();
    resolve_products(&mut out).await;
    if out.payment.bkash_number.trim().is_empty() || out.payment.nagad_number.trim().is_empty() {
        if let Ok(shop) = super::settings::load_shop().await {
            if out.payment.bkash_number.trim().is_empty() {
                out.payment.bkash_number = shop.manual_bkash_number;
            }
            if out.payment.nagad_number.trim().is_empty() {
                out.payment.nagad_number = shop.manual_nagad_number;
            }
        }
    }
    out
}

/// Publish checklist shared by the editor UI and the server gate for going live:
/// (label, ok) rows. Going live requires every row.
pub fn publish_checklist(page: &LandingPage) -> Vec<(&'static str, bool)> {
    vec![
        ("Page address (slug) is set", !page.slug.trim().is_empty()),
        ("Headline is written", !page.headline().trim().is_empty()),
        ("At least one product is added", !page.products.is_empty()),
        (
            "A photo or video is added",
            !page.photos.is_empty()
                || !page.video_url.trim().is_empty()
                || page.products.iter().any(|p| !p.image.is_empty()),
        ),
        (
            "A phone / WhatsApp number is set",
            !page.contact.call.trim().is_empty() || !page.contact.whatsapp.trim().is_empty(),
        ),
    ]
}

fn clean_number(s: &str) -> String {
    clean(s, 20).chars().filter(|c| c.is_ascii_digit() || *c == '+').collect()
}

/// Validate + clean a page coming from the editor. `stored` is the existing
/// document (for the CAPI token merge and server-owned fields). The slug is
/// slugified here; uniqueness is the caller's job.
pub async fn validate_and_clean(page: &mut LandingPage, stored: Option<&LandingPage>) -> Result<(), String> {
    page.name = clean(&page.name, 120);
    if page.name.is_empty() {
        return Err("Page name is required".into());
    }
    if !LANDING_TEMPLATES.contains(&page.template.as_str()) {
        return Err("Choose one of the landing templates".into());
    }
    if !LANDING_STATUSES.contains(&page.status.as_str()) {
        return Err("Status must be draft, live or archived".into());
    }
    page.slug = slugify(&page.slug);
    if page.slug.is_empty() {
        page.slug = slugify(&page.name);
    }
    if page.slug.is_empty() {
        page.slug = "offer".into();
    }
    for (v, max) in [
        (&mut page.headline_en, 200),
        (&mut page.headline_bn, 200),
        (&mut page.subheadline_en, 300),
        (&mut page.subheadline_bn, 300),
        (&mut page.badge_en, 60),
        (&mut page.badge_bn, 60),
        (&mut page.button_text_en, 60),
        (&mut page.button_text_bn, 60),
    ] {
        *v = clean(v, max);
    }
    page.accent_colour = clean(&page.accent_colour, 7).to_lowercase();
    if !page.accent_colour.is_empty() && !valid_hex(&page.accent_colour) {
        return Err("Accent colour must be a hex colour like #e63946".into());
    }
    page.photos.retain(|u| !u.trim().is_empty());
    if page.photos.len() > MAX_LANDING_PHOTOS {
        return Err(format!("A landing page can hold at most {MAX_LANDING_PHOTOS} photos"));
    }
    if !page.photos.iter().all(|u| super::cloudinary::is_allowed_image_url(u)) {
        return Err("Landing photos must be uploaded images".into());
    }
    page.video_url = clean(&page.video_url, 500);
    if !page.video_url.is_empty() && !page.video_url.starts_with("https://") && !page.video_url.starts_with("http://") {
        return Err("Video link must start with https://".into());
    }
    if page.countdown_ends_at < 0 {
        page.countdown_ends_at = 0;
    }

    // Products: at most 4, no duplicates, discount sane, must exist.
    page.products.retain(|p| !p.product_id.trim().is_empty());
    if page.products.len() > MAX_LANDING_PRODUCTS {
        return Err(format!("A landing page can offer at most {MAX_LANDING_PRODUCTS} products"));
    }
    let mut seen = std::collections::HashSet::new();
    page.products.retain(|p| seen.insert((p.product_id.clone(), p.variant_id.clone())));
    for p in &mut page.products {
        if !matches!(p.discount_type.as_str(), "percent" | "amount" | "none") {
            return Err("Discount type must be percent, amount or none".into());
        }
        match p.discount_type.as_str() {
            "percent" if !(0..=90).contains(&p.discount_value) => {
                return Err("Percent discount must be between 0 and 90".into())
            }
            "amount" if p.discount_value < 0 => return Err("Amount discount cannot be negative".into()),
            "none" => p.discount_value = 0,
            _ => {}
        }
    }
    if !page.products.is_empty() {
        let ids: Vec<String> = page.products.iter().map(|p| p.product_id.clone()).collect();
        let found = find_vec(&col::<Product>(PRODUCTS), doc! { "_id": { "$in": &ids } }, None, None)
            .await
            .map_err(|e| e.to_string())?;
        for item in &page.products {
            let Some(p) = found.iter().find(|p| p.id == item.product_id) else {
                return Err("One of the landing products no longer exists".into());
            };
            if !p.variants.is_empty() && item.variant_id.is_empty() {
                return Err(format!("Choose the options for {}", p.name));
            }
            if !item.variant_id.is_empty() && !p.variants.iter().any(|v| v.id == item.variant_id && v.is_active) {
                return Err(format!("Choose a live combination for {}", p.name));
            }
        }
    }
    resolve_products(page).await;

    // Sections: known kinds only, field values length-capped.
    if page.sections.len() > MAX_LANDING_SECTIONS {
        return Err(format!("A landing page can hold at most {MAX_LANDING_SECTIONS} sections"));
    }
    for s in &mut page.sections {
        if !is_section_kind(&s.kind) {
            return Err(format!("Unknown section type: {}", s.kind));
        }
        s.data.retain(|k, v| {
            let keep = !v.trim().is_empty() && k.len() <= 40;
            if keep {
                *v = clean(v, 4000);
            }
            keep
        });
        if let Some(img) = s.data.get("image") {
            if !super::cloudinary::is_allowed_image_url(img) {
                return Err("Section images must be uploaded images".into());
            }
        }
    }
    if page.sections.is_empty() {
        page.sections = template_sections(&page.template);
    }

    page.contact.whatsapp = clean_number(&page.contact.whatsapp);
    page.contact.call = clean_number(&page.contact.call);
    page.contact.messenger = clean(&page.contact.messenger, 200);
    page.payment.bkash_number = clean_number(&page.payment.bkash_number);
    page.payment.nagad_number = clean_number(&page.payment.nagad_number);

    page.meta_pixel_id = clean(&page.meta_pixel_id, 32);
    if !page.meta_pixel_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Meta Pixel ID is numbers only".into());
    }
    // Empty or still-masked token means "keep the stored one".
    let token = page.capi_token.trim();
    page.capi_token = if token.is_empty() || token.starts_with("••••") {
        stored.map(|s| s.capi_token.clone()).unwrap_or_default()
    } else {
        clean(token, 1000)
    };
    page.capi_test_code = clean(&page.capi_test_code, 60);

    // Server-owned fields never come from the client.
    page.preview_token = match stored {
        Some(s) if !s.preview_token.is_empty() => s.preview_token.clone(),
        _ => format!("{}{}", new_id(), new_id()),
    };
    page.last_capi_at = stored.map(|s| s.last_capi_at).unwrap_or(0);
    page.last_capi_status = stored.map(|s| s.last_capi_status.clone()).unwrap_or_default();
    page.views_30d = 0;
    page.orders_30d = 0;

    if page.status == "live" {
        let missing: Vec<&str> = publish_checklist(page).into_iter().filter(|(_, ok)| !ok).map(|(l, _)| l).collect();
        if !missing.is_empty() {
            return Err(format!("Before going live: {}", missing.join("; ")));
        }
    }
    Ok(())
}

/// Bump today's aggregated counter for this page/campaign/ad. Best-effort:
/// a failed count never blocks the shopper.
pub async fn record_view(page_id: &str, campaign: &str, ad: &str) {
    let day = dhaka_date(now_ms());
    let campaign = clean(&campaign.replace(':', "-"), 120);
    let ad = clean(&ad.replace(':', "-"), 120);
    let id = format!("{page_id}:{day}:{campaign}:{ad}");
    let res = col::<LandingView>(LANDING_VIEWS)
        .update_one(
            doc! { "_id": &id },
            doc! {
                "$inc": { "count": 1i64 },
                "$setOnInsert": { "page_id": page_id, "day": &day, "campaign": &campaign, "ad": &ad },
            },
        )
        .upsert(true)
        .await;
    if let Err(e) = res {
        eprintln!("landing view count failed ({page_id}): {e}");
    }
}

/// Merge view rows + orders into totals and campaign/ad breakdowns. Pure, so
/// the stats math is unit-tested without a database.
pub fn aggregate(days: i64, views: &[LandingView], orders: &[Order]) -> LandingStats {
    let mut stats = LandingStats { days, ..Default::default() };
    let mut by_campaign: HashMap<String, LandingBreakdown> = HashMap::new();
    let mut by_ad: HashMap<String, LandingBreakdown> = HashMap::new();
    for v in views {
        stats.views += v.count;
        by_campaign.entry(v.campaign.clone()).or_insert_with(|| LandingBreakdown { key: v.campaign.clone(), ..Default::default() }).views += v.count;
        by_ad.entry(v.ad.clone()).or_insert_with(|| LandingBreakdown { key: v.ad.clone(), ..Default::default() }).views += v.count;
    }
    for o in orders {
        stats.orders += 1;
        let revenue = if o.status == "Cancelled" { 0 } else { o.total };
        stats.revenue += revenue;
        let c = by_campaign.entry(o.campaign.clone()).or_insert_with(|| LandingBreakdown { key: o.campaign.clone(), ..Default::default() });
        c.orders += 1;
        c.revenue += revenue;
        let a = by_ad.entry(o.ad.clone()).or_insert_with(|| LandingBreakdown { key: o.ad.clone(), ..Default::default() });
        a.orders += 1;
        a.revenue += revenue;
    }
    let sorted = |m: HashMap<String, LandingBreakdown>| {
        let mut v: Vec<LandingBreakdown> = m.into_values().collect();
        v.sort_by(|a, b| b.views.cmp(&a.views).then(b.orders.cmp(&a.orders)).then(a.key.cmp(&b.key)));
        v
    };
    stats.by_campaign = sorted(by_campaign);
    stats.by_ad = sorted(by_ad);
    stats
}

/// Views/orders/revenue for one page over the last `days` Dhaka days (today included).
pub async fn stats_for(page: &LandingPage, days: i64) -> LandingStats {
    let days = days.clamp(1, 90);
    let from_day = dhaka_date(now_ms() - (days - 1) * DAY_MS);
    let from_ms = dhaka_day_floor(now_ms()) - (days - 1) * DAY_MS;
    let views = find_vec(
        &col::<LandingView>(LANDING_VIEWS),
        doc! { "page_id": &page.id, "day": { "$gte": &from_day } },
        None,
        None,
    )
    .await
    .unwrap_or_default();
    let orders = find_vec(
        &col::<Order>(ORDERS),
        doc! { "source": format!("landing:{}", page.slug), "created_at": { "$gte": from_ms } },
        None,
        None,
    )
    .await
    .unwrap_or_default();
    aggregate(days, &views, &orders)
}

/// SHA-256 hex of the phone in Meta's format (country code, digits only).
pub fn hashed_phone(phone: &str) -> String {
    use sha2::{Digest, Sha256};
    let key = phone_key(phone);
    let intl = if key.len() == 11 { format!("88{key}") } else { phone.chars().filter(char::is_ascii_digit).collect() };
    hex::encode(Sha256::digest(intl.as_bytes()))
}

/// Server-side Purchase event to Meta's Conversions API. Best-effort with a
/// short timeout; the outcome is recorded on the page for the Facebook tab.
/// The access token travels in the JSON body, never in a URL that could be logged.
pub async fn capi_purchase(page: &LandingPage, order: &Order) {
    if page.meta_pixel_id.trim().is_empty() || page.capi_token.trim().is_empty() {
        return;
    }
    let site = std::env::var("SITE_URL").unwrap_or_default();
    let source_url = if site.is_empty() {
        format!("/lp/{}", page.slug)
    } else {
        format!("{}/lp/{}", site.trim_end_matches('/'), page.slug)
    };
    let mut body = serde_json::json!({
        "access_token": page.capi_token,
        "data": [{
            "event_name": "Purchase",
            "event_time": now_ms() / 1000,
            "event_id": order.order_id,
            "action_source": "website",
            "event_source_url": source_url,
            "user_data": { "ph": [hashed_phone(&order.phone)] },
            "custom_data": {
                "currency": "BDT",
                "value": order.total,
                "content_type": "product",
                "content_ids": order.items.iter().map(|i| i.product_id.clone()).collect::<Vec<_>>(),
                "order_id": order.order_id,
            },
        }],
    });
    if !page.capi_test_code.trim().is_empty() {
        body["test_event_code"] = serde_json::Value::String(page.capi_test_code.trim().to_string());
    }
    let client = match reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).build() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("capi client failed: {e}");
            return;
        }
    };
    let url = format!("https://graph.facebook.com/v21.0/{}/events", page.meta_pixel_id.trim());
    let status = match client.post(&url).json(&body).send().await {
        Ok(res) => {
            let code = res.status();
            if code.is_success() {
                format!("Purchase {} sent (HTTP {})", order.order_id, code.as_u16())
            } else {
                let text = res.text().await.unwrap_or_default();
                format!("Purchase {} failed (HTTP {}): {}", order.order_id, code.as_u16(), clean(&text, 200))
            }
        }
        Err(e) => format!("Purchase {} failed: {}", order.order_id, clean(&e.to_string(), 200)),
    };
    eprintln!("landing capi: {status}");
    let _ = col::<LandingPage>(LANDING_PAGES)
        .update_one(
            doc! { "_id": &page.id },
            doc! { "$set": { "last_capi_at": now_ms(), "last_capi_status": &status } },
        )
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checklist_gates_live_pages() {
        let mut p = LandingPage::default();
        assert!(publish_checklist(&p).iter().any(|(_, ok)| !ok));
        p.slug = "offer".into();
        p.headline_bn = "অফার".into();
        p.products.push(LandingProduct { product_id: "x".into(), image: "/a.jpg".into(), ..Default::default() });
        p.contact.call = "01712345678".into();
        assert!(publish_checklist(&p).iter().all(|(_, ok)| *ok));
    }

    #[test]
    fn aggregate_merges_views_and_orders() {
        let views = vec![
            LandingView { page_id: "p".into(), day: "2026-12-29".into(), campaign: "eid".into(), ad: "video1".into(), count: 100, ..Default::default() },
            LandingView { page_id: "p".into(), day: "2026-12-29".into(), campaign: "".into(), ad: "".into(), count: 50, ..Default::default() },
        ];
        let orders = vec![
            Order { total: 1000, status: "Processing".into(), campaign: "eid".into(), ad: "video1".into(), ..Default::default() },
            Order { total: 500, status: "Cancelled".into(), campaign: "eid".into(), ad: "video1".into(), ..Default::default() },
            Order { total: 700, status: "Delivered".into(), ..Default::default() },
        ];
        let s = aggregate(30, &views, &orders);
        assert_eq!((s.views, s.orders, s.revenue), (150, 3, 1700));
        assert_eq!(s.conversion_pct(), 2.0);
        let eid = s.by_campaign.iter().find(|b| b.key == "eid").unwrap();
        assert_eq!((eid.views, eid.orders, eid.revenue), (100, 2, 1000));
        assert_eq!(s.by_ad.len(), 2);
    }

    #[test]
    fn phone_hash_is_meta_format() {
        // sha256("8801712345678"), computed independently.
        use sha2::{Digest, Sha256};
        let expected = hex::encode(Sha256::digest(b"8801712345678"));
        assert_eq!(hashed_phone("01712-345678"), expected);
        assert_eq!(hashed_phone("+8801712345678"), expected);
        assert_eq!(hashed_phone("01712345678").len(), 64);
    }
}
