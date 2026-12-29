//! CMS content schema + defaults, shared by storefront, admin and server.
//!
//! The schema lives in code: page -> sections -> fields (EN/BN). Defaults are the
//! strings the storefront always showed, so an empty `site_content` collection
//! renders exactly as before; DB documents only override. The storefront is
//! Bangla-first: it shows the BN value, falling back to EN when BN is blank.

use crate::model::{HeroSlide, HomepageSection, Product, SitePage};
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub struct Field {
    pub key: &'static str,
    pub label_en: &'static str,
    pub label_bn: &'static str,
    /// "text" | "textarea" | "image" | "link"
    pub kind: &'static str,
    pub default_en: &'static str,
    pub default_bn: &'static str,
}

pub struct Section {
    pub key: &'static str,
    pub title_en: &'static str,
    pub title_bn: &'static str,
    pub fields: &'static [Field],
    /// The home hero section also carries repeatable slides.
    pub hero: bool,
}

pub struct Page {
    pub key: &'static str,
    pub title_en: &'static str,
    pub title_bn: &'static str,
    pub sections: &'static [Section],
}

const fn f(key: &'static str, label_en: &'static str, label_bn: &'static str, default_en: &'static str, default_bn: &'static str) -> Field {
    Field { key, label_en, label_bn, kind: "text", default_en, default_bn }
}

/// Solid slide backgrounds staff may pick (literal classes for Tailwind).
pub const SLIDE_BGS: [&str; 6] = ["bg-amber-100", "bg-orange-100", "bg-rose-100", "bg-emerald-100", "bg-sky-100", "bg-lime-100"];

