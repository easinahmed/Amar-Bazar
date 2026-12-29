//! First-boot data: an admin from ADMIN_EMAIL / ADMIN_PASSWORD and the starter catalog.
//! Runs only when the collections are empty, so it never overwrites the shop's own data.

use super::auth::{hash_password, UserDoc};
use super::db::{col, new_id, now_ms, BRANDS, CATEGORIES, PRODUCTS, USERS};
use crate::model::{Brand, Category, Product};
use crate::rules::slugify;
use bson::doc;

// (slug, name, category slug, price, original price, brand, tag, organic)
static PRODUCTS_SEED: &[(&str, &str, &str, i64, i64, &str, &str, bool)] = &[
    ("gawa-ghee-1kg", "Gawa Ghee 1kg", "oil", 1940, 1990, "Shuddho", "Best Selling", false),
    ("sundarban-honey-1kg", "Sundarban Honey 1kg", "honey", 2400, 2500, "Modhu Ghor", "Best Selling", false),
    ("black-seed-honey-1kg", "Black Seed Honey 1kg", "honey", 1550, 1600, "Modhu Ghor", "Best Selling", false),
    ("mustard-oil-5l", "Deshi Mustard Oil 5 Liter", "oil", 1700, 1800, "Shuddho", "Best Selling", false),
    ("mustard-oil-2l", "Deshi Mustard Oil 2 Liter", "oil", 720, 760, "Shuddho", "", false),
    ("black-seed-honey-500g", "Black Seed Honey 500g", "honey", 800, 0, "Modhu Ghor", "", false),
    ("lychee-honey-500g", "Lychee Flower Honey 500g", "honey", 700, 0, "Modhu Ghor", "", false),
    ("honey-nuts-800g", "Honey Nuts 800g", "honey", 1600, 1700, "Modhu Ghor", "", false),
    ("honey-comb-500g", "Honey with Comb 500g", "honey", 1000, 0, "Modhu Ghor", "New Arrival", true),
    ("ajwa-dates-1kg", "Ajwa Dates 1kg", "dates", 1850, 1950, "Khejur Bari", "Best Selling", false),
    ("medjool-dates-1kg", "Medjool Dates 1kg", "dates", 2200, 2300, "Khejur Bari", "", false),
    ("mabroom-dates-500g", "Mabroom Dates 500g", "dates", 950, 0, "Khejur Bari", "New Arrival", false),
    ("patali-gur-1kg", "Date Palm Jaggery (Patali) 1kg", "gurr", 550, 600, "Khejur Bari", "Best Selling", true),
    ("liquid-gur-1kg", "Liquid Date Jaggery 1kg", "gurr", 480, 0, "Khejur Bari", "PRE ORDER", true),
    ("turmeric-powder-500g", "Turmeric Powder 500g", "spices", 320, 350, "Mosla Ghor", "", false),
    ("chili-powder-500g", "Chili Powder 500g", "spices", 300, 0, "Mosla Ghor", "", false),
    ("cumin-200g", "Whole Cumin 200g", "spices", 260, 0, "Mosla Ghor", "", false),
    ("cashew-500g", "Cashew Nuts 500g", "nuts", 850, 900, "Badam Bari", "", false),
    ("almond-500g", "Almonds 500g", "nuts", 780, 0, "Badam Bari", "", false),
    ("chia-seeds-250g", "Chia Seeds 250g", "nuts", 350, 0, "Badam Bari", "New Arrival", true),
    ("green-tea-100g", "Organic Green Tea 100g", "beverage", 400, 0, "Cha Bagan", "", true),
    ("organic-coffee-200g", "Organic Coffee 200g", "beverage", 650, 700, "Cha Bagan", "New Arrival", true),
    ("chinigura-rice-5kg", "Chinigura Rice 5kg", "rice", 900, 950, "Dhaner Desh", "", false),
    ("red-rice-2kg", "Red Rice 2kg", "rice", 360, 0, "Dhaner Desh", "", true),
    ("lal-atta-2kg", "Lal Atta 2kg", "flour", 170, 0, "Dhaner Desh", "", false),
    ("moshur-dal-1kg", "Moshur Dal 1kg", "flour", 160, 0, "Dhaner Desh", "", false),
    ("mango-pickle-400g", "Mango Pickle 400g", "pickle", 280, 0, "Mayer Hater", "", false),
    ("olive-pickle-400g", "Olive Pickle 400g", "pickle", 260, 0, "Mayer Hater", "", false),
    ("coconut-oil-500ml", "Virgin Coconut Oil 500ml", "oil", 450, 480, "Shuddho", "", true),
    ("combo-jaggery-family", "Jaggery Family Combo", "combo", 1450, 1650, "Khejur Bari", "", false),
    ("combo-honey-duo", "Honey Duo Combo", "combo", 2900, 3300, "Modhu Ghor", "", false),
    ("combo-breakfast", "Healthy Breakfast Combo", "combo", 1990, 2160, "Badam Bari", "", false),
    ("combo-winter", "Winter Special Combo", "combo", 2500, 2790, "Khejur Bari", "PRE ORDER", false),
];

