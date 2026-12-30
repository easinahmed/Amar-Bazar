//! Storefront catalog, loaded once from the backend and shared through context.
//! shortcut: the shop loads every visible product up front (fine for a few hundred); switch the
//! pages to `list_products` filters with paging once the catalog grows past ~1000 products.

use crate::api::catalog::{list_brands, list_categories, list_products, ProductFilter};
use crate::api::combos::list_combos;
pub use crate::model::{tk, Brand, Category, Combo, Product, PublicShopSettings, ResolvedSection, SitePage, SupportSettings};
use leptos::prelude::*;

type Res<T> = Resource<Result<Vec<T>, ServerFnError>>;

#[derive(Clone, Copy)]
pub struct Catalog {
    pub products: Res<Product>,
    pub cats: Res<Category>,
    pub brands: Res<Brand>,
    pub combos: Res<Combo>,
    pub sections: Res<ResolvedSection>,
    pub shop: Resource<Result<PublicShopSettings, ServerFnError>>,
    pub site_pages: Res<SitePage>,
    pub support: Resource<Result<SupportSettings, ServerFnError>>,
}

impl Catalog {
    pub fn load() -> Self {
        Self {
            products: Resource::new(|| (), |_| list_products(ProductFilter::default())),
            cats: Resource::new(|| (), |_| list_categories()),
            brands: Resource::new(|| (), |_| list_brands()),
            combos: Resource::new(|| (), |_| list_combos()),
            // Created once in App context: creating this Resource inside
            // HomePage re-created it on every Transition re-render, looping
            // SSR forever (homepage hang).
            sections: Resource::new(|| (), |_| crate::api::cms::homepage_sections()),
            shop: Resource::new(|| (), |_| crate::api::payments::get_public_shop_settings()),
            site_pages: Resource::new(|| (), |_| crate::api::cms::list_site_pages()),
            support: Resource::new(|| (), |_| crate::api::support::support_settings_get()),
        }
    }
    pub fn products(&self) -> Vec<Product> {
        self.products.get().and_then(Result::ok).unwrap_or_default()
    }
    pub fn cats(&self) -> Vec<Category> {
        self.cats.get().and_then(Result::ok).unwrap_or_default()
    }
    pub fn brands(&self) -> Vec<Brand> {
        self.brands.get().and_then(Result::ok).unwrap_or_default()
    }
    pub fn sections(&self) -> Option<Result<Vec<ResolvedSection>, ServerFnError>> {
        self.sections.get()
    }
    pub fn shop(&self) -> Option<Result<PublicShopSettings, ServerFnError>> {
        self.shop.get()
    }
    pub fn site_page(&self, slug: &str) -> Option<Result<Option<SitePage>, ServerFnError>> {
        self.site_pages.get().map(|r| r.map(|pages| pages.into_iter().find(|p| p.slug == slug)))
    }
    pub fn combos(&self) -> Vec<Combo> {
        self.combos.get().and_then(Result::ok).unwrap_or_default()
    }
    pub fn combo_by_id(&self, id: &str) -> Option<Combo> {
        self.combos.with(|r| r.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.iter().find(|c| c.id == id).cloned()))
    }
    pub fn by_id(&self, id: &str) -> Option<Product> {
        self.products.with(|r| r.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.iter().find(|p| p.id == id).cloned()))
    }
    pub fn price_of(&self, id: &str) -> i64 {
        self.products.with(|r| r.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.iter().find(|p| p.id == id).map(|p| p.price)).unwrap_or(0))
    }
}

pub fn use_catalog() -> Catalog {
    expect_context::<Catalog>()
}

/// Placeholder letter for products/categories without photos (no emoji in UI).
pub fn placeholder_letter(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "A".to_string())
}

/// Card background per category; literal class names so Tailwind picks them up.
pub fn tint(cat: &str) -> &'static str {
    match cat {
        "honey" => "bg-amber-50",
        "oil" => "bg-yellow-50",
        "dates" | "gurr" => "bg-orange-50",
        "spices" => "bg-red-50",
        "nuts" => "bg-stone-100",
        "beverage" => "bg-emerald-50",
        "combo" => "bg-rose-50",
        _ => "bg-lime-50",
    }
}