pub static PAGES: &[Page] = &[
    Page {
        key: "global",
        title_en: "Global",
        title_bn: "গ্লোবাল",
        sections: &[
            Section {
                key: "store",
                title_en: "Store info",
                title_bn: "দোকানের তথ্য",
                hero: false,
                fields: &[
                    f("shop_name", "Shop name", "দোকানের নাম", "Amar Bazar", "Amar Bazar"),
                    Field { key: "logo_image", label_en: "Logo image (optional)", label_bn: "লোগো ছবি (ঐচ্ছিক)", kind: "image", default_en: "", default_bn: "" },
                    f("phone", "Phone", "ফোন", "+880 1XXX-XXXXXX", "+880 1XXX-XXXXXX"),
                    f("email", "Email", "ইমেইল", "hello@amarbazar.example", "hello@amarbazar.example"),
                    f("address", "Address", "ঠিকানা", "Dhaka, Bangladesh", "Dhaka, Bangladesh"),
                    Field {
                        key: "footer_about",
                        label_en: "Footer about text",
                        label_bn: "ফুটারের পরিচিতি",
                        kind: "textarea",
                        default_en: "Amar Bazar is an e-commerce platform dedicated to providing safe and reliable food to every home.",
                        default_bn: "Amar Bazar is an e-commerce platform dedicated to providing safe and reliable food to every home.",
                    },
                ],
            },
            Section {
                key: "header",
                title_en: "Header",
                title_bn: "হেডার",
                hero: false,
                fields: &[
                    f("search_placeholder", "Search placeholder", "সার্চ প্লেসহোল্ডার", "Search in...", "Search in..."),
                    f("track_order", "Track Order label", "অর্ডার ট্র্যাক লেবেল", "Track Order", "Track Order"),
                    f("account", "Account label", "অ্যাকাউন্ট লেবেল", "Account", "Account"),
                    f("wishlist", "Wishlist label", "উইশলিস্ট লেবেল", "Wishlist", "Wishlist"),
                    f("cart", "Cart label", "কার্ট লেবেল", "Cart", "Cart"),
                    f("more", "More label", "আরও লেবেল", "More", "More"),
                    f("offer_zone", "Offer Zone label", "অফার জোন লেবেল", "Offer Zone", "Offer Zone"),
                    f("combos", "Combos label", "কম্বো লেবেল", "Combos", "Combos"),
                    f("certified", "Certified label", "সার্টিফাইড লেবেল", "Certified", "Certified"),
                    f("no_results", "No results text", "পণ্য না পাওয়ার লেখা", "No products found.", "কোনো পণ্য পাওয়া যায়নি।"),
                ],
            },
            Section {
                key: "footer",
                title_en: "Footer headings",
                title_bn: "ফুটার শিরোনাম",
                hero: false,
                fields: &[
                    f("col_information", "Information heading", "তথ্য শিরোনাম", "Information", "Information"),
                    f("col_shop_by", "Shop By heading", "কিনুন শিরোনাম", "Shop By", "Shop By"),
                    f("col_support", "Support heading", "সাপোর্ট শিরোনাম", "Support", "Support"),
                    f("col_policy", "Consumer Policy heading", "নীতিমালা শিরোনাম", "Consumer Policy", "Consumer Policy"),
                ],
            },
            Section {
                key: "seo",
                title_en: "SEO",
                title_bn: "এসইও",
                hero: false,
                fields: &[
                    f("title", "Site title", "সাইটের টাইটেল", "Amar Bazar — নিরাপদ খাবারের ঠিকানা", "Amar Bazar — নিরাপদ খাবারের ঠিকানা"),
                    Field {
                        key: "description",
                        label_en: "Meta description",
                        label_bn: "মেটা বিবরণ",
                        kind: "textarea",
                        default_en: "Amar Bazar is an e-commerce platform dedicated to providing safe and reliable food to every home.",
                        default_bn: "Amar Bazar is an e-commerce platform dedicated to providing safe and reliable food to every home.",
                    },
                ],
            },
        ],
    },
    Page {
        key: "home",
        title_en: "Home",
        title_bn: "হোম",
        sections: &[Section {
            key: "hero",
            title_en: "Hero slides + side banner",
            title_bn: "হিরো স্লাইড + পাশের ব্যানার",
            hero: true,
            fields: &[
                f("shop_now", "Slide button label", "স্লাইড বোতামের লেখা", "Shop now", "এখনই কিনুন"),
                f("side_title", "Side banner title", "পাশের ব্যানারের শিরোনাম", "Jhola, granular or patali", "ঝোলা, দানাদার অথবা পাটালি"),
                f("side_sub", "Side banner subtitle", "পাশের ব্যানারের উপশিরোনাম", "The best date jaggery of winter", "শীতের সেরা খেজুর গুড়"),
                f("side_cta", "Side banner button", "পাশের ব্যানারের বোতাম", "Pre-order now", "প্রি-অর্ডার করুন এখনি"),
                Field { key: "side_link", label_en: "Side banner link", label_bn: "পাশের ব্যানারের লিংক", kind: "link", default_en: "/category/gurr", default_bn: "/category/gurr" },
            ],
        }],
    },
    Page {
        key: "shop",
        title_en: "Shop labels",
        title_bn: "শপ লেবেল",
        sections: &[Section {
            key: "labels",
            title_en: "Buttons, cart & checkout",
            title_bn: "বোতাম, কার্ট ও চেকআউট",
            hero: false,
            fields: &[
                f("add_to_cart", "Add to cart", "কার্টে যোগ করুন", "Add To Cart", "Add To Cart"),
                f("buy_now", "Buy now", "এখনই কিনুন", "Buy now", "Buy now"),
                f("out_of_stock", "Out of stock", "স্টক শেষ", "Out of Stock", "Out of Stock"),
                f("see_all", "See all", "সব দেখুন", "SEE ALL", "SEE ALL"),
                f("view_all_combos", "View all combos", "সব কম্বো দেখুন", "View All Combos →", "View All Combos →"),
                f("combo_offer", "Combo offer badge", "কম্বো অফার ব্যাজ", "Combo Offer", "Combo Offer"),
                f("quantity", "Quantity label", "পরিমাণ লেবেল", "Quantity:", "Quantity:"),
                f("whatsapp_order", "WhatsApp order button", "হোয়াটসঅ্যাপ অর্ডার বোতাম", "Order On WhatsApp", "Order On WhatsApp"),
                f("call_order", "Call for order button", "কল অর্ডার বোতাম", "Call For Order", "Call For Order"),
                f("related_products", "Related products heading", "সম্পর্কিত পণ্য শিরোনাম", "Related Products", "Related Products"),
                f("more_products", "More products link", "আরও পণ্য লিংক", "More Products", "More Products"),
                f("cart_title", "Cart drawer title", "কার্টের শিরোনাম", "Shopping Cart", "Shopping Cart"),
                f("empty_cart", "Empty cart text", "খালি কার্টের লেখা", "Your cart is empty", "আপনার কার্ট খালি"),
                f("items_label", "Items label (floating cart)", "আইটেম লেবেল", "Items", "Items"),
                f("subtotal", "Subtotal", "সাবটোটাল", "Subtotal", "Subtotal"),
                f("checkout_btn", "Checkout button", "চেকআউট বোতাম", "Checkout", "Checkout"),
                f("checkout_heading", "Checkout form heading", "চেকআউট ফর্মের শিরোনাম", "Give your details to order", "অর্ডার করতে নিচের তথ্যগুলো দিন"),
                f("order_summary", "Order summary heading", "অর্ডার সামারি শিরোনাম", "Order Summary", "Order Summary"),
                f("delivery", "Delivery charge label", "ডেলিভারি লেবেল", "Delivery", "Delivery"),
                f("discount", "Discount label", "ছাড় লেবেল", "Discount", "Discount"),
                f("total", "Total label", "মোট লেবেল", "Total", "Total"),
                f("cash_on_delivery", "Cash on delivery text", "ক্যাশ অন ডেলিভারি লেখা", "Cash on Delivery", "Cash on Delivery"),
                f("confirm_order", "Confirm order button", "অর্ডার কনফার্ম বোতাম", "Confirm order", "অর্ডার কনফার্ম করুন"),
                f("name_label", "Name label", "নামের লেবেল", "Your name *", "আপনার নাম *"),
                f("phone_label", "Phone label", "মোবাইলের লেবেল", "Mobile number *", "মোবাইল নম্বর *"),
                f("address_label", "Address label", "ঠিকানার লেবেল", "Full address *", "সম্পূর্ণ ঠিকানা *"),
                f("district_label", "District label", "জেলার লেবেল", "District * (Dhaka ৳70, outside ৳130)", "জেলা * (ঢাকা ৳70, বাইরে ৳130)"),
                f("thana_label", "Thana label", "থানার লেবেল", "Thana / area", "থানা / এলাকা"),
                f("email_label", "Email label", "ইমেইল লেবেল", "Email (optional)", "ইমেইল (ঐচ্ছিক)"),
                f("coupon_label", "Coupon label", "কুপন লেবেল", "Coupon code", "কুপন কোড"),
                f("note_label", "Note label", "নোট লেবেল", "Note (optional)", "নোট (ঐচ্ছিক)"),
                f("order_success", "Order success heading", "অর্ডার সফল শিরোনাম", "Order placed!", "অর্ডার সফল হয়েছে!"),
                f("continue_shopping", "Continue shopping", "কেনাকাটা চালিয়ে যান", "Continue Shopping", "Continue Shopping"),
            ],
        }],
    },
];

