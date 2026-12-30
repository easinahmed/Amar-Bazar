use crate::model::{Brand, Category, Product};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProductFilter {
    /// Category slug.
    pub category: String,
    pub subcategory: String,
    pub brand: String,
    pub search: String,
    pub featured: bool,
    pub best_seller: bool,
    pub just_landed: bool,
    pub combo_deal: bool,
    pub discounted: bool,
    pub limit: i64,
    pub skip: u64,
}

/// What the product form saves. Stock edits are applied as a difference to the live value
/// (`stock - stock_base`), so orders placed while the form was open are never overwritten.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProductInput {
    pub product: Product,
    pub stock_base: i64,
    /// variant id -> stock the form loaded.
    pub variant_stock_base: BTreeMap<String, i64>,
}

pub const PRODUCT_FLAGS: [&str; 6] = ["featured", "best_seller", "just_landed", "combo_deal", "pre_order", "is_active"];

// ---------- storefront ----------

/// Active products, featured first then newest.
#[server(input = Json)]
pub async fn list_products(filter: ProductFilter) -> Result<Vec<Product>, ServerFnError> {
    use crate::server::db::*;
    use bson::{doc, Bson};
    let mut q = doc! { "is_active": true };
    if !filter.category.is_empty() {
        q.insert("category", &filter.category);
    }
    if !filter.subcategory.is_empty() {
        q.insert("subcategory", ci_exact(&filter.subcategory));
    }
    if !filter.brand.is_empty() {
        q.insert("brand", ci_exact(&filter.brand));
    }
    for (on, key) in [(filter.featured, "featured"), (filter.best_seller, "best_seller"), (filter.just_landed, "just_landed"), (filter.combo_deal, "combo_deal")] {
        if on {
            q.insert(key, true);
        }
    }
    if filter.discounted {
        q.insert("$expr", doc! { "$gt": ["$original_price", "$price"] });
    }
    let terms: Vec<Bson> = filter
        .search
        .split_whitespace()
        .take(8)
        .map(|t| {
            let re = bson::Regex { pattern: regex_escape(t), options: "i".into() };
            let or: Vec<Bson> = ["name", "brand", "category", "subcategory", "description_en", "description_bn"]
                .iter()
                .map(|f| Bson::Document(doc! { *f: re.clone() }))
                .collect();
            Bson::Document(doc! { "$or": or })
        })
        .collect();
    if !terms.is_empty() {
        q.insert("$and", terms);
    }
    let products = col::<Product>(PRODUCTS);
    let mut find = products.find(q).sort(doc! { "featured": -1, "created_at": -1, "_id": -1 }).skip(filter.skip);
    // Never an unbounded dump: default (storefront catalog) caps at 1000.
    find = find.limit(if filter.limit > 0 { filter.limit.min(1000) } else { 1000 });
    use futures::TryStreamExt;
    let list: Vec<Product> = find.await.map_err(super::db_err)?.try_collect().await.map_err(super::db_err)?;
    Ok(list.into_iter().map(crate::rules::public_product).collect())
}

/// One active product by slug (or id).
#[server(input = Json)]
pub async fn get_product(slug: String) -> Result<Option<Product>, ServerFnError> {
    use crate::server::db::*;
    let p = col::<Product>(PRODUCTS)
        .find_one(bson::doc! { "is_active": true, "$or": [{ "slug": &slug }, { "_id": &slug }] })
        .await
        .map_err(super::db_err)?;
    Ok(p.map(crate::rules::public_product))
}

/// Same category first, then the rest; 12 at most.
#[server(input = Json)]
pub async fn related_products(product_id: String, category: String) -> Result<Vec<Product>, ServerFnError> {
    let mut same = list_products(ProductFilter { category: category.clone(), limit: 12, ..Default::default() }).await?;
    same.retain(|p| p.id != product_id);
    if same.len() < 12 {
        let rest = list_products(ProductFilter { limit: 24, ..Default::default() }).await?;
        same.extend(rest.into_iter().filter(|p| p.category != category && p.id != product_id));
    }
    same.truncate(12);
    Ok(same)
}

