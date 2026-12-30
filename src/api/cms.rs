//! CMS + homepage-sections API. Public reads serve merged defaults + overrides;
//! every write is staff-only and validated against the schema in `crate::content`.

use crate::content::{CmsPageInfo, SectionContent, SiteContent};
use crate::model::{HeroSlide, HomepageSection, ResolvedSection, SitePage};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use std::collections::BTreeMap;

// ---------- storefront ----------

/// All storefront strings + hero slides, defaults merged with staff overrides.
#[server(input = Json)]
pub async fn get_site_content() -> Result<SiteContent, ServerFnError> {
    crate::server::cms::load_site_content().await
}

/// One published info page by slug (about, faq, privacy, ...).
#[server(input = Json)]
pub async fn get_site_page(slug: String) -> Result<Option<SitePage>, ServerFnError> {
    use crate::server::db::*;
    crate::server::cms::ensure_site_pages().await?;
    col::<SitePage>(SITE_PAGES)
        .find_one(bson::doc! { "slug": &slug, "published": true })
        .await
        .map_err(super::db_err)
}

/// All published info pages (loaded once in App context; creating a Resource
/// per page component loops SSR under Transition).
#[server(input = Json)]
pub async fn list_site_pages() -> Result<Vec<SitePage>, ServerFnError> {
    use crate::server::db::*;
    crate::server::cms::ensure_site_pages().await?;
    find_vec(&col::<SitePage>(SITE_PAGES), bson::doc! { "published": true }, None, None)
        .await
        .map_err(super::db_err)
}

/// Enabled homepage sections in order, products resolved to ids.
#[server(input = Json)]
pub async fn homepage_sections() -> Result<Vec<ResolvedSection>, ServerFnError> {
    crate::server::cms::public_sections().await
}

// ---------- admin: CMS sections ----------

/// Schema pages with section counts and which sections staff have customized.
#[server(input = Json)]
pub async fn cms_list() -> Result<Vec<CmsPageInfo>, ServerFnError> {
    use crate::content::PAGES;
    use crate::model::SiteContentDoc;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let docs = find_vec(&col::<SiteContentDoc>(SITE_CONTENT), bson::doc! {}, None, None).await.map_err(super::db_err)?;
    Ok(PAGES
        .iter()
        .map(|page| {
            let sections: Vec<crate::content::CmsSectionInfo> = page
                .sections
                .iter()
                .map(|section| {
                    let doc = docs.iter().find(|d| d.page == page.key && d.section == section.key);
                    crate::content::CmsSectionInfo {
                        key: section.key.into(),
                        title_en: section.title_en.into(),
                        title_bn: section.title_bn.into(),
                        customized: doc.is_some(),
                        updated_by: doc.map(|d| d.updated_by.clone()).unwrap_or_default(),
                        updated_at: doc.map(|d| d.updated_at).unwrap_or(0),
                    }
                })
                .collect();
            CmsPageInfo {
                key: page.key.into(),
                title_en: page.title_en.into(),
                title_bn: page.title_bn.into(),
                section_count: sections.len() as i64,
                customized_count: sections.iter().filter(|s| s.customized).count() as i64,
                sections,
            }
        })
        .collect())
}

/// One section merged with defaults, as the editor loads it.
#[server(input = Json)]
pub async fn cms_get_section(page: String, section: String) -> Result<SectionContent, ServerFnError> {
    use crate::content::{default_slides, section_schema};
    use crate::model::SiteContentDoc;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let schema = section_schema(&page, &section).ok_or_else(|| super::err("Unknown CMS section"))?;
    let doc = col::<SiteContentDoc>(SITE_CONTENT)
        .find_one(bson::doc! { "page": &page, "section": &section })
        .await
        .map_err(super::db_err)?;
    let mut fields = BTreeMap::new();
    for field in schema.fields {
        for (suffix, default) in [("_en", field.default_en), ("_bn", field.default_bn)] {
            let key = format!("{}{suffix}", field.key);
            let value = doc.as_ref().and_then(|d| d.fields.get(&key)).cloned().unwrap_or_else(|| default.to_string());
            fields.insert(key, value);
        }
    }
    let slides = match &doc {
        Some(d) if schema.hero && !d.slides.is_empty() => d.slides.clone(),
        _ if schema.hero => default_slides(),
        _ => vec![],
    };
    Ok(SectionContent { fields, slides, customized: doc.is_some() })
}