pub fn description(p: &Product) -> String {
    for d in [&p.full_description_en, &p.description_en, &p.full_description_bn, &p.description_bn] {
        if !d.trim().is_empty() {
            return d.clone();
        }
    }
    format!(
        "{} by {} is sourced directly from trusted producers and packed in small batches, so it keeps its natural taste, aroma and purity. No added preservatives, colours or adulteration.",
        p.name, p.brand
    )
}

pub fn benefits(cat: &str) -> &'static [&'static str] {
    match cat {
        "honey" => &["Boosts immunity", "Supports digestion and relieves acidity", "Natural source of energy", "Soothes cold, cough and sore throat", "Good for skin care"],
        "oil" => &["Cold-pressed, rich natural aroma", "Source of healthy fats", "Ideal for daily cooking and frying", "No chemical refining"],
        "dates" | "gurr" => &["Natural sweetener, rich in minerals", "Instant energy", "High in fibre, supports digestion", "Rich in iron and antioxidants"],
        "nuts" => &["Rich in protein and healthy fats", "Supports heart health", "Great for snacking and baking"],
        "spices" => &["Freshly ground, strong aroma", "No artificial colour", "Rich in antioxidants"],
        _ => &["Carefully selected quality", "Hygienically packed", "Safe for the whole family"],
    }
}

pub fn storage(cat: &str) -> &'static str {
    match cat {
        "honey" | "gurr" => "Store in a cool, dry place. Keep away from direct sunlight and do not refrigerate.",
        "oil" => "Store in a cool, dark place with the cap tightly closed.",
        _ => "Store in an airtight container in a cool, dry place.",
    }
}

fn is_organic(p: &Product) -> bool {
    p.name.to_lowercase().contains("organic")
}

/// Same-category items first, then the rest, capped at 12.
pub fn related(all: &[Product], p: &Product) -> Vec<Product> {
    let mut v: Vec<_> = all.iter().filter(|o| o.category == p.category && o.id != p.id).cloned().collect();
    v.extend(all.iter().filter(|o| o.category != p.category).cloned());
    v.truncate(12);
    v
}

pub fn category_name(cats: &[Category], slug: &str) -> String {
    match slug {
        "offer" => "Offer Zone".into(),
        "combo" => "Combos".into(),
        "all" => "All Products".into(),
        "certified" | "organic" => "Organic Certified".into(),
        _ => cats.iter().find(|c| c.slug == slug).map(|c| c.name.clone()).unwrap_or_else(|| "Products".into()),
    }
}

pub fn by_category(all: &[Product], slug: &str) -> Vec<Product> {
    all.iter()
        .filter(|p| match slug {
            "all" => true,
            "offer" => p.has_discount(),
            "organic" | "certified" => is_organic(p),
            "combo" => p.combo_deal || p.category == "combo",
            s => p.category == s,
        })
        .cloned()
        .collect()
}

pub fn search(all: &[Product], q: &str) -> Vec<Product> {
    let terms: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    if terms.is_empty() {
        return vec![];
    }
    // Every word must match somewhere, like the backend search ("honey 1kg").
    all.iter()
        .filter(|p| {
            let hay = format!("{} {} {} {}", p.name, p.category, p.subcategory, p.brand).to_lowercase();
            terms.iter().all(|t| hay.contains(t))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str, cat: &str, price: i64, old: i64, name: &str) -> Product {
        Product { id: id.into(), category: cat.into(), price, original_price: old, name: name.into(), ..Default::default() }
    }

    #[test]
    fn catalog_helpers() {
        let all = vec![p("1", "honey", 100, 120, "Black Seed Honey"), p("2", "honey", 50, 50, "Lychee Honey"), p("3", "oil", 10, 10, "Organic Mustard Oil")];
        assert_eq!(by_category(&all, "offer").len(), 1);
        assert_eq!(by_category(&all, "certified")[0].id, "3");
        assert_eq!(search(&all, "HONEY").len(), 2);
        assert!(search(&all, "  ").is_empty());
        let r = related(&all, &all[0]);
        assert_eq!(r.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["2", "3"]);
        assert_eq!(category_name(&[], "offer"), "Offer Zone");
    }
}