#[server(input = Json)]
pub async fn list_categories() -> Result<Vec<Category>, ServerFnError> {
    use crate::server::db::*;
    find_vec(&col::<Category>(CATEGORIES), bson::doc! { "is_active": true }, Some(bson::doc! { "sort": 1, "created_at": -1 }), None)
        .await
        .map_err(super::db_err)
}

#[server(input = Json)]
pub async fn list_brands() -> Result<Vec<Brand>, ServerFnError> {
    use crate::server::db::*;
    find_vec(&col::<Brand>(BRANDS), bson::doc! { "is_active": true }, Some(bson::doc! { "created_at": -1 }), None)
        .await
        .map_err(super::db_err)
}

// ---------- admin: products ----------

/// Every product with cost prices; hidden ones only when asked.
#[server(input = Json)]
pub async fn admin_products(include_hidden: bool) -> Result<Vec<Product>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let f = if include_hidden { bson::doc! {} } else { bson::doc! { "is_active": true } };
    find_vec(&col::<Product>(PRODUCTS), f, Some(bson::doc! { "created_at": -1 }), None).await.map_err(super::db_err)
}

#[server(input = Json)]
pub async fn admin_product(id: String) -> Result<Product, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    col::<Product>(PRODUCTS).find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Product not found"))
}