#[server(input = Json)]
pub async fn cms_save_section(
    page: String,
    section: String,
    fields: BTreeMap<String, String>,
    slides: Vec<HeroSlide>,
) -> Result<(), ServerFnError> {
    use crate::content::section_schema;
    use crate::model::SiteContentDoc;
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    let schema = section_schema(&page, &section).ok_or_else(|| super::err("Unknown CMS section"))?;
    let fields = crate::server::cms::clean_fields(&page, &section, fields).map_err(super::err)?;
    let slides = if schema.hero { crate::server::cms::clean_slides(slides).map_err(super::err)? } else { vec![] };
    let col = col::<SiteContentDoc>(SITE_CONTENT);
    let existing = col.find_one(bson::doc! { "page": &page, "section": &section }).await.map_err(super::db_err)?;
    let doc = SiteContentDoc {
        id: existing.map(|d| d.id).unwrap_or_else(new_id),
        page: page.clone(),
        section: section.clone(),
        fields,
        slides,
        updated_by: me.full_name.clone(),
        updated_at: now_ms(),
    };
    col.replace_one(bson::doc! { "page": &page, "section": &section }, &doc)
        .upsert(true)
        .await
        .map_err(super::db_err)?;
    crate::server::cms::invalidate();
    Ok(())
}

/// Back to the code defaults for one section.
#[server(input = Json)]
pub async fn cms_reset_section(page: String, section: String) -> Result<(), ServerFnError> {
    use crate::model::SiteContentDoc;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    if crate::content::section_schema(&page, &section).is_none() {
        return Err(super::err("Unknown CMS section"));
    }
    col::<SiteContentDoc>(SITE_CONTENT)
        .delete_one(bson::doc! { "page": &page, "section": &section })
        .await
        .map_err(super::db_err)?;
    crate::server::cms::invalidate();
    Ok(())
}

// ---------- admin: info pages ----------

#[server(input = Json)]
pub async fn site_pages_list() -> Result<Vec<SitePage>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    crate::server::cms::ensure_site_pages().await?;
    find_vec(&col::<SitePage>(SITE_PAGES), bson::doc! {}, Some(bson::doc! { "slug": 1 }), None).await.map_err(super::db_err)
}

#[cfg(feature = "ssr")]
const RESERVED_SLUGS: [&str; 17] = [
    "admin", "api", "products", "combo", "category", "search", "checkout", "login", "account", "track-order", "contact", "wishlist",
    "forgot-password", "reset-password", "verify-email", "lp", "payment",
];

#[server(input = Json)]
pub async fn site_page_save(page: SitePage) -> Result<SitePage, ServerFnError> {
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    crate::server::cms::ensure_site_pages().await?;
    let mut p = page;
    p.slug = crate::rules::slugify(&p.slug);
    if p.slug.is_empty() {
        return Err(super::err("Give the page an address (slug)"));
    }
    if RESERVED_SLUGS.contains(&p.slug.as_str()) {
        return Err(super::err("That address is already used by the shop"));
    }
    if p.title_en.trim().is_empty() && p.title_bn.trim().is_empty() {
        return Err(super::err("Give the page a title"));
    }
    if p.body_en.chars().count() > 50_000 || p.body_bn.chars().count() > 50_000 {
        return Err(super::err("Page body is too long"));
    }
    let col = col::<SitePage>(SITE_PAGES);
    let clash = col
        .find_one(bson::doc! { "slug": &p.slug, "_id": { "$ne": &p.id } })
        .await
        .map_err(super::db_err)?;
    if clash.is_some() {
        return Err(super::err("Another page already uses that address"));
    }
    let now = now_ms();
    p.updated_by = me.full_name.clone();
    p.updated_at = now;
    if p.id.is_empty() {
        p.id = new_id();
        p.created_at = now;
        col.insert_one(&p).await.map_err(super::db_err)?;
    } else {
        let old = col.find_one(bson::doc! { "_id": &p.id }).await.map_err(super::db_err)?;
        let Some(old) = old else { return Err(super::err("Page not found")) };
        p.created_at = old.created_at;
        col.replace_one(bson::doc! { "_id": &p.id }, &p).await.map_err(super::db_err)?;
    }
    Ok(p)
}

#[server(input = Json)]
pub async fn site_page_set_published(id: String, published: bool) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    let r = col::<SitePage>(SITE_PAGES)
        .update_one(
            bson::doc! { "_id": &id },
            bson::doc! { "$set": { "published": published, "updated_by": &me.full_name, "updated_at": now_ms() } },
        )
        .await
        .map_err(super::db_err)?;
    if r.matched_count == 0 {
        return Err(super::err("Page not found"));
    }
    Ok(())
}