pub fn page_schema(key: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.key == key)
}

pub fn section_schema(page: &str, section: &str) -> Option<&'static Section> {
    page_schema(page)?.sections.iter().find(|s| s.key == section)
}

/// The slides the home hero always showed.
pub fn default_slides() -> Vec<HeroSlide> {
    vec![
        HeroSlide {
            title_en: "Pure mustard oil".into(),
            title_bn: "খাঁটি সরিষার তেল".into(),
            subtitle_en: "100 taka off on 5 litres".into(),
            subtitle_bn: "৫ লিটারে ১০০ টাকা ছাড়".into(),
            link: "/category/offer".into(),
            word: "তেল".into(),
            bg: "bg-amber-100".into(),
            ..Default::default()
        },
        HeroSlide {
            title_en: "Pure Sundarban honey".into(),
            title_bn: "সুন্দরবনের খাঁটি মধু".into(),
            subtitle_en: "100 taka off on 1 kg".into(),
            subtitle_bn: "১ কেজিতে ১০০ টাকা ছাড়".into(),
            link: "/category/offer".into(),
            word: "মধু".into(),
            bg: "bg-orange-100".into(),
            ..Default::default()
        },
        HeroSlide {
            title_en: "Premium Ajwa dates".into(),
            title_bn: "প্রিমিয়াম আজওয়া খেজুর".into(),
            subtitle_en: "Limited-time offer".into(),
            subtitle_bn: "সীমিত সময়ের অফার".into(),
            link: "/category/offer".into(),
            word: "খেজুর".into(),
            bg: "bg-rose-100".into(),
            ..Default::default()
        },
    ]
}

/// Merged content served to the storefront: every schema field (defaults +
/// overrides) keyed `page.section.field_en|bn`, plus the hero slides.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SiteContent {
    pub values: BTreeMap<String, String>,
    pub slides: Vec<HeroSlide>,
}

impl Default for SiteContent {
    fn default() -> Self {
        Self::defaults()
    }
}

impl SiteContent {
    pub fn defaults() -> Self {
        let mut values = BTreeMap::new();
        for page in PAGES {
            for section in page.sections {
                for field in section.fields {
                    values.insert(format!("{}.{}.{}_en", page.key, section.key, field.key), field.default_en.to_string());
                    values.insert(format!("{}.{}.{}_bn", page.key, section.key, field.key), field.default_bn.to_string());
                }
            }
        }
        Self { values, slides: default_slides() }
    }

    /// Storefront value for `page.section.field`: BN first, then EN, then the
    /// schema default (so a partial/failed load still renders the original text).
    pub fn get(&self, key: &str) -> String {
        for suffix in ["_bn", "_en"] {
            if let Some(v) = self.values.get(&format!("{key}{suffix}")) {
                if !v.trim().is_empty() {
                    return v.clone();
                }
            }
        }
        let mut parts = key.split('.');
        if let (Some(p), Some(s), Some(fl)) = (parts.next(), parts.next(), parts.next()) {
            if let Some(field) = section_schema(p, s).and_then(|sec| sec.fields.iter().find(|x| x.key == fl)) {
                return if field.default_bn.is_empty() { field.default_en } else { field.default_bn }.to_string();
            }
        }
        String::new()
    }
}