#[cfg(feature = "ssr")]
async fn check_category(p: &Product) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    let cat = col::<Category>(CATEGORIES).find_one(bson::doc! { "slug": &p.category }).await.map_err(super::db_err)?;
    let Some(cat) = cat else { return Err(super::err("Select a category that exists")) };
    if !p.subcategory.is_empty() && !cat.subcategories.iter().any(|s| s.eq_ignore_ascii_case(&p.subcategory)) {
        return Err(super::err("Subcategory must belong to the selected category"));
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn unique_slug(base: &str, except_id: &str) -> Result<String, ServerFnError> {
    use crate::server::db::*;
    let base = if base.is_empty() { "product".to_string() } else { base.to_string() };
    for n in 0..1000 {
        let slug = if n == 0 { base.clone() } else { format!("{base}-{n}") };
        let taken = col::<Product>(PRODUCTS)
            .find_one(bson::doc! { "slug": &slug, "_id": { "$ne": except_id } })
            .await
            .map_err(super::db_err)?;
        if taken.is_none() {
            return Ok(slug);
        }
    }
    Err(super::err("Could not find a free product address"))
}

#[server(input = Json)]
pub async fn save_product(input: ProductInput) -> Result<Product, ServerFnError> {
    use crate::server::cloudinary::is_allowed_image_url;
    use crate::server::db::*;
    use bson::{doc, Bson, Document};
    crate::server::auth::require_staff().await?;
    let mut p = input.product;
    let all_images = p.images.iter().chain(p.variants.iter().flat_map(|v| &v.images)).chain(p.options.iter().flat_map(|o| o.values.iter().flat_map(|v| &v.images)));
    if !all_images.into_iter().all(|u| is_allowed_image_url(u)) {
        return Err(super::err("Product images must be Cloudinary uploads"));
    }
    // Renaming keeps the address: a cleared slug on an existing product means "keep it",
    // not "regenerate from the new name".
    if !p.id.is_empty() && p.slug.trim().is_empty() {
        if let Some(current) = col::<Product>(PRODUCTS).find_one(bson::doc! { "_id": &p.id }).await.map_err(super::db_err)? {
            p.slug = current.slug;
        }
    }
    crate::rules::normalize_product(&mut p).map_err(super::err)?;
    check_category(&p).await?;
    for v in &mut p.variants {
        if v.id.is_empty() {
            v.id = new_id();
        }
    }
    let products = col::<Product>(PRODUCTS);
    let now = now_ms();
    p.slug = unique_slug(&crate::rules::slugify(&p.slug), &p.id).await?;
    p.updated_at = now;

    if p.id.is_empty() {
        p.id = new_id();
        p.created_at = now;
        p.rating = 0.0;
        p.reviews = 0;
        products.insert_one(&p).await.map_err(super::db_err)?;
        return Ok(p);
    }

    let current = products.find_one(doc! { "_id": &p.id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Product not found"))?;
    // Every field but stock, rating and history goes in as a literal ($-safe).
    let mut fields = to_doc(&p);
    for k in ["_id", "stock", "variants", "created_at", "rating", "reviews"] {
        fields.remove(k);
    }
    let mut set: Document = fields.into_iter().map(|(k, v)| (k, Bson::Document(doc! { "$literal": v }))).collect();
    let mut stages = vec![];
    if p.variants.is_empty() {
        let delta = p.stock - input.stock_base;
        set.insert("variants", Bson::Array(vec![]));
        stages.push(doc! { "$set": set });
        let base = if current.variants.is_empty() { doc! { "$ifNull": ["$stock", 0] } } else { doc! { "$literal": p.stock - delta } };
        stages.push(doc! { "$set": { "stock": { "$max": [0, { "$add": [base, delta] }] } } });
    } else {
        // Each sent variant on top of its live row: live stock plus the form's difference, never below 0.
        let known: std::collections::HashSet<_> = current.variants.iter().map(|v| v.id.clone()).collect();
        let next: Vec<Bson> = p
            .variants
            .iter()
            .map(|v| {
                let delta = if known.contains(&v.id) { v.stock - input.variant_stock_base.get(&v.id).copied().unwrap_or(v.stock) } else { 0 };
                let mut d = to_doc(v);
                d.insert("delta", delta);
                Bson::Document(d)
            })
            .collect();
        set.insert(
            "variants",
            doc! { "$map": {
                "input": { "$literal": next },
                "as": "next",
                "in": { "$let": {
                    "vars": { "live": { "$first": { "$filter": { "input": { "$ifNull": ["$variants", []] }, "cond": { "$eq": ["$$this.id", "$$next.id"] } } } } },
                    "in": { "$mergeObjects": [
                        { "$unsetField": { "field": "delta", "input": "$$next" } },
                        { "stock": { "$max": [0, { "$add": [{ "$ifNull": ["$$live.stock", "$$next.stock"] }, "$$next.delta"] }] } }
                    ] }
                } }
            } },
        );
        stages.push(doc! { "$set": set });
        stages.push(doc! { "$set": { "stock": { "$sum": "$variants.stock" } } });
    }
    products.update_one(doc! { "_id": &p.id }, stages).await.map_err(super::db_err)?;
    let mut saved = products.find_one(doc! { "_id": &p.id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Product not found"))?;
    crate::rules::derive_variant_totals(&mut saved);
    Ok(saved)
}

#[server(input = Json)]
pub async fn delete_product(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let r = col::<Product>(PRODUCTS).delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    if r.deleted_count == 0 {
        return Err(super::err("Product not found"));
    }
    Ok(())
}

/// Copy a product as a hidden draft: new id/address, fresh variant ids, zero stock and
/// no reviews, so the copy never double-counts inventory before staff review it.
#[server(input = Json)]
pub async fn duplicate_product(id: String) -> Result<Product, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let products = col::<Product>(PRODUCTS);
    let mut p = products.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Product not found"))?;
    let now = now_ms();
    p.id = new_id();
    p.name = format!("{} (copy)", p.name);
    p.slug = unique_slug(&format!("{}-copy", p.slug), &p.id).await?;
    p.stock = 0;
    for v in &mut p.variants {
        v.id = new_id();
        v.stock = 0;
    }
    p.is_active = false;
    p.rating = 0.0;
    p.reviews = 0;
    p.created_at = now;
    p.updated_at = now;
    products.insert_one(&p).await.map_err(super::db_err)?;
    Ok(p)
}

/// Inventory: +/- stock on a product or one of its variants, never below 0.
/// Every applied change is logged to stock_movements.
#[server(input = Json)]
pub async fn adjust_stock(id: String, variant_id: String, delta: i64) -> Result<Product, ServerFnError> {
    use crate::server::db::*;
    use bson::doc;
    let me = crate::server::auth::require_staff().await?;
    let products = col::<Product>(PRODUCTS);
    let before = products.find_one(doc! { "_id": &id }).await.map_err(super::db_err)?;
    let stock_of = |p: &Product| {
        if variant_id.is_empty() {
            p.stock
        } else {
            p.variants.iter().find(|v| v.id == variant_id).map(|v| v.stock).unwrap_or(0)
        }
    };
    let stages = if variant_id.is_empty() {
        vec![doc! { "$set": { "stock": { "$cond": [
            { "$gt": [{ "$size": { "$ifNull": ["$variants", []] } }, 0] },
            "$stock",
            { "$max": [0, { "$add": [{ "$ifNull": ["$stock", 0] }, delta] }] }
        ] } } }]
    } else {
        vec![
            doc! { "$set": { "variants": { "$map": { "input": "$variants", "as": "v", "in": { "$cond": [
                { "$eq": ["$$v.id", &variant_id] },
                { "$mergeObjects": ["$$v", { "stock": { "$max": [0, { "$add": ["$$v.stock", delta] }] } }] },
                "$$v"
            ] } } } } },
            doc! { "$set": { "stock": { "$sum": "$variants.stock" } } },
        ]
    };
    let filter = if variant_id.is_empty() { doc! { "_id": &id } } else { doc! { "_id": &id, "variants.id": &variant_id } };
    let r = products.update_one(filter, stages).await.map_err(super::db_err)?;
    if r.matched_count == 0 {
        return Err(super::err("Product or combination not found"));
    }
    let after = products.find_one(doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Product not found"))?;
    if let Some(before) = &before {
        let label = before.variants.iter().find(|v| v.id == variant_id).map(|v| v.label.clone()).unwrap_or_default();
        let applied = stock_of(&after) - stock_of(before);
        let actor = crate::server::orders::actor(&me);
        crate::server::inventory::log_movement(
            &id,
            &after.name,
            &variant_id,
            &label,
            applied,
            stock_of(&after),
            "Quick adjustment",
            &actor,
        )
        .await;
        if applied > 0 {
            // Finance auto-booking (stock purchase expense); best-effort, never blocks stock.
            let unit_cost = before
                .variants
                .iter()
                .find(|v| v.id == variant_id)
                .map(|v| if v.cost_price > 0 { v.cost_price } else { before.cost_price })
                .unwrap_or(before.cost_price)
                .max(0);
            crate::server::finance::on_stock_increase(&after.name, &label, applied, unit_cost, &actor).await;
        }
    }
    Ok(after)
}

/// Placement switches (featured, best seller, combo deal, visible...).
#[server(input = Json)]
pub async fn set_product_flag(id: String, flag: String, value: bool) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    if !PRODUCT_FLAGS.contains(&flag.as_str()) {
        return Err(super::err("Unknown setting"));
    }
    col::<Product>(PRODUCTS)
        .update_one(bson::doc! { "_id": &id }, bson::doc! { "$set": { flag: value, "updated_at": now_ms() } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

// ---------- admin: categories ----------

#[cfg(feature = "ssr")]
async fn counts_by(field: &str) -> Result<std::collections::HashMap<String, i64>, ServerFnError> {
    use crate::server::db::*;
    let all = find_vec(&col::<Product>(PRODUCTS), bson::doc! { "is_active": true }, None, None).await.map_err(super::db_err)?;
    let mut m = std::collections::HashMap::new();
    for p in all {
        let key = if field == "category" { p.category } else { p.brand };
        *m.entry(key.trim().to_lowercase()).or_insert(0) += 1;
    }
    Ok(m)
}

/// Hidden ones too, each with how many visible products it holds.
#[server(input = Json)]
pub async fn admin_categories() -> Result<Vec<Category>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let counts = counts_by("category").await?;
    let mut list = find_vec(&col::<Category>(CATEGORIES), bson::doc! {}, Some(bson::doc! { "sort": 1, "created_at": -1 }), None).await.map_err(super::db_err)?;
    for c in &mut list {
        c.product_count = counts.get(&c.slug).copied().unwrap_or(0);
    }
    Ok(list)
}

/// Create or edit. A renamed subcategory or slug carries its products along; a subcategory
/// still used by a product cannot be removed.
#[server(input = Json)]
pub async fn save_category(category: Category) -> Result<Category, ServerFnError> {
    use crate::rules::*;
    use crate::server::db::*;
    use bson::doc;
    crate::server::auth::require_staff().await?;
    let mut c = category;
    c.name = clean(&c.name, 80);
    if c.name.is_empty() {
        return Err(super::err("Category name is required"));
    }
    if !matches!(c.navbar_section.as_str(), "" | "none" | "featured" | "combos") {
        return Err(super::err("Navbar section must be none, featured or combos"));
    }
    if c.navbar_section.is_empty() {
        c.navbar_section = "none".into();
    }
    // Slug-stable rename: only an explicitly edited slug changes the address. A cleared
    // slug on an existing category keeps the old one (filled in below once it is loaded).
    let slug_cleared = c.slug.trim().is_empty();
    if !slug_cleared {
        c.slug = slugify(&c.slug);
    }
    c.subcategories = normalize_names(&c.subcategories);
    c.product_count = 0;
    if !c.image.is_empty() && !crate::server::cloudinary::is_allowed_image_url(&c.image) {
        return Err(super::err("Category image must be a Cloudinary upload"));
    }
    let cats = col::<Category>(CATEGORIES);
    let products = col::<Product>(PRODUCTS);
    if slug_cleared {
        c.slug = if c.id.is_empty() {
            slugify(&c.name)
        } else {
            cats.find_one(doc! { "_id": &c.id }).await.map_err(super::db_err)?.map(|old| old.slug).unwrap_or_else(|| slugify(&c.name))
        };
    }
    if cats.find_one(doc! { "slug": &c.slug, "_id": { "$ne": &c.id } }).await.map_err(super::db_err)?.is_some() {
        return Err(super::err("Another category already uses this address (slug)"));
    }
    if c.id.is_empty() {
        c.id = new_id();
        c.created_at = now_ms();
        cats.insert_one(&c).await.map_err(super::db_err)?;
        return Ok(c);
    }
    let old = cats.find_one(doc! { "_id": &c.id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Category not found"))?;
    let renames = renamed(&old.subcategories, &c.subcategories);
    let removed: Vec<String> = old
        .subcategories
        .iter()
        .filter(|s| !c.subcategories.iter().any(|n| n.eq_ignore_ascii_case(s)) && !renames.iter().any(|(f, _)| f == *s))
        .cloned()
        .collect();
    if !removed.is_empty() {
        let res: Vec<_> = removed.iter().map(|s| bson::Bson::RegularExpression(ci_exact(s))).collect();
        if products.find_one(doc! { "category": &old.slug, "subcategory": { "$in": res } }).await.map_err(super::db_err)?.is_some() {
            return Err(super::err("Cannot remove a subcategory assigned to a product"));
        }
    }
    c.created_at = old.created_at;
    cats.replace_one(doc! { "_id": &c.id }, &c).await.map_err(super::db_err)?;
    for (from, to) in renames {
        products
            .update_many(doc! { "category": &old.slug, "subcategory": ci_exact(&from) }, doc! { "$set": { "subcategory": to } })
            .await
            .map_err(super::db_err)?;
    }
    if old.slug != c.slug {
        products.update_many(doc! { "category": &old.slug }, doc! { "$set": { "category": &c.slug } }).await.map_err(super::db_err)?;
    }
    Ok(c)
}

/// Refused while any product (hidden ones too) still uses it.
#[server(input = Json)]
pub async fn delete_category(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let cats = col::<Category>(CATEGORIES);
    let c = cats.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Category not found"))?;
    let n = col::<Product>(PRODUCTS).count_documents(bson::doc! { "category": &c.slug }).await.map_err(super::db_err)?;
    if n > 0 {
        return Err(super::err(format!("{n} product(s) still use this category. Move or delete them first.")));
    }
    cats.delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    Ok(())
}

// ---------- admin: brands ----------

#[server(input = Json)]
pub async fn admin_brands() -> Result<Vec<Brand>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let counts = counts_by("brand").await?;
    let mut list = find_vec(&col::<Brand>(BRANDS), bson::doc! {}, Some(bson::doc! { "created_at": -1 }), None).await.map_err(super::db_err)?;
    for b in &mut list {
        b.product_count = counts.get(&b.name.trim().to_lowercase()).copied().unwrap_or(0);
    }
    Ok(list)
}

/// Products keep the brand's name, so a rename carries them along.
#[server(input = Json)]
pub async fn save_brand(brand: Brand) -> Result<Brand, ServerFnError> {
    use crate::rules::*;
    use crate::server::db::*;
    use bson::doc;
    crate::server::auth::require_staff().await?;
    let mut b = brand;
    b.name = clean(&b.name, 80);
    if b.name.is_empty() {
        return Err(super::err("Brand name is required"));
    }
    // Slug-stable rename: an explicitly edited slug wins; a cleared slug keeps the old
    // address on edit and derives from the name only for a new brand.
    let slug_cleared = b.slug.trim().is_empty();
    if !slug_cleared {
        b.slug = slugify(&b.slug);
    }
    b.product_count = 0;
    if !b.image.is_empty() && !crate::server::cloudinary::is_allowed_image_url(&b.image) {
        return Err(super::err("Brand logo must be a Cloudinary upload"));
    }
    let brands = col::<Brand>(BRANDS);
    if slug_cleared {
        b.slug = if b.id.is_empty() {
            slugify(&b.name)
        } else {
            brands.find_one(doc! { "_id": &b.id }).await.map_err(super::db_err)?.map(|old| old.slug).unwrap_or_else(|| slugify(&b.name))
        };
    }
    if brands.find_one(doc! { "slug": &b.slug, "_id": { "$ne": &b.id } }).await.map_err(super::db_err)?.is_some() {
        return Err(super::err("Another brand already uses this address (slug)"));
    }
    // Products carry the brand by name, so names stay unique even though slugs are stable.
    if brands.find_one(doc! { "name": ci_exact(&b.name), "_id": { "$ne": &b.id } }).await.map_err(super::db_err)?.is_some() {
        return Err(super::err("A brand with this name already exists"));
    }
    if b.id.is_empty() {
        b.id = new_id();
        b.created_at = now_ms();
        brands.insert_one(&b).await.map_err(super::db_err)?;
        return Ok(b);
    }
    let old = brands.find_one(doc! { "_id": &b.id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Brand not found"))?;
    b.created_at = old.created_at;
    brands.replace_one(doc! { "_id": &b.id }, &b).await.map_err(super::db_err)?;
    if old.name != b.name {
        col::<Product>(PRODUCTS).update_many(doc! { "brand": ci_exact(&old.name) }, doc! { "$set": { "brand": &b.name } }).await.map_err(super::db_err)?;
    }
    Ok(b)
}

#[server(input = Json)]
pub async fn delete_brand(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let brands = col::<Brand>(BRANDS);
    let b = brands.find_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Brand not found"))?;
    let n = col::<Product>(PRODUCTS).count_documents(bson::doc! { "brand": ci_exact(&b.name) }).await.map_err(super::db_err)?;
    if n > 0 {
        return Err(super::err(format!("{n} product(s) still use this brand. Change them first.")));
    }
    brands.delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    Ok(())
}
