//! CMS + homepage-sections storage: merged content with an in-process cache
//! (invalidated on every save/reset), first-load seeding of info pages and
//! homepage sections, and staff-input validation against the code schema.

use super::db::*;
use crate::content::*;
use crate::model::{HeroSlide, HomepageSection, Product, ResolvedSection, SiteContentDoc, SitePage};
use leptos::prelude::ServerFnError;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

static CACHE: OnceLock<Mutex<Option<SiteContent>>> = OnceLock::new();

fn cache() -> &'static Mutex<Option<SiteContent>> {
    CACHE.get_or_init(|| Mutex::new(None))
}

pub fn invalidate() {
    *cache().lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// Defaults merged with DB overrides. Cached in-process; saves invalidate.
pub async fn load_site_content() -> Result<SiteContent, ServerFnError> {
    // Scope the guard: a scrutinee temporary in `if let` would hold the
    // std Mutex for the whole statement, blocking other tokio workers.
    let cached = { cache().lock().unwrap_or_else(|p| p.into_inner()).clone() };
    if let Some(c) = cached {
        return Ok(c);
    }
    let docs = find_vec(&col::<SiteContentDoc>(SITE_CONTENT), bson::doc! {}, None, None).await.map_err(crate::api::db_err)?;
    let mut content = SiteContent::defaults();
    for doc in docs {
        let Some(section) = section_schema(&doc.page, &doc.section) else { continue };
        for field in section.fields {
            for suffix in ["_en", "_bn"] {
                if let Some(v) = doc.fields.get(&format!("{}{suffix}", field.key)) {
                    content.values.insert(format!("{}.{}.{}{suffix}", doc.page, doc.section, field.key), v.clone());
                }
            }
        }
        if section.hero && !doc.slides.is_empty() {
            content.slides = doc.slides;
        }
    }
    *cache().lock().unwrap_or_else(|p| p.into_inner()) = Some(content.clone());
    Ok(content)
}

/// Keep only schema fields, cap lengths, and check image/link values so a
/// section document can never carry markup or foreign image hosts.
pub fn clean_fields(page: &str, section: &str, fields: BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let schema = section_schema(page, section).ok_or("Unknown CMS section")?;
    let mut out = BTreeMap::new();
    for field in schema.fields {
        for suffix in ["_en", "_bn"] {
            let key = format!("{}{suffix}", field.key);
            let Some(v) = fields.get(&key) else { continue };
            let v = v.trim().to_string();
            if v.chars().count() > 4000 {
                return Err(format!("{} is too long", field.label_en));
            }
            match field.kind {
                "image" if !v.is_empty() && !super::cloudinary::is_allowed_image_url(&v) => {
                    return Err(format!("{} must be an uploaded image", field.label_en));
                }
                "link" if !v.is_empty() && !valid_link(&v) => {
                    return Err(format!("{} must start with / or https://", field.label_en));
                }
                _ => {}
            }
            out.insert(key, v);
        }
    }
    Ok(out)
}

pub fn valid_link(v: &str) -> bool {
    (v.starts_with('/') && !v.starts_with("//")) || v.starts_with("https://") || v.starts_with("http://")
}

pub fn clean_slides(slides: Vec<HeroSlide>) -> Result<Vec<HeroSlide>, String> {
    if slides.len() > 10 {
        return Err("At most 10 hero slides".into());
    }
    let mut out = vec![];
    for mut s in slides {
        s.title_en = s.title_en.trim().into();
        s.title_bn = s.title_bn.trim().into();
        s.subtitle_en = s.subtitle_en.trim().into();
        s.subtitle_bn = s.subtitle_bn.trim().into();
        s.link = s.link.trim().into();
        s.word = s.word.trim().into();
        s.image = s.image.trim().into();
        if s.title().is_empty() && s.image.is_empty() {
            continue; // blank editor rows are dropped, not saved
        }
        if !s.image.is_empty() && !super::cloudinary::is_allowed_image_url(&s.image) {
            return Err("Slide images must be uploads".into());
        }
        if s.link.is_empty() {
            s.link = "/category/all".into();
        }
        if !valid_link(&s.link) {
            return Err("Slide links must start with / or https://".into());
        }
        if !SLIDE_BGS.contains(&s.bg.as_str()) {
            s.bg = SLIDE_BGS[0].into();
        }
        out.push(s);
    }
    Ok(out)
}

/// Info pages exist from the first read: seed the defaults when the collection
/// is empty (after that, staff deletions stay deleted).
pub async fn ensure_site_pages() -> Result<(), ServerFnError> {
    let pages = col::<SitePage>(SITE_PAGES);
    if pages.count_documents(bson::doc! {}).await.map_err(crate::api::db_err)? == 0 {
        let now = now_ms();
        let docs: Vec<SitePage> = default_site_pages()
            .into_iter()
            .map(|mut p| {
                p.id = new_id();
                p.created_at = now;
                p.updated_at = now;
                p
            })
            .collect();
        pages.insert_many(docs).await.map_err(crate::api::db_err)?;
    }
    Ok(())
}

/// Homepage sections seed from the original home layout on first load.
pub async fn ensure_homepage_sections() -> Result<(), ServerFnError> {
    let sections = col::<HomepageSection>(HOMEPAGE_SECTIONS);
    if sections.count_documents(bson::doc! {}).await.map_err(crate::api::db_err)? == 0 {
        let now = now_ms();
        let docs: Vec<HomepageSection> = default_homepage_sections()
            .into_iter()
            .map(|mut s| {
                s.id = new_id();
                s.created_at = now;
                s.updated_at = now;
                s
            })
            .collect();
        sections.insert_many(docs).await.map_err(crate::api::db_err)?;
    }
    Ok(())
}

pub async fn all_sections() -> Result<Vec<HomepageSection>, ServerFnError> {
    ensure_homepage_sections().await?;
    find_vec(&col::<HomepageSection>(HOMEPAGE_SECTIONS), bson::doc! {}, Some(bson::doc! { "sort": 1, "created_at": 1 }), None)
        .await
        .map_err(crate::api::db_err)
}

/// Enabled sections in order with product ids resolved against the active
/// catalog (same order the storefront catalog loads: featured, then newest).
pub async fn public_sections() -> Result<Vec<ResolvedSection>, ServerFnError> {
    let sections = all_sections().await?;
    let products = find_vec(
        &col::<Product>(PRODUCTS),
        bson::doc! { "is_active": true },
        Some(bson::doc! { "featured": -1, "created_at": -1, "_id": -1 }),
        None,
    )
    .await
    .map_err(crate::api::db_err)?;
    Ok(sections
        .into_iter()
        .filter(|s| s.enabled)
        .map(|s| ResolvedSection {
            key: s.key.clone(),
            title: s.title().to_string(),
            kind: s.kind.clone(),
            layout: s.layout.clone(),
            href: s.href(),
            product_ids: resolve_section_ids(&s, &products),
            curated: !s.product_ids.is_empty(),
        })
        .collect())
}