/// Storefront content context, loaded once like the catalog. Reads fall back to
/// schema defaults until (or unless) the server answer arrives.
#[derive(Clone, Copy)]
pub struct Content {
    pub res: Resource<Result<SiteContent, ServerFnError>>,
}

impl Content {
    pub fn load() -> Self {
        Self { res: Resource::new(|| (), |_| crate::api::cms::get_site_content()) }
    }
    pub fn get(&self, key: &str) -> String {
        match self.res.get() {
            Some(Ok(c)) => c.get(key),
            _ => {
                static DEFAULTS: std::sync::OnceLock<SiteContent> = std::sync::OnceLock::new();
                DEFAULTS.get_or_init(SiteContent::defaults).get(key)
            }
        }
    }
    pub fn slides(&self) -> Vec<HeroSlide> {
        match self.res.get() {
            Some(Ok(c)) if !c.slides.is_empty() => c.slides,
            _ => default_slides(),
        }
    }
}

pub fn use_content() -> Content {
    expect_context::<Content>()
}

// ---------- admin DTOs ----------

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CmsSectionInfo {
    pub key: String,
    pub title_en: String,
    pub title_bn: String,
    pub customized: bool,
    pub updated_by: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CmsPageInfo {
    pub key: String,
    pub title_en: String,
    pub title_bn: String,
    pub section_count: i64,
    pub customized_count: i64,
    pub sections: Vec<CmsSectionInfo>,
}

/// One section as the editor sees it: merged field values (`<field>_en|bn`) + slides.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SectionContent {
    pub fields: BTreeMap<String, String>,
    pub slides: Vec<HeroSlide>,
    pub customized: bool,
}

// ---------- homepage sections: defaults + resolution ----------

fn builtin(key: &str, title: &str, kind: &str, ref_slug: &str, layout: &str, enabled: bool, sort: i64) -> HomepageSection {
    HomepageSection {
        key: key.into(),
        title_en: title.into(),
        title_bn: title.into(),
        kind: kind.into(),
        ref_slug: ref_slug.into(),
        layout: layout.into(),
        enabled,
        sort,
        builtin: true,
        ..Default::default()
    }
}

/// The home layout as it always was. Featured / just-landed are seeded disabled
/// (they were never rows before) so staff can switch them on without adding them.
pub fn default_homepage_sections() -> Vec<HomepageSection> {
    vec![
        builtin("categories", "Featured Categories", "categories", "", "row", true, 10),
        builtin("featured", "Featured Products", "collection", "featured", "row", false, 20),
        builtin("best-sellers", "Top Selling Products", "collection", "best_seller", "big", true, 30),
        builtin("brands", "Our Brands", "brands", "", "grid", true, 40),
        builtin("honey", "All Natural Honey", "category", "honey", "row", true, 50),
        builtin("combos", "Exclusive Combo Deals", "combos", "", "row", true, 60),
        builtin("dates", "Premium Dates", "category", "dates", "row", true, 70),
        builtin("cooking-essentials", "Cooking Essentials", "category", "oil,spices", "row", true, 80),
        builtin("organic-certified", "Organic Certified", "category", "certified", "row", true, 90),
        builtin("just-landed", "Just Landed", "collection", "just_landed", "row", false, 100),
        builtin("just-for-you", "Just For You", "collection", "all", "grid", true, 110),
    ]
}

fn category_match(p: &Product, slug: &str) -> bool {
    match slug {
        "all" => true,
        "offer" => p.original_price > p.price,
        "organic" | "certified" => p.name.to_lowercase().contains("organic"),
        "combo" => p.combo_deal || p.category == "combo",
        s => p.category == s,
    }
}

/// Product ids a section shows: curated ids (existing ones, in staff order) when
/// set, otherwise automatic from kind + ref over the active catalog order.
/// Categories/brands/combos rows resolve to no products (rendered specially).
pub fn resolve_section_ids(section: &HomepageSection, products: &[Product]) -> Vec<String> {
    if !section.product_ids.is_empty() {
        return section
            .product_ids
            .iter()
            .filter(|id| products.iter().any(|p| &p.id == *id))
            .cloned()
            .collect();
    }
    let picked: Vec<&Product> = match section.kind.as_str() {
        "collection" => products
            .iter()
            .filter(|p| match section.ref_slug.as_str() {
                "featured" => p.featured,
                "best_seller" => p.best_seller,
                "just_landed" => p.just_landed,
                "combo_deal" => p.combo_deal,
                _ => true, // "all" and anything unknown shows everything
            })
            .collect(),
        "category" => {
            let refs: Vec<&str> = section.ref_slug.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
            // Ref order wins (oil before spices), catalog order inside each ref.
            let mut out: Vec<&Product> = vec![];
            for r in refs {
                let fresh: Vec<&Product> =
                    products.iter().filter(|p| category_match(p, r) && !out.iter().any(|o| o.id == p.id)).collect();
                out.extend(fresh);
            }
            out
        }
        "brand" => products.iter().filter(|p| crate::rules::slugify(&p.brand) == section.ref_slug).collect(),
        _ => vec![],
    };
    picked.into_iter().map(|p| p.id.clone()).collect()
}