// (slug, name, unused legacy field, subcategories)
static CATEGORIES_SEED: &[(&str, &str, &str, &[&str])] = &[
    ("gurr", "Gurr", "", &[]),
    ("honey", "Honey", "", &["Sundarban Honey", "Black Seed Honey", "Lychee Honey", "Honey Comb"]),
    ("dates", "Dates", "", &["Ajwa", "Medjool", "Mabroom"]),
    ("spices", "Spices", "", &["Powder Spices", "Whole Spices"]),
    ("nuts", "Nuts & Seeds", "", &["Nuts", "Seeds"]),
    ("beverage", "Beverage", "", &["Tea", "Coffee"]),
    ("rice", "Rice", "", &[]),
    ("flour", "Flours & Lentils", "", &["Atta", "Dal"]),
    ("oil", "Oil & Ghee", "", &[]),
    ("pickle", "Pickle", "", &[]),
    ("combo", "Combos", "", &[]),
];

pub async fn run() -> mongodb::error::Result<()> {
    let users = col::<UserDoc>(USERS);
    if users.count_documents(doc! { "role": "admin" }).await? == 0 {
        match (std::env::var("ADMIN_EMAIL"), std::env::var("ADMIN_PASSWORD")) {
            (Ok(email), Ok(pw)) if pw.len() >= crate::rules::MIN_PASSWORD => {
                users
                    .insert_one(UserDoc {
                        id: new_id(),
                        full_name: "Admin".into(),
                        email: email.trim().to_lowercase(),
                        password_hash: hash_password(&pw),
                        role: "admin".into(),
                        is_active: true,
                        created_at: now_ms(),
                        ..Default::default()
                    })
                    .await?;
                println!("Created admin account {email}");
            }
            _ => eprintln!("No admin account yet: set ADMIN_EMAIL and ADMIN_PASSWORD (8+ chars) and restart"),
        }
    }

    let categories = col::<Category>(CATEGORIES);
    if categories.count_documents(doc! {}).await? == 0 {
        let now = now_ms();
        let docs: Vec<_> = CATEGORIES_SEED
            .iter()
            .enumerate()
            .map(|(i, (slug, name, emoji, subs))| Category {
                id: new_id(),
                slug: slug.to_string(),
                name: name.to_string(),
                emoji: emoji.to_string(),
                subcategories: subs.iter().map(|s| s.to_string()).collect(),
                show_in_nav: *slug != "combo",
                sort: i as i64,
                created_at: now - i as i64,
                ..Default::default()
            })
            .collect();
        categories.insert_many(docs).await?;
    }

    let products = col::<Product>(PRODUCTS);
    if products.count_documents(doc! {}).await? == 0 {
        let now = now_ms();
        let mut brands: Vec<&str> = vec![];
        let docs: Vec<_> = PRODUCTS_SEED
            .iter()
            .enumerate()
            .map(|(i, (slug, name, cat, price, old, brand, tag, _organic))| {
                if !brands.contains(brand) {
                    brands.push(brand);
                }
                Product {
                    id: new_id(),
                    slug: slug.to_string(),
                    name: name.to_string(),
                    category: cat.to_string(),
                    brand: brand.to_string(),
                    price: *price,
                    original_price: *old,
                    stock: 50,
                    best_seller: *tag == "Best Selling",
                    just_landed: *tag == "New Arrival",
                    pre_order: *tag == "PRE ORDER",
                    combo_deal: *cat == "combo",
                    featured: *tag == "Best Selling",
                    created_at: now - i as i64,
                    updated_at: now,
                    ..Default::default()
                }
            })
            .collect();
        products.insert_many(docs).await?;
        let brand_docs: Vec<_> = brands
            .iter()
            .enumerate()
            .map(|(i, b)| Brand { id: new_id(), name: b.to_string(), slug: slugify(b), created_at: now - i as i64, ..Default::default() })
            .collect();
        col::<Brand>(BRANDS).insert_many(brand_docs).await?;
        println!("Seeded {} products", PRODUCTS_SEED.len());
    }
    Ok(())
}