#[server(input = Json)]
pub async fn site_page_delete(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let r = col::<SitePage>(SITE_PAGES).delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    if r.deleted_count == 0 {
        return Err(super::err("Page not found"));
    }
    Ok(())
}

// ---------- admin: homepage sections ----------

#[server(input = Json)]
pub async fn admin_homepage_sections() -> Result<Vec<HomepageSection>, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::cms::all_sections().await
}

#[cfg(feature = "ssr")]
const SECTION_KINDS: [&str; 6] = ["collection", "category", "brand", "categories", "brands", "combos"];
#[cfg(feature = "ssr")]
const SECTION_LAYOUTS: [&str; 3] = ["row", "big", "grid"];

#[server(input = Json)]
pub async fn homepage_section_save(section: HomepageSection) -> Result<HomepageSection, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    crate::server::cms::ensure_homepage_sections().await?;
    let mut s = section;
    if s.title_en.trim().is_empty() && s.title_bn.trim().is_empty() {
        return Err(super::err("Give the section a title"));
    }
    if !SECTION_KINDS.contains(&s.kind.as_str()) {
        return Err(super::err("Unknown section kind"));
    }
    if !SECTION_LAYOUTS.contains(&s.layout.as_str()) {
        s.layout = "row".into();
    }
    if matches!(s.kind.as_str(), "collection" | "category" | "brand") && s.ref_slug.trim().is_empty() && s.product_ids.is_empty() {
        return Err(super::err("Pick what this section shows (reference or curated products)"));
    }
    s.ref_slug = s.ref_slug.trim().to_lowercase();
    s.product_ids.retain(|id| !id.trim().is_empty());
    s.product_ids.dedup();
    if s.product_ids.len() > 60 {
        return Err(super::err("At most 60 curated products"));
    }
    let col = col::<HomepageSection>(HOMEPAGE_SECTIONS);
    let now = now_ms();
    s.updated_at = now;
    if s.id.is_empty() {
        s.key = crate::rules::slugify(if s.key.trim().is_empty() { &s.title_en } else { &s.key });
        if s.key.is_empty() {
            s.key = "section".into();
        }
        // Free key: key, key-2, key-3, ...
        let base = s.key.clone();
        for n in 1..1000 {
            let key = if n == 1 { base.clone() } else { format!("{base}-{n}") };
            if col.find_one(bson::doc! { "key": &key }).await.map_err(super::db_err)?.is_none() {
                s.key = key;
                break;
            }
        }
        let last = crate::server::cms::all_sections().await?.iter().map(|x| x.sort).max().unwrap_or(0);
        s.sort = last + 10;
        s.builtin = false;
        s.id = new_id();
        s.created_at = now;
        col.insert_one(&s).await.map_err(super::db_err)?;
    } else {
        let old = col.find_one(bson::doc! { "_id": &s.id }).await.map_err(super::db_err)?;
        let Some(old) = old else { return Err(super::err("Section not found")) };
        // Key, position and built-in status are not staff-editable after creation.
        s.key = old.key;
        s.sort = old.sort;
        s.builtin = old.builtin;
        s.created_at = old.created_at;
        col.replace_one(bson::doc! { "_id": &s.id }, &s).await.map_err(super::db_err)?;
    }
    Ok(s)
}

/// Saves the new order (ids top to bottom).
#[server(input = Json)]
pub async fn homepage_sections_reorder(ids: Vec<String>) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let col = col::<HomepageSection>(HOMEPAGE_SECTIONS);
    for (i, id) in ids.iter().enumerate() {
        col.update_one(bson::doc! { "_id": id }, bson::doc! { "$set": { "sort": (i as i64 + 1) * 10, "updated_at": now_ms() } })
            .await
            .map_err(super::db_err)?;
    }
    Ok(())
}

/// Custom sections only; built-in rows are switched off instead.
#[server(input = Json)]
pub async fn homepage_section_delete(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let col = col::<HomepageSection>(HOMEPAGE_SECTIONS);
    let found = col.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    let Some(s) = found else { return Err(super::err("Section not found")) };
    if s.builtin {
        return Err(super::err("Built-in sections cannot be deleted; switch it off instead"));
    }
    col.delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    Ok(())
}