// ---------- info pages: defaults ----------

fn info(slug: &str, title_en: &str, title_bn: &str, body_en: &str, body_bn: &str) -> SitePage {
    SitePage {
        slug: slug.into(),
        title_en: title_en.into(),
        title_bn: title_bn.into(),
        body_en: body_en.into(),
        body_bn: body_bn.into(),
        published: true,
        ..Default::default()
    }
}

/// Seeded on first load when `site_pages` is empty; staff edits take over after.
pub fn default_site_pages() -> Vec<SitePage> {
    vec![
        info(
            "about",
            "About Us",
            "আমাদের সম্পর্কে",
            "## Safe food for every home\nAmar Bazar is an e-commerce platform dedicated to providing **safe and reliable food** to every home in Bangladesh.\n\nWe source honey, mustard oil, dates, jaggery and spices directly from trusted producers and pack them in small batches, so they keep their natural taste, aroma and purity.\n\n- No added preservatives or colours\n- Cash on delivery across Bangladesh\n- Easy ordering by phone or WhatsApp",
            "## প্রতিটি ঘরে নিরাপদ খাবার\nAmar Bazar বাংলাদেশের প্রতিটি ঘরে **নিরাপদ ও নির্ভরযোগ্য খাবার** পৌঁছে দিতে কাজ করে।\n\nআমরা মধু, সরিষার তেল, খেজুর, গুড় ও মসলা বিশ্বস্ত উৎপাদকদের কাছ থেকে সরাসরি সংগ্রহ করে ছোট ব্যাচে প্যাক করি, যাতে স্বাভাবিক স্বাদ, ঘ্রাণ ও বিশুদ্ধতা বজায় থাকে।\n\n- কোনো প্রিজারভেটিভ বা রং মেশানো হয় না\n- সারা দেশে ক্যাশ অন ডেলিভারি\n- ফোন বা হোয়াটসঅ্যাপে সহজে অর্ডার",
        ),
        info(
            "faq",
            "Frequently Asked Questions",
            "সাধারণ জিজ্ঞাসা",
            "## How do I order?\nPick a product, add it to the cart and check out with your name, mobile number and address. See [How to Order](/how-to-order).\n\n## Do you offer cash on delivery?\nYes. Pay when the parcel reaches you. See [Payment Policy](/payment-policy).\n\n## How long does delivery take?\nInside Dhaka usually 1-2 days, outside Dhaka 2-4 days. See [Shipping](/shipping).\n\n## Can I return a product?\nYes, damaged or wrong items can be returned. See [Refund Policy](/refund).",
            "## কীভাবে অর্ডার করব?\nপণ্য বেছে কার্টে যোগ করে নাম, মোবাইল নম্বর ও ঠিকানা দিয়ে চেকআউট করুন। দেখুন [কীভাবে অর্ডার করবেন](/how-to-order)।\n\n## ক্যাশ অন ডেলিভারি আছে কি?\nহ্যাঁ। পণ্য হাতে পেয়ে টাকা পরিশোধ করুন। দেখুন [পেমেন্ট নীতি](/payment-policy)।\n\n## ডেলিভারি পেতে কতদিন লাগে?\nঢাকার ভিতরে সাধারণত ১-২ দিন, ঢাকার বাইরে ২-৪ দিন। দেখুন [ডেলিভারি](/shipping)।\n\n## পণ্য ফেরত দেওয়া যাবে কি?\nহ্যাঁ, ক্ষতিগ্রস্ত বা ভুল পণ্য ফেরত দেওয়া যায়। দেখুন [রিফান্ড নীতি](/refund)।",
        ),
        info(
            "privacy",
            "Privacy Policy",
            "গোপনীয়তা নীতি",
            "## What we collect\nWe collect only what an order needs: your name, mobile number, address and email if you give one.\n\n## How we use it\n- To confirm and deliver your order\n- To contact you about delivery\n- Never sold to third parties\n\n## Your rights\nMessage us any time to see or delete the information we hold about you.",
            "## আমরা যা সংগ্রহ করি\nঅর্ডারের জন্য যা দরকার শুধু তাই সংগ্রহ করি: আপনার নাম, মোবাইল নম্বর, ঠিকানা এবং দিলে ইমেইল।\n\n## কীভাবে ব্যবহার করি\n- অর্ডার নিশ্চিত ও ডেলিভারি করতে\n- ডেলিভারি সম্পর্কে যোগাযোগ করতে\n- তৃতীয় পক্ষের কাছে কখনো বিক্রি করা হয় না\n\n## আপনার অধিকার\nআপনার তথ্য দেখতে বা মুছতে যেকোনো সময় আমাদের মেসেজ করুন।",
        ),
        info(
            "terms",
            "Terms & Conditions",
            "শর্তাবলি",
            "## Ordering\nPlacing an order is an offer to buy. We confirm every order by phone before dispatch; unconfirmed orders may be cancelled.\n\n## Prices\nPrices are in Bangladeshi taka and include VAT where applicable. Delivery charge is shown at checkout.\n\n## Product information\nWe try to keep photos and descriptions accurate. Natural products may vary slightly in colour and taste between batches.",
            "## অর্ডার\nঅর্ডার করা মানে কেনার প্রস্তাব দেওয়া। পাঠানোর আগে আমরা ফোনে প্রতিটি অর্ডার নিশ্চিত করি; নিশ্চিত না হওয়া অর্ডার বাতিল হতে পারে।\n\n## দাম\nদাম বাংলাদেশি টাকায় এবং প্রযোজ্য ক্ষেত্রে ভ্যাটসহ। ডেলিভারি চার্জ চেকআউটে দেখানো হয়।\n\n## পণ্যের তথ্য\nছবি ও বিবরণ সঠিক রাখার চেষ্টা করি। প্রাকৃতিক পণ্যের রং ও স্বাদ ব্যাচভেদে সামান্য ভিন্ন হতে পারে।",
        ),
        info(
            "refund",
            "Refund Policy",
            "রিফান্ড নীতি",
            "## Happy return\nIf a product arrives damaged, spoiled or different from what you ordered, tell us within **3 days** of delivery.\n\n- We replace the item or refund the full amount\n- Refunds go back by the same method you paid with, within 7 working days\n- Opened food items can only be returned when the quality is at fault",
            "## সহজ ফেরত\nপণ্য ক্ষতিগ্রস্ত, নষ্ট বা অর্ডারের থেকে ভিন্ন এলে ডেলিভারির **৩ দিনের** মধ্যে জানান।\n\n- আমরা পণ্য বদলে দিই অথবা পুরো টাকা ফেরত দিই\n- যেভাবে পরিশোধ করেছেন সেভাবেই ৭ কর্মদিবসের মধ্যে রিফান্ড\n- খোলা খাবার শুধু মানের ত্রুটি থাকলেই ফেরতযোগ্য",
        ),
        info(
            "shipping",
            "Shipping & Delivery",
            "ডেলিভারি তথ্য",
            "## Delivery charge\n- Inside Dhaka: **৳70**\n- Outside Dhaka: **৳130**\n\n## Delivery time\nInside Dhaka usually 1-2 days, outside Dhaka 2-4 days after we confirm your order by phone.\n\nPlease keep your mobile reachable on the delivery day so the rider can find you.",
            "## ডেলিভারি চার্জ\n- ঢাকার ভিতরে: **৳70**\n- ঢাকার বাইরে: **৳130**\n\n## ডেলিভারির সময়\nফোনে অর্ডার নিশ্চিত করার পর ঢাকার ভিতরে সাধারণত ১-২ দিন, ঢাকার বাইরে ২-৪ দিন।\n\nডেলিভারির দিন মোবাইলটি চালু রাখুন যাতে রাইডার আপনাকে খুঁজে পান।",
        ),
        info(
            "payment-policy",
            "Payment Policy",
            "পেমেন্ট নীতি",
            "## Cash on delivery\nPay in cash when the parcel reaches you. Please check the parcel in front of the rider.\n\n## Advance payment\nFor some orders we may ask for the delivery charge in advance by mobile banking; our team will tell you on the confirmation call.",
            "## ক্যাশ অন ডেলিভারি\nপণ্য হাতে পেয়ে নগদে পরিশোধ করুন। রাইডারের সামনেই পার্সেলটি যাচাই করে নিন।\n\n## অগ্রিম পরিশোধ\nকিছু অর্ডারে মোবাইল ব্যাংকিংয়ে ডেলিভারি চার্জ অগ্রিম চাইতে পারি; নিশ্চিতকরণ কলে আমাদের টিম জানিয়ে দেবে।",
        ),
        info(
            "how-to-order",
            "How to Order",
            "কীভাবে অর্ডার করবেন",
            "## Order in four steps\n- Find the product and tap **Add To Cart**\n- Open the cart and tap **Checkout**\n- Give your name, mobile number and full address\n- We call to confirm, then deliver to your door\n\nYou can also order by phone or WhatsApp from any product page.",
            "## চার ধাপে অর্ডার\n- পণ্য খুঁজে **Add To Cart** চাপুন\n- কার্ট খুলে **Checkout** চাপুন\n- নাম, মোবাইল নম্বর ও সম্পূর্ণ ঠিকানা দিন\n- আমরা কল করে নিশ্চিত করে বাসায় পৌঁছে দিই\n\nযেকোনো পণ্যের পেজ থেকে ফোন বা হোয়াটসঅ্যাপেও অর্ডার করা যায়।",
        ),
        info(
            "support",
            "Support Center",
            "সাপোর্ট সেন্টার",
            "## We are here to help\nFor order, delivery or product questions, reach us through the [contact page](/contact) or the chat button on this site.\n\n- [Track your order](/track-order)\n- [Frequently asked questions](/faq)\n- [Refund policy](/refund)",
            "## আমরা পাশে আছি\nঅর্ডার, ডেলিভারি বা পণ্য সম্পর্কে যেকোনো প্রশ্নে [যোগাযোগ পেজ](/contact) বা এই সাইটের চ্যাট বোতামে মেসেজ করুন।\n\n- [অর্ডার ট্র্যাক করুন](/track-order)\n- [সাধারণ জিজ্ঞাসা](/faq)\n- [রিফান্ড নীতি](/refund)",
        ),
    ]
}

// ---------- markdown-ish renderer ----------

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn safe_url(url: &str) -> bool {
    (url.starts_with('/') && !url.starts_with("//"))
        || url.starts_with("https://")
        || url.starts_with("http://")
        || url.starts_with("mailto:")
        || url.starts_with("tel:")
}

/// Inline **bold** and [text](url) over already-escaped text.
fn inline(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    loop {
        // Earliest of the two markers wins.
        let bold = rest.find("**");
        let link = rest.find('[');
        match (bold, link) {
            (Some(b), Some(l)) if l < b => {
                if !push_link(&mut out, &mut rest, l) {
                    break;
                }
            }
            (Some(b), _) => {
                let after = &rest[b + 2..];
                match after.find("**") {
                    Some(end) if end > 0 => {
                        out.push_str(&rest[..b]);
                        out.push_str("<strong>");
                        out.push_str(&inline(&after[..end]));
                        out.push_str("</strong>");
                        rest = &after[end + 2..];
                    }
                    _ => {
                        out.push_str(rest);
                        break;
                    }
                }
            }
            (None, Some(l)) => {
                if !push_link(&mut out, &mut rest, l) {
                    break;
                }
            }
            (None, None) => {
                out.push_str(rest);
                break;
            }
        }
    }
    out
}

/// Consumes one [text](url) at byte `at`; false when the rest is not a link
/// (the remainder is then emitted as plain text).
fn push_link(out: &mut String, rest: &mut &str, at: usize) -> bool {
    let s = *rest;
    let parsed = (|| {
        let close = s[at..].find("](")? + at;
        let end = s[close + 2..].find(')')? + close + 2;
        Some((close, end))
    })();
    match parsed {
        Some((close, end)) if close > at + 1 => {
            let text = &s[at + 1..close];
            let url = &s[close + 2..end];
            out.push_str(&s[..at]);
            if safe_url(url) {
                out.push_str(&format!("<a class=\"text-brand underline\" href=\"{url}\">{}</a>", inline(text)));
            } else {
                out.push_str(&inline(text));
            }
            *rest = &s[end + 1..];
            true
        }
        _ => {
            out.push_str(s);
            false
        }
    }
}

/// Hand-rolled markdown-ish: #/##/### headings, - bullets, **bold**, [links](/x),
/// blank-line paragraphs. Input is HTML-escaped first, so staff text can never
/// inject markup.
pub fn render_markdown(body: &str) -> String {
    let mut out = String::new();
    let mut para: Vec<String> = vec![];
    let mut list: Vec<String> = vec![];
    let flush_para = |out: &mut String, para: &mut Vec<String>| {
        if !para.is_empty() {
            out.push_str(&format!("<p class=\"mb-3 leading-7 text-gray-700\">{}</p>", inline(&para.join(" "))));
            para.clear();
        }
    };
    let flush_list = |out: &mut String, list: &mut Vec<String>| {
        if !list.is_empty() {
            out.push_str("<ul class=\"mb-3 list-disc space-y-1 pl-6 leading-7 text-gray-700\">");
            for item in list.drain(..) {
                out.push_str(&format!("<li>{}</li>", inline(&item)));
            }
            out.push_str("</ul>");
        }
    };
    for raw in body.lines() {
        let line = escape(raw.trim());
        if line.is_empty() {
            flush_para(&mut out, &mut para);
            flush_list(&mut out, &mut list);
        } else if let Some(h) = line.strip_prefix("### ") {
            flush_para(&mut out, &mut para);
            flush_list(&mut out, &mut list);
            out.push_str(&format!("<h3 class=\"mb-2 mt-5 font-bold\">{}</h3>", inline(h)));
        } else if let Some(h) = line.strip_prefix("## ") {
            flush_para(&mut out, &mut para);
            flush_list(&mut out, &mut list);
            out.push_str(&format!("<h2 class=\"mb-2 mt-6 text-xl font-bold\">{}</h2>", inline(h)));
        } else if let Some(h) = line.strip_prefix("# ") {
            flush_para(&mut out, &mut para);
            flush_list(&mut out, &mut list);
            out.push_str(&format!("<h2 class=\"mb-2 mt-6 text-2xl font-bold\">{}</h2>", inline(h)));
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            flush_para(&mut out, &mut para);
            list.push(item.to_string());
        } else {
            flush_list(&mut out, &mut list);
            para.push(line);
        }
    }
    flush_para(&mut out, &mut para);
    flush_list(&mut out, &mut list);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(id: &str, cat: &str, brand: &str) -> Product {
        Product { id: id.into(), category: cat.into(), brand: brand.into(), name: id.into(), price: 100, ..Default::default() }
    }

    #[test]
    fn defaults_render_original_strings() {
        let c = SiteContent::defaults();
        assert_eq!(c.get("global.header.track_order"), "Track Order");
        assert_eq!(c.get("global.header.no_results"), "কোনো পণ্য পাওয়া যায়নি।");
        assert_eq!(c.get("home.hero.shop_now"), "এখনই কিনুন");
        assert_eq!(c.get("shop.labels.add_to_cart"), "Add To Cart");
        assert_eq!(c.slides.len(), 3);
        assert_eq!(c.slides[0].title(), "খাঁটি সরিষার তেল");
        // Unknown keys and blank overrides fall back safely.
        assert_eq!(c.get("nope.nope.nope"), "");
        let mut blank = SiteContent::defaults();
        blank.values.insert("global.store.phone_bn".into(), "  ".into());
        blank.values.insert("global.store.phone_en".into(), "".into());
        assert_eq!(blank.get("global.store.phone"), "+880 1XXX-XXXXXX");
    }

    #[test]
    fn markdown_escapes_and_formats() {
        let html = render_markdown("## Title\nHello **bold** and <script>alert(1)</script>\n\n- one\n- [link](/faq)\n- [bad](javascript:alert(1))");
        assert!(html.contains("<h2"));
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("<a class=\"text-brand underline\" href=\"/faq\">link</a>"));
        assert!(!html.contains("javascript:"));
        assert_eq!(html.matches("<li>").count(), 3);
    }

    #[test]
    fn section_resolution_modes() {
        let mut a = product("a", "oil", "Shuddho");
        a.best_seller = true;
        let mut b = product("b", "spices", "Shuddho");
        b.featured = true;
        b.original_price = 150;
        let c = product("c", "honey", "Modhu Ghor");
        let all = vec![a, b, c];
        let sec = |kind: &str, r: &str| HomepageSection { kind: kind.into(), ref_slug: r.into(), ..Default::default() };
        assert_eq!(resolve_section_ids(&sec("collection", "best_seller"), &all), ["a"]);
        assert_eq!(resolve_section_ids(&sec("collection", "all"), &all), ["a", "b", "c"]);
        assert_eq!(resolve_section_ids(&sec("category", "oil,spices"), &all), ["a", "b"]);
        assert_eq!(resolve_section_ids(&sec("category", "offer"), &all), ["b"]);
        assert_eq!(resolve_section_ids(&sec("brand", "modhu-ghor"), &all), ["c"]);
        assert!(resolve_section_ids(&sec("combos", ""), &all).is_empty());
        // Curated order wins and dead ids drop out.
        let curated = HomepageSection { product_ids: vec!["c".into(), "gone".into(), "a".into()], ..sec("category", "oil") };
        assert_eq!(resolve_section_ids(&curated, &all), ["c", "a"]);
    }

    #[test]
    fn seeded_layout_matches_home() {
        let secs = default_homepage_sections();
        let enabled: Vec<&str> = secs.iter().filter(|s| s.enabled).map(|s| s.key.as_str()).collect();
        assert_eq!(enabled, ["categories", "best-sellers", "brands", "honey", "combos", "dates", "cooking-essentials", "organic-certified", "just-for-you"]);
        assert_eq!(default_site_pages().len(), 9);
    }
}
