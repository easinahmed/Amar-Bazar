//! Landing pages shared by server and browser: the 10 template themes, the
//! section-type schema + demo content, and the public /lp/:slug renderer
//! (one shared section renderer; templates are colour/type tokens over it).
//! Solid colours and square corners throughout, like the rest of the shop.

use crate::model::*;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::{use_params_map, use_query_map};
use std::time::Duration;

// ---------- templates ----------

#[derive(Clone, Copy, Debug)]
pub struct Template {
    pub key: &'static str,
    pub name: &'static str,
    pub bg: &'static str,
    pub surface: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub accent: &'static str,
    pub border: &'static str,
    pub font: &'static str,
    /// Extra CSS for headings (transform / letter-spacing / weight feel).
    pub heading: &'static str,
    /// Extra CSS for CTA buttons.
    pub button: &'static str,
    /// Vertical section padding, px.
    pub spacing: i64,
}

const SANS: &str = "'Hind Siliguri','Open Sans',sans-serif";
const SERIF: &str = "Georgia,'Hind Siliguri',serif";
const CONDENSED: &str = "'Arial Narrow','Hind Siliguri',sans-serif";
const MONO: &str = "'Courier New','Hind Siliguri',monospace";

pub const TEMPLATES: [Template; 10] = [
    Template { key: "pop", name: "Pop", bg: "#fff6d8", surface: "#ffffff", text: "#191919", muted: "#5c5540", accent: "#e63946", border: "#191919", font: SANS, heading: "text-transform:uppercase;letter-spacing:-0.01em;font-weight:800", button: "text-transform:uppercase;letter-spacing:0.04em;box-shadow:4px 4px 0 #191919;border:2px solid #191919", spacing: 44 },
    Template { key: "harvest", name: "Harvest", bg: "#faf3e3", surface: "#fffdf6", text: "#3d2c14", muted: "#7a6a4d", accent: "#b5651d", border: "#e3d3ae", font: SERIF, heading: "font-weight:700", button: "letter-spacing:0.02em", spacing: 52 },
    Template { key: "emerald", name: "Emerald", bg: "#06281f", surface: "#0b3d2e", text: "#f2fff8", muted: "#a7c9b8", accent: "#22c55e", border: "#14532d", font: SANS, heading: "font-weight:800", button: "letter-spacing:0.03em", spacing: 48 },
    Template { key: "poster", name: "Poster", bg: "#f4f1ea", surface: "#ffffff", text: "#111111", muted: "#5a564d", accent: "#d90429", border: "#111111", font: CONDENSED, heading: "text-transform:uppercase;letter-spacing:0.02em;font-weight:800", button: "text-transform:uppercase;letter-spacing:0.08em;border:2px solid #111111", spacing: 40 },
    Template { key: "noir", name: "Noir", bg: "#0a0a0a", surface: "#171717", text: "#f5f5f5", muted: "#a3a3a3", accent: "#c9a227", border: "#2e2e2e", font: SERIF, heading: "font-weight:700;letter-spacing:0.01em", button: "text-transform:uppercase;letter-spacing:0.12em", spacing: 56 },
    Template { key: "daylight", name: "Daylight", bg: "#ffffff", surface: "#f3f7ff", text: "#14213d", muted: "#5b6b8c", accent: "#2563eb", border: "#dbe5f5", font: SANS, heading: "font-weight:800", button: "letter-spacing:0.02em", spacing: 48 },
    Template { key: "electric", name: "Electric", bg: "#070b24", surface: "#101736", text: "#eef2ff", muted: "#9aa7d4", accent: "#00b8d9", border: "#232c5c", font: MONO, heading: "text-transform:uppercase;font-weight:700;letter-spacing:0.03em", button: "text-transform:uppercase;letter-spacing:0.06em", spacing: 44 },
    Template { key: "festive", name: "Festive", bg: "#4a0e18", surface: "#5e1420", text: "#fff7e6", muted: "#e8c9a8", accent: "#ffb703", border: "#7a2434", font: SANS, heading: "font-weight:800", button: "letter-spacing:0.03em", spacing: 48 },
    Template { key: "cinema", name: "Cinema", bg: "#111111", surface: "#1e1e1e", text: "#fafafa", muted: "#b5b5b5", accent: "#e50914", border: "#333333", font: CONDENSED, heading: "text-transform:uppercase;letter-spacing:0.04em;font-weight:800", button: "text-transform:uppercase;letter-spacing:0.1em", spacing: 52 },
    Template { key: "organic", name: "Organic", bg: "#f3f7ec", surface: "#ffffff", text: "#24351c", muted: "#66785c", accent: "#4c956c", border: "#d5e4c3", font: SERIF, heading: "font-weight:700", button: "letter-spacing:0.02em", spacing: 52 },
];

pub fn template(key: &str) -> &'static Template {
    TEMPLATES.iter().find(|t| t.key == key).unwrap_or(&TEMPLATES[0])
}

pub fn valid_hex(s: &str) -> bool {
    let h = s.trim().strip_prefix('#').unwrap_or("");
    h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// Page accent wins over the template accent when it is a real hex colour.
pub fn accent_of(page: &LandingPage) -> String {
    if valid_hex(&page.accent_colour) {
        page.accent_colour.trim().to_lowercase()
    } else {
        template(&page.template).accent.to_string()
    }
}

/// Black or white text on top of `hex`, by perceived luminance.
pub fn on_accent(hex: &str) -> &'static str {
    let h = hex.trim().strip_prefix('#').unwrap_or("000000");
    let part = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("0"), 16).unwrap_or(0) as f64;
    let lum = 0.299 * part(0) + 0.587 * part(2) + 0.114 * part(4);
    if lum > 150.0 { "#111111" } else { "#ffffff" }
}

// ---------- section schema ----------

/// (key, English label, Bangla label) for every builder section type.
pub const SECTION_TYPES: [(&str, &str, &str); 26] = [
    ("topbar", "Top bar", "টপ বার"),
    ("header", "Header", "হেডার"),
    ("hero", "Hero", "হিরো"),
    ("countdown", "Countdown", "কাউন্টডাউন"),
    ("trust", "Trust row", "আস্থার সারি"),
    ("features", "Feature cards", "ফিচার কার্ড"),
    ("problems", "Problems / solutions", "সমস্যা / সমাধান"),
    ("specifications", "Specifications", "স্পেসিফিকেশন"),
    ("steps", "3 steps", "৩ ধাপ"),
    ("packages", "Packages", "প্যাকেজ"),
    ("product_card", "Product card", "পণ্যের কার্ড"),
    ("collection", "Collection", "কালেকশন"),
    ("numbers", "Numbers", "সংখ্যায়"),
    ("reviews", "Reviews", "রিভিউ"),
    ("video", "Video", "ভিডিও"),
    ("gallery", "Gallery", "গ্যালারি"),
    ("comparison", "Comparison", "তুলনা"),
    ("photo_story", "Photo story", "ছবির গল্প"),
    ("price", "Price", "দাম"),
    ("note", "Note", "নোট"),
    ("faq", "FAQ", "সাধারণ প্রশ্ন"),
    ("size_guide", "Size guide", "সাইজ গাইড"),
    ("contact", "Contact bar", "যোগাযোগ"),
    ("closing", "Closing banner", "শেষ ব্যানার"),
    ("order_form", "Order form", "অর্ডার ফর্ম"),
    // The plan says "24 section types" but lists 26; all of them are here.
    ("footer", "Footer", "ফুটার"),
];

pub fn section_label(kind: &str, bn: bool) -> &'static str {
    SECTION_TYPES.iter().find(|(k, _, _)| *k == kind).map(|(_, en, b)| if bn { *b } else { *en }).unwrap_or("Section")
}

pub fn is_section_kind(kind: &str) -> bool {
    SECTION_TYPES.iter().any(|(k, _, _)| *k == kind)
}

#[derive(Clone, Copy)]
pub struct SectionField {
    pub key: &'static str,
    pub en: &'static str,
    pub bn: &'static str,
    pub area: bool,
}

const fn f(key: &'static str, en: &'static str, bn: &'static str) -> SectionField {
    SectionField { key, en, bn, area: false }
}
const fn fa(key: &'static str, en: &'static str, bn: &'static str) -> SectionField {
    SectionField { key, en, bn, area: true }
}
const TITLE: SectionField = f("title", "Title", "শিরোনাম");
const SUBTITLE: SectionField = f("subtitle", "Subtitle", "উপ-শিরোনাম");
const BODY: SectionField = fa("body", "Text", "লেখা");
const ITEMS: SectionField = fa("items", "Rows (one per line: Title | Text)", "সারি (প্রতি লাইনে: শিরোনাম | লেখা)");
const IMAGE: SectionField = f("image", "Image URL", "ছবির লিংক");
const BUTTON: SectionField = f("button_text", "Button text", "বোতামের লেখা");
const NOTE: SectionField = fa("note", "Note", "নোট");
const VIDEO: SectionField = f("video_url", "Video link (YouTube/Facebook)", "ভিডিও লিংক (YouTube/Facebook)");

/// Editable fields per section type; the admin builder renders exactly these.
pub fn section_fields(kind: &str) -> &'static [SectionField] {
    match kind {
        "topbar" => &[TITLE, NOTE],
        "header" => &[TITLE, BUTTON],
        "hero" => &[TITLE, SUBTITLE, BODY, BUTTON, IMAGE],
        "countdown" => &[TITLE, SUBTITLE],
        "trust" | "features" | "problems" | "steps" | "numbers" | "reviews" | "faq" | "photo_story" => {
            &[TITLE, SUBTITLE, ITEMS]
        }
        "specifications" | "size_guide" | "comparison" => &[TITLE, ITEMS, NOTE],
        "packages" | "product_card" | "collection" | "price" => &[TITLE, SUBTITLE, NOTE],
        "video" => &[TITLE, SUBTITLE, VIDEO],
        "gallery" => &[TITLE, SUBTITLE],
        "note" => &[TITLE, BODY],
        "contact" => &[TITLE, SUBTITLE],
        "closing" => &[TITLE, SUBTITLE, BUTTON],
        "order_form" => &[TITLE, SUBTITLE, NOTE],
        "footer" => &[TITLE, BODY, NOTE],
        _ => &[TITLE, BODY],
    }
}

/// Sections a new page starts with, top to bottom.
pub fn default_sections() -> Vec<LandingSection> {
    ["topbar", "header", "hero", "countdown", "trust", "features", "packages", "reviews", "faq", "order_form", "footer"]
        .iter()
        .map(|k| LandingSection::new(k))
        .collect()
}

/// Demo copy shown while a field is empty (and demo content is on), so a fresh
/// page already looks like a real ad page. Bangla, like the audience.
fn demo_field(kind: &str, key: &str, page: &LandingPage) -> String {
    let product = page.products.first().map(|p| p.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("আমাদের পণ্য");
    let s = match (kind, key) {
        ("topbar", "title") => "সারা দেশে ক্যাশ অন ডেলিভারি — পণ্য হাতে পেয়ে মূল্য পরিশোধ করুন",
        ("topbar", "note") => "",
        ("header", "title") => "Amar Bazar",
        ("hero", "title") => return page.headline().to_string(),
        ("hero", "subtitle") => return page.subheadline().to_string(),
        ("hero", "body") => "অরিজিনাল পণ্য, সেরা দামে। অর্ডার করুন আজই, ডেলিভারি পান সারা বাংলাদেশে।",
        ("countdown", "title") => "অফার শেষ হতে বাকি",
        ("countdown", "subtitle") => "সময় শেষ হওয়ার আগেই অর্ডার করুন",
        ("trust", "title") => "",
        ("features", "title") => "কেন এই পণ্যটি নেবেন?",
        ("problems", "title") => "যে সমস্যাগুলো দূর হবে",
        ("specifications", "title") => "বিস্তারিত তথ্য",
        ("steps", "title") => "অর্ডার করা খুবই সহজ",
        ("packages", "title") => "আপনার প্যাকেজ বেছে নিন",
        ("packages", "subtitle") => "বেশি নিলে বেশি সাশ্রয়",
        ("product_card", "title") => return product.to_string(),
        ("collection", "title") => "আমাদের কালেকশন",
        ("numbers", "title") => "সংখ্যায় আমরা",
        ("reviews", "title") => "ক্রেতারা যা বলছেন",
        ("video", "title") => "ভিডিওতে দেখুন",
        ("gallery", "title") => "ছবিতে দেখুন",
        ("comparison", "title") => "অন্যদের চেয়ে কেন ভালো?",
        ("photo_story", "title") => "কাছ থেকে দেখুন",
        ("price", "title") => "আজকের অফার প্রাইস",
        ("note", "title") => "নোট",
        ("note", "body") => "ডেলিভারি চার্জ এলাকা অনুযায়ী যোগ হবে। পণ্য হাতে পেয়ে চেক করে তারপর টাকা দিন।",
        ("faq", "title") => "সাধারণ প্রশ্ন",
        ("size_guide", "title") => "সাইজ গাইড",
        ("contact", "title") => "কথা বলতে চান?",
        ("contact", "subtitle") => "কল বা মেসেজ করুন, আমরা আছি সকাল ৯টা — রাত ১০টা",
        ("closing", "title") => "দেরি না করে এখনই অর্ডার করুন",
        ("closing", "subtitle") => "স্টক সীমিত — অফার শেষ হওয়ার আগেই নিশ্চিত করুন",
        ("order_form", "title") => "অর্ডার করতে ফর্মটি পূরণ করুন",
        ("order_form", "subtitle") => "নাম, মোবাইল নম্বর আর ঠিকানা দিন — আমরাই কল করে নিশ্চিত করব",
        ("footer", "title") => "Amar Bazar",
        ("footer", "body") => "সারা বাংলাদেশে ক্যাশ অন ডেলিভারি।",
        (_, "button_text") => return page.button_text().to_string(),
        _ => "",
    };
    s.to_string()
}

fn demo_items(kind: &str) -> &'static str {
    match kind {
        "trust" => "ক্যাশ অন ডেলিভারি | পণ্য হাতে পেয়ে টাকা দিন\nসারা দেশে ডেলিভারি | ৬৪ জেলায় হোম ডেলিভারি\nসহজ রিটার্ন | সমস্যা হলে বদলে নিন\nঅরিজিনাল পণ্য | চেক করে নেওয়ার সুযোগ",
        "features" => "প্রিমিয়াম কোয়ালিটি | যত্নে বাছাই করা সেরা মানের পণ্য\nদীর্ঘদিন টেকসই | রোজকার ব্যবহারেও মান অটুট\nসেরা দাম | সরাসরি আমাদের কাছ থেকে, মাঝখানে কেউ নেই",
        "problems" => "নিম্নমানের পণ্যে ঠকছেন? | আমরা দিচ্ছি যাচাই করা অরিজিনাল পণ্য\nদাম বেশি মনে হচ্ছে? | আজকের অফারে সবচেয়ে কম দাম\nডেলিভারি নিয়ে চিন্তা? | ক্যাশ অন ডেলিভারি, আগে পণ্য পরে টাকা",
        "specifications" => "ব্র্যান্ড | Amar Bazar\nউপাদান | প্রিমিয়াম কোয়ালিটি\nওয়ারেন্টি | চেক করে নেওয়ার সুযোগ\nডেলিভারি | সারা বাংলাদেশ",
        "steps" => "ফর্ম পূরণ করুন | নাম, নম্বর আর ঠিকানা দিন\nকল পাবেন | আমরা কল করে অর্ডার নিশ্চিত করব\nপণ্য হাতে পান | ডেলিভারি ম্যানকে টাকা দিন",
        "numbers" => "১০,০০০+ | সন্তুষ্ট ক্রেতা\n৬৪ | জেলায় ডেলিভারি\n৪.৮/৫ | গড় রেটিং",
        "reviews" => "রহিম উদ্দিন, ঢাকা | পণ্যের মান সত্যিই ভালো, ডেলিভারিও পেয়েছি দুই দিনে। | 5\nফাতেমা বেগম, চট্টগ্রাম | দাম অনুযায়ী সেরা। আবার অর্ডার করব ইনশাআল্লাহ। | 5\nকরিম হোসেন, খুলনা | ক্যাশ অন ডেলিভারি থাকায় নিশ্চিন্তে অর্ডার করেছি। | 4",
        "comparison" => "দাম | অফার প্রাইস | বেশি\nক্যাশ অন ডেলিভারি | আছে | নেই\nরিটার্ন | সহজ | ঝামেলা",
        "photo_story" => "কাছ থেকে মান | প্রতিটি পণ্য পাঠানোর আগে চেক করা হয়\nপ্যাকেজিং | যত্নে প্যাক করা, পথে নষ্ট হওয়ার ভয় নেই",
        "faq" => "ডেলিভারি পেতে কতদিন লাগবে? | ঢাকায় ১-২ দিন, ঢাকার বাইরে ২-৪ দিন।\nটাকা কখন দেব? | পণ্য হাতে পেয়ে ডেলিভারি ম্যানকে দিলেই হবে।\nপণ্যে সমস্যা হলে? | ডেলিভারি ম্যানের সামনে চেক করে ফেরত দিতে পারবেন।",
        "size_guide" => "S | বুক ৩৮ ইঞ্চি\nM | বুক ৪০ ইঞ্চি\nL | বুক ৪২ ইঞ্চি\nXL | বুক ৪৪ ইঞ্চি",
        _ => "",
    }
}

fn demo_on(page: &LandingPage, section: &LandingSection) -> bool {
    page.demo_content && section.get("demo") != "0"
}

/// A section field's display value: the typed value, else demo copy when on.
pub fn field(page: &LandingPage, section: &LandingSection, key: &str) -> String {
    let v = section.get(key).trim();
    if !v.is_empty() {
        return v.to_string();
    }
    if key == "items" {
        return if demo_on(page, section) { demo_items(&section.kind).to_string() } else { String::new() };
    }
    if demo_on(page, section) {
        demo_field(&section.kind, key, page)
    } else {
        String::new()
    }
}

/// "Title | Text | extra" lines as rows of trimmed cells.
pub fn item_rows(page: &LandingPage, section: &LandingSection) -> Vec<Vec<String>> {
    field(page, section, "items")
        .lines()
        .map(|l| l.split('|').map(|c| c.trim().to_string()).collect::<Vec<_>>())
        .filter(|r| r.iter().any(|c| !c.is_empty()))
        .collect()
}

pub fn product_key(p: &LandingProduct) -> String {
    format!("{}|{}", p.product_id, p.variant_id)
}

/// wa.me link from a typed number (01... becomes 8801...).
pub fn whatsapp_link(number: &str) -> String {
    let d = crate::rules::phone_key(number);
    if d.len() == 11 {
        format!("https://wa.me/88{d}")
    } else {
        let digits: String = number.chars().filter(char::is_ascii_digit).collect();
        format!("https://wa.me/{digits}")
    }
}

pub fn messenger_link(value: &str) -> String {
    let v = value.trim();
    if v.starts_with("http://") || v.starts_with("https://") {
        v.to_string()
    } else {
        format!("https://m.me/{}", v.trim_start_matches('@'))
    }
}

/// YouTube/Facebook embed URL for a typed video link; "" when not embeddable.
pub fn video_embed(url: &str) -> String {
    let u = url.trim();
    let yt_id = ["youtu.be/", "youtube.com/watch?v=", "youtube.com/shorts/", "youtube.com/embed/"]
        .iter()
        .find_map(|m| u.split(m).nth(1))
        .map(|rest| rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>())
        .filter(|id| id.len() >= 6);
    if let Some(id) = yt_id {
        return format!("https://www.youtube-nocookie.com/embed/{id}");
    }
    if u.contains("facebook.com") || u.contains("fb.watch") {
        let enc: String = u
            .chars()
            .map(|c| match c {
                ':' => "%3A".to_string(),
                '/' => "%2F".to_string(),
                '?' => "%3F".to_string(),
                '&' => "%26".to_string(),
                '=' => "%3D".to_string(),
                _ => c.to_string(),
            })
            .collect();
        return format!("https://www.facebook.com/plugins/video.php?href={enc}&show_text=false");
    }
    String::new()
}

/// Run a line of JS in the browser (pixel Purchase, clipboard). No-op on SSR.
pub fn run_js(script: &str) {
    #[cfg(feature = "hydrate")]
    {
        #[wasm_bindgen::prelude::wasm_bindgen]
        extern "C" {
            #[wasm_bindgen(js_name = eval)]
            fn js_eval(s: &str);
        }
        js_eval(script);
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = script;
}

// ---------- public page ----------

#[derive(Clone)]
struct Ctx {
    page: LandingPage,
    accent: String,
    selected: RwSignal<String>,
}

impl Ctx {
    fn tpl(&self) -> &'static Template {
        template(&self.page.template)
    }
    fn btn_style(&self) -> String {
        format!(
            "background:{};color:{};{}",
            self.accent,
            on_accent(&self.accent),
            self.tpl().button
        )
    }
    fn section_style(&self, surface: bool) -> String {
        let t = self.tpl();
        format!(
            "background:{};color:{};padding:{}px 16px",
            if surface { t.surface } else { t.bg },
            t.text,
            t.spacing
        )
    }
}

fn heading(ctx: &Ctx, text: String, size: &'static str) -> impl IntoView {
    let style = format!("{};color:{}", ctx.tpl().heading, ctx.tpl().text);
    let show = !text.is_empty();
    view! {
        <Show when=move || show>
            <h2 class=format!("text-center {size} leading-tight") style=style.clone()>{text.clone()}</h2>
        </Show>
    }
}

fn sub(ctx: &Ctx, text: String) -> impl IntoView {
    let color = ctx.tpl().muted;
    let show = !text.is_empty();
    view! {
        <Show when=move || show>
            <p class="mx-auto mt-2 max-w-2xl text-center" style=format!("color:{color}")>{text.clone()}</p>
        </Show>
    }
}

fn cta(ctx: &Ctx, label: String) -> impl IntoView {
    let style = ctx.btn_style();
    let label = if label.is_empty() { ctx.page.button_text().to_string() } else { label };
    view! {
        <a href="#order" class="inline-block px-8 py-3.5 text-lg font-bold" style=style>{label}</a>
    }
}

fn price_line(ctx: &Ctx, p: &LandingProduct, big: bool) -> impl IntoView {
    let accent = ctx.accent.clone();
    let muted = ctx.tpl().muted;
    let now = p.discounted_price();
    let was = if p.original_price > now { p.original_price } else if p.price > now { p.price } else { 0 };
    let save = (was - now).max(0);
    view! {
        <span class="inline-flex flex-wrap items-baseline justify-center gap-2">
            <b class=if big { "text-4xl" } else { "text-2xl" } style=format!("color:{}", accent)>{tk(now)}</b>
            {(was > 0).then(|| view! { <del style=format!("color:{muted}")>{tk(was)}</del> })}
            {(save > 0).then(|| view! {
                <span class="px-2 py-0.5 text-sm font-bold" style=format!("background:{accent};color:{}", on_accent(&accent))>
                    {format!("{} ছাড়", tk(save))}
                </span>
            })}
        </span>
    }
}

fn product_card(ctx: &Ctx, p: LandingProduct, package: bool) -> impl IntoView + use<'_> {
    let t = ctx.tpl();
    let key = product_key(&p);
    let selected = ctx.selected;
    let accent = ctx.accent.clone();
    let name = if p.variant_label.is_empty() { p.name.clone() } else { format!("{} — {}", p.name, p.variant_label) };
    let img = if p.image.is_empty() { ctx.page.photos.first().cloned().unwrap_or_default() } else { p.image.clone() };
    let stock_note = if p.stock <= 0 {
        "স্টক শেষ".to_string()
    } else if p.stock <= 10 {
        format!("মাত্র {}টি বাকি", p.stock)
    } else {
        String::new()
    };
    view! {
        <div class="flex flex-col p-4 text-center" style=format!("background:{};border:2px solid {}", t.surface, t.border)>
            {(!img.is_empty()).then(|| view! { <img src=img class="mb-3 aspect-square w-full object-cover" alt=""/> })}
            <h3 class="text-lg font-bold" style=format!("{}", t.heading)>{name}</h3>
            <div class="mt-2">{price_line(ctx, &p, false)}</div>
            {(!stock_note.is_empty()).then(|| view! {
                <p class="mt-1 text-sm font-semibold" style=format!("color:{}", accent)>{stock_note}</p>
            })}
            <a
                href="#order"
                class="mt-4 px-6 py-3 font-bold"
                style=ctx.btn_style()
                on:click=move |_| selected.set(key.clone())
            >
                {if package { "এই প্যাকেজটি নিন" } else { ctx.page.button_text() }}
            </a>
        </div>
    }
}

#[component]
fn Countdown(ends_at: i64, title: String, subtitle: String, tpl_key: String, accent: String) -> impl IntoView {
    let t = template(&tpl_key);
    // Client-only clock: SSR renders zeros, hydration starts the tick.
    let now = RwSignal::new(0i64);
    // Demo deadline (no date set): fixed once at mount, about 11 hours out.
    let demo_end = RwSignal::new(0i64);
    Effect::new(move |_| {
        let start = chrono::Utc::now().timestamp_millis();
        now.set(start);
        demo_end.set(start + 11 * 3600 * 1000 + 23 * 60 * 1000);
        set_interval(move || now.set(chrono::Utc::now().timestamp_millis()), Duration::from_secs(1));
    });
    let parts = move || {
        let n = now.get();
        if n == 0 {
            return (0, 0, 0, 0);
        }
        let end = if ends_at > 0 { ends_at } else { demo_end.get() };
        let left = ((end - n) / 1000).max(0);
        (left / 86400, (left % 86400) / 3600, (left % 3600) / 60, left % 60)
    };
    let cell = move |label: &'static str, idx: usize| {
        view! {
            <div class="min-w-16 px-3 py-2 text-center" style=format!("background:{};color:{}", accent, on_accent(&accent))>
                <span class="block text-3xl font-extrabold tabular-nums">
                    {move || format!("{:02}", [parts().0, parts().1, parts().2, parts().3][idx])}
                </span>
                <span class="block text-xs font-semibold">{label}</span>
            </div>
        }
    };
    view! {
        <div class="text-center">
            {(!title.is_empty()).then(|| view! {
                <h2 class="text-2xl leading-tight md:text-3xl" style=format!("{}", t.heading)>{title}</h2>
            })}
            {(!subtitle.is_empty()).then(|| view! {
                <p class="mt-1" style=format!("color:{}", t.muted)>{subtitle}</p>
            })}
            <div class="mt-4 flex justify-center gap-2">
                {cell("দিন", 0)}
                {cell("ঘণ্টা", 1)}
                {cell("মিনিট", 2)}
                {cell("সেকেন্ড", 3)}
            </div>
        </div>
    }
}

fn contact_buttons(ctx: &Ctx, big: bool) -> impl IntoView {
    let c = &ctx.page.contact;
    let t = ctx.tpl();
    let cls = if big { "px-6 py-3 font-bold" } else { "px-4 py-2 text-sm font-bold" };
    let outline = format!("border:2px solid {};color:{}", t.border, t.text);
    view! {
        <div class="flex flex-wrap justify-center gap-2">
            {(!c.call.trim().is_empty()).then(|| view! {
                <a href=format!("tel:{}", c.call.trim()) class=cls style=outline.clone()>{format!("কল করুন: {}", c.call.trim())}</a>
            })}
            {(!c.whatsapp.trim().is_empty()).then(|| view! {
                <a href=whatsapp_link(&c.whatsapp) target="_blank" rel="noopener" class=cls
                    style="background:#25d366;color:#ffffff">"WhatsApp"</a>
            })}
            {(!c.messenger.trim().is_empty()).then(|| view! {
                <a href=messenger_link(&c.messenger) target="_blank" rel="noopener" class=cls
                    style="background:#0084ff;color:#ffffff">"Messenger"</a>
            })}
        </div>
    }
}

/// One section of the page. Every builder type renders here; templates only
/// change the tokens in `ctx`.
fn render_section(ctx: &Ctx, section: &LandingSection, campaign: String, ad: String) -> AnyView {
    let page = &ctx.page;
    let t = ctx.tpl();
    let f = |key: &str| field(page, section, key);
    let rows = item_rows(page, section);
    let wrap = |inner: AnyView, surface: bool| {
        view! {
            <section style=ctx.section_style(surface)>
                <div class="mx-auto max-w-5xl">{inner}</div>
            </section>
        }
        .into_any()
    };
    match section.kind.as_str() {
        "topbar" => {
            let note = f("note");
            view! {
                <div class="px-4 py-2 text-center text-sm font-bold"
                    style=format!("background:{};color:{}", ctx.accent, on_accent(&ctx.accent))>
                    {f("title")}
                    {(!note.is_empty()).then(|| view! { <span class="ml-2 font-semibold">{note}</span> })}
                </div>
            }
            .into_any()
        }
        "header" => view! {
            <header class="sticky top-0 z-30 px-4 py-3" style=format!("background:{};border-bottom:2px solid {}", t.surface, t.border)>
                <div class="mx-auto flex max-w-5xl items-center justify-between gap-3">
                    <span class="text-xl" style=format!("{}", t.heading)>{f("title")}</span>
                    <span class="flex items-center gap-2">
                        {(!page.contact.call.trim().is_empty()).then(|| view! {
                            <a href=format!("tel:{}", page.contact.call.trim()) class="hidden font-bold sm:inline">
                                {page.contact.call.trim().to_string()}
                            </a>
                        })}
                        <a href="#order" class="px-5 py-2 font-bold" style=ctx.btn_style()>
                            {let b = f("button_text"); if b.is_empty() { page.button_text().to_string() } else { b }}
                        </a>
                    </span>
                </div>
            </header>
        }
        .into_any(),
        "hero" => {
            let img = {
                let typed = f("image");
                if !typed.is_empty() {
                    typed
                } else if let Some(p) = page.photos.first() {
                    p.clone()
                } else {
                    page.products.first().map(|p| p.image.clone()).unwrap_or_default()
                }
            };
            let badge = page.badge().to_string();
            let first = page.products.first().cloned();
            wrap(
                view! {
                    <div class="grid items-center gap-8 text-center md:grid-cols-2 md:text-left">
                        <div>
                            {(!badge.is_empty()).then(|| view! {
                                <span class="inline-block px-3 py-1 text-sm font-bold"
                                    style=format!("background:{};color:{}", ctx.accent, on_accent(&ctx.accent))>{badge}</span>
                            })}
                            <h1 class="mt-3 text-3xl leading-tight md:text-5xl" style=format!("{}", t.heading)>{f("title")}</h1>
                            <p class="mt-3 text-lg" style=format!("color:{}", t.muted)>{f("subtitle")}</p>
                            <p class="mt-2">{f("body")}</p>
                            {first.map(|p| view! { <div class="mt-4">{price_line(ctx, &p, true)}</div> })}
                            <div class="mt-5">{cta(ctx, f("button_text"))}</div>
                            <p class="mt-3 text-sm" style=format!("color:{}", t.muted)>
                                "ক্যাশ অন ডেলিভারি · সারা দেশে হোম ডেলিভারি"
                            </p>
                        </div>
                        {(!img.is_empty()).then(|| view! {
                            <img src=img alt="" class="w-full object-cover" style=format!("border:2px solid {}", t.border)/>
                        })}
                    </div>
                }
                .into_any(),
                false,
            )
        }
        "countdown" => wrap(
            view! {
                <Countdown ends_at=page.countdown_ends_at title=f("title") subtitle=f("subtitle")
                    tpl_key=page.template.clone() accent=ctx.accent.clone()/>
            }
            .into_any(),
            true,
        ),
        "trust" => wrap(
            view! {
                <div>
                    {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                    <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                        {rows.into_iter().map(|r| view! {
                            <div class="p-4 text-center" style=format!("background:{};border:2px solid {}", t.surface, t.border)>
                                <p class="font-bold">{r.first().cloned().unwrap_or_default()}</p>
                                <p class="mt-1 text-sm" style=format!("color:{}", t.muted)>{r.get(1).cloned().unwrap_or_default()}</p>
                            </div>
                        }).collect_view()}
                    </div>
                </div>
            }
            .into_any(),
            false,
        ),
        "features" | "problems" | "steps" => {
            let numbered = section.kind == "steps";
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        {sub(ctx, f("subtitle"))}
                        <div class="mt-6 grid gap-3 md:grid-cols-3">
                            {rows.into_iter().enumerate().map(|(i, r)| view! {
                                <div class="p-5" style=format!("background:{};border:2px solid {}", t.surface, t.border)>
                                    {numbered.then(|| view! {
                                        <span class="mb-3 grid h-10 w-10 place-items-center text-lg font-extrabold"
                                            style=format!("background:{};color:{}", ctx.accent, on_accent(&ctx.accent))>{i + 1}</span>
                                    })}
                                    <h3 class="text-lg font-bold">{r.first().cloned().unwrap_or_default()}</h3>
                                    <p class="mt-1" style=format!("color:{}", t.muted)>{r.get(1).cloned().unwrap_or_default()}</p>
                                </div>
                            }).collect_view()}
                        </div>
                    </div>
                }
                .into_any(),
                section.kind == "problems",
            )
        }
        "specifications" | "size_guide" => {
            let note = f("note");
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        <div class="mx-auto mt-6 max-w-2xl" style=format!("border:2px solid {}", t.border)>
                            {rows.into_iter().enumerate().map(|(i, r)| view! {
                                <div class="grid grid-cols-2"
                                    style=format!("background:{}", if i % 2 == 0 { t.surface } else { t.bg })>
                                    <span class="px-4 py-2.5 font-bold">{r.first().cloned().unwrap_or_default()}</span>
                                    <span class="px-4 py-2.5">{r.get(1).cloned().unwrap_or_default()}</span>
                                </div>
                            }).collect_view()}
                        </div>
                        {(!note.is_empty()).then(|| view! {
                            <p class="mt-3 text-center text-sm" style=format!("color:{}", t.muted)>{note}</p>
                        })}
                    </div>
                }
                .into_any(),
                false,
            )
        }
        "packages" | "collection" => {
            let note = f("note");
            let cards = page.products.iter().cloned().map(|p| product_card(ctx, p, section.kind == "packages")).collect_view();
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        {sub(ctx, f("subtitle"))}
                        <div class="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">{cards}</div>
                        {(!note.is_empty()).then(|| view! {
                            <p class="mt-3 text-center text-sm" style=format!("color:{}", t.muted)>{note}</p>
                        })}
                    </div>
                }
                .into_any(),
                true,
            )
        }
        "product_card" | "price" => {
            let note = f("note");
            let first = page.products.first().cloned();
            wrap(
                view! {
                    <div class="text-center">
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        {sub(ctx, f("subtitle"))}
                        {match first {
                            Some(p) => view! {
                                <div class="mx-auto mt-6 max-w-md">{product_card(ctx, p, false)}</div>
                            }.into_any(),
                            None => view! { <p class="mt-4">"শীঘ্রই আসছে"</p> }.into_any(),
                        }}
                        {(!note.is_empty()).then(|| view! {
                            <p class="mt-3 text-sm" style=format!("color:{}", t.muted)>{note}</p>
                        })}
                    </div>
                }
                .into_any(),
                section.kind == "price",
            )
        }
        "numbers" => wrap(
            view! {
                <div>
                    {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                    {sub(ctx, f("subtitle"))}
                    <div class="mt-6 grid grid-cols-3 gap-3 text-center">
                        {rows.into_iter().map(|r| view! {
                            <div class="p-4" style=format!("background:{};border:2px solid {}", t.surface, t.border)>
                                <p class="text-3xl font-extrabold md:text-4xl" style=format!("color:{}", ctx.accent)>
                                    {r.first().cloned().unwrap_or_default()}
                                </p>
                                <p class="mt-1 text-sm" style=format!("color:{}", t.muted)>{r.get(1).cloned().unwrap_or_default()}</p>
                            </div>
                        }).collect_view()}
                    </div>
                </div>
            }
            .into_any(),
            false,
        ),
        "reviews" => wrap(
            view! {
                <div>
                    {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                    {sub(ctx, f("subtitle"))}
                    <div class="mt-6 grid gap-3 md:grid-cols-3">
                        {rows.into_iter().map(|r| {
                            let stars = r.get(2).and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(5).clamp(1, 5);
                            view! {
                                <figure class="p-5" style=format!("background:{};border:2px solid {}", t.surface, t.border)>
                                    <span class="text-lg tracking-widest" style=format!("color:{}", ctx.accent)>
                                        {"★".repeat(stars)}{"☆".repeat(5 - stars)}
                                    </span>
                                    <blockquote class="mt-2">{r.get(1).cloned().unwrap_or_default()}</blockquote>
                                    <figcaption class="mt-3 text-sm font-bold">{r.first().cloned().unwrap_or_default()}</figcaption>
                                </figure>
                            }
                        }).collect_view()}
                    </div>
                </div>
            }
            .into_any(),
            true,
        ),
        "video" => {
            let typed = f("video_url");
            let url = if typed.is_empty() { page.video_url.clone() } else { typed };
            let embed = video_embed(&url);
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        {sub(ctx, f("subtitle"))}
                        <div class="mx-auto mt-6 aspect-video max-w-3xl" style=format!("border:2px solid {}", t.border)>
                            {if embed.is_empty() {
                                view! {
                                    <div class="grid h-full place-items-center p-6 text-center" style=format!("background:{}", t.surface)>
                                        <span>
                                            <span class="mx-auto grid h-14 w-14 place-items-center text-2xl font-bold"
                                                style=format!("background:{};color:{}", ctx.accent, on_accent(&ctx.accent))>"▶"</span>
                                            <span class="mt-3 block" style=format!("color:{}", t.muted)>
                                                {if url.is_empty() { "ভিডিও শীঘ্রই আসছে".to_string() } else { url.clone() }}
                                            </span>
                                        </span>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <iframe src=embed class="h-full w-full" allowfullscreen=true
                                        allow="accelerometer; autoplay; encrypted-media; picture-in-picture"></iframe>
                                }.into_any()
                            }}
                        </div>
                    </div>
                }
                .into_any(),
                false,
            )
        }
        "gallery" => {
            let photos = if page.photos.is_empty() {
                page.products.iter().map(|p| p.image.clone()).filter(|i| !i.is_empty()).collect::<Vec<_>>()
            } else {
                page.photos.clone()
            };
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        {sub(ctx, f("subtitle"))}
                        {if photos.is_empty() {
                            view! { <p class="mt-6 text-center" style=format!("color:{}", t.muted)>"ছবি শীঘ্রই আসছে"</p> }.into_any()
                        } else {
                            view! {
                                <div class="mt-6 grid grid-cols-2 gap-3 md:grid-cols-4">
                                    {photos.into_iter().map(|src| view! {
                                        <img src=src alt="" class="aspect-square w-full object-cover"
                                            style=format!("border:2px solid {}", t.border)/>
                                    }).collect_view()}
                                </div>
                            }.into_any()
                        }}
                    </div>
                }
                .into_any(),
                false,
            )
        }
        "comparison" => {
            let note = f("note");
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        <div class="mx-auto mt-6 max-w-2xl overflow-x-auto" style=format!("border:2px solid {}", t.border)>
                            <table class="w-full text-left">
                                <thead>
                                    <tr style=format!("background:{};color:{}", ctx.accent, on_accent(&ctx.accent))>
                                        <th class="px-4 py-2.5">"বিষয়"</th>
                                        <th class="px-4 py-2.5">"আমরা"</th>
                                        <th class="px-4 py-2.5">"অন্যরা"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {rows.into_iter().enumerate().map(|(i, r)| view! {
                                        <tr style=format!("background:{}", if i % 2 == 0 { t.surface } else { t.bg })>
                                            <td class="px-4 py-2.5 font-bold">{r.first().cloned().unwrap_or_default()}</td>
                                            <td class="px-4 py-2.5">{r.get(1).cloned().unwrap_or_default()}</td>
                                            <td class="px-4 py-2.5" style=format!("color:{}", t.muted)>{r.get(2).cloned().unwrap_or_default()}</td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                        {(!note.is_empty()).then(|| view! {
                            <p class="mt-3 text-center text-sm" style=format!("color:{}", t.muted)>{note}</p>
                        })}
                    </div>
                }
                .into_any(),
                true,
            )
        }
        "photo_story" => {
            let photos = page.photos.clone();
            wrap(
                view! {
                    <div>
                        {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                        {sub(ctx, f("subtitle"))}
                        <div class="mt-6 space-y-6">
                            {rows.into_iter().enumerate().map(|(i, r)| {
                                let img = photos.get(i).cloned().unwrap_or_default();
                                view! {
                                    <div class=format!("grid items-center gap-5 md:grid-cols-2 {}", if i % 2 == 1 { "md:[direction:rtl]" } else { "" })>
                                        {(!img.is_empty()).then(|| view! {
                                            <img src=img alt="" class="w-full object-cover" style=format!("border:2px solid {}", t.border)/>
                                        })}
                                        <div class="[direction:ltr]">
                                            <h3 class="text-xl font-bold">{r.first().cloned().unwrap_or_default()}</h3>
                                            <p class="mt-1" style=format!("color:{}", t.muted)>{r.get(1).cloned().unwrap_or_default()}</p>
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                }
                .into_any(),
                false,
            )
        }
        "note" => wrap(
            view! {
                <div class="mx-auto max-w-2xl p-5" style=format!("background:{};border:2px solid {}", t.surface, ctx.accent)>
                    {let title = f("title"); (!title.is_empty()).then(|| view! { <h3 class="font-bold">{title}</h3> })}
                    <p class="mt-1">{f("body")}</p>
                </div>
            }
            .into_any(),
            false,
        ),
        "faq" => wrap(
            view! {
                <div>
                    {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                    {sub(ctx, f("subtitle"))}
                    <div class="mx-auto mt-6 max-w-2xl space-y-2">
                        {rows.into_iter().map(|r| view! {
                            <details class="p-4" style=format!("background:{};border:2px solid {}", t.surface, t.border)>
                                <summary class="cursor-pointer font-bold">{r.first().cloned().unwrap_or_default()}</summary>
                                <p class="mt-2" style=format!("color:{}", t.muted)>{r.get(1).cloned().unwrap_or_default()}</p>
                            </details>
                        }).collect_view()}
                    </div>
                </div>
            }
            .into_any(),
            false,
        ),
        "contact" => wrap(
            view! {
                <div class="text-center">
                    {heading(ctx, f("title"), "text-2xl md:text-3xl")}
                    {sub(ctx, f("subtitle"))}
                    <div class="mt-5">{contact_buttons(ctx, true)}</div>
                </div>
            }
            .into_any(),
            true,
        ),
        "closing" => view! {
            <section style=format!("background:{};color:{};padding:{}px 16px", ctx.accent, on_accent(&ctx.accent), t.spacing)>
                <div class="mx-auto max-w-3xl text-center">
                    <h2 class="text-3xl leading-tight md:text-4xl" style=format!("{}", t.heading)>{f("title")}</h2>
                    <p class="mt-2 text-lg">{f("subtitle")}</p>
                    <a href="#order" class="mt-5 inline-block px-8 py-3.5 text-lg font-bold"
                        style=format!("background:{};color:{}", t.text, t.bg)>
                        {let b = f("button_text"); if b.is_empty() { page.button_text().to_string() } else { b }}
                    </a>
                </div>
            </section>
        }
        .into_any(),
        "order_form" => wrap(
            view! {
                <OrderForm page=page.clone() title=f("title") subtitle=f("subtitle") note=f("note")
                    selected=ctx.selected campaign=campaign ad=ad/>
            }
            .into_any(),
            true,
        ),
        "footer" => {
            let note = f("note");
            view! {
                <footer class="px-4 py-8 text-center" style=format!("background:{};color:{};border-top:2px solid {}", t.surface, t.text, t.border)>
                    <p class="text-lg" style=format!("{}", t.heading)>{f("title")}</p>
                    <p class="mt-1 text-sm" style=format!("color:{}", t.muted)>{f("body")}</p>
                    <div class="mt-4">{contact_buttons(ctx, false)}</div>
                    {(!note.is_empty()).then(|| view! {
                        <p class="mt-4 text-xs" style=format!("color:{}", t.muted)>{note}</p>
                    })}
                </footer>
            }
            .into_any()
        }
        _ => wrap(view! { <div>{heading(ctx, f("title"), "text-2xl")}<p class="mt-2 text-center">{f("body")}</p></div> }.into_any(), false),
    }
}

#[component]
fn OrderForm(
    page: LandingPage,
    title: String,
    subtitle: String,
    note: String,
    selected: RwSignal<String>,
    campaign: String,
    ad: String,
) -> impl IntoView {
    use crate::api::landing::{landing_order, LandingOrderInput, LandingOrderResult};
    use crate::api::payments::{get_public_shop_settings, start_payment};
    let t = template(&page.template);
    let accent = accent_of(&page);
    let qty = RwSignal::new(1i64);
    let name = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let address = RwSignal::new(String::new());
    let district = RwSignal::new("Dhaka".to_string());
    let payment = RwSignal::new(
        if page.payment.cod_enabled {
            "cash-on-delivery"
        } else if !page.payment.bkash_number.trim().is_empty() {
            "bkash"
        } else {
            "nagad"
        }
        .to_string(),
    );
    let txn = RwSignal::new(String::new());
    let sender = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let done = RwSignal::new(None::<LandingOrderResult>);
    let act = Action::new(|i: &LandingOrderInput| landing_order(i.clone()));
    let shop = Resource::new(|| (), |_| get_public_shop_settings());
    let page_pay = page.payment.clone();
    Effect::new(move |_| {
        if let Some(Ok(shop)) = shop.get() {
            let mut available: Vec<String> = vec![];
            if page_pay.cod_enabled {
                available.push("cash-on-delivery".into());
            }
            if !page_pay.bkash_number.trim().is_empty() {
                available.push("bkash".into());
            }
            if !page_pay.nagad_number.trim().is_empty() {
                available.push("nagad".into());
            }
            if page_pay.online_enabled {
                available.extend(shop.gateways_for("landing").iter().map(|g| format!("online-{}", g.gateway)));
            }
            if !available.is_empty() && !available.contains(&payment.get_untracked()) {
                payment.set(available[0].clone());
            }
        }
    });
    let start = Action::new(|(oid, gw, ph): &(String, String, String)| start_payment(oid.clone(), gw.clone(), ph.clone()));
    let pending_online = RwSignal::new(None::<LandingOrderResult>);
    Effect::new(move |_| match start.value().get() {
        Some(Ok(r)) => run_js(&format!("location.href={:?}", r.redirect_url)),
        Some(Err(e)) => {
            error.set(format!(
                "অর্ডার হয়েছে, কিন্তু অনলাইন পেমেন্ট শুরু করা যায়নি: {}",
                crate::admin::err_text(&e)
            ));
            done.set(pending_online.get_untracked());
        }
        None => {}
    });
    let pixel_id = page.meta_pixel_id.clone();
    Effect::new(move |_| match act.value().get() {
        Some(Ok(r)) => {
            if !pixel_id.is_empty() {
                run_js(&format!(
                    "window.fbq&&fbq('track','Purchase',{{value:{},currency:'BDT',content_type:'product'}},{{eventID:'{}'}})",
                    r.total, r.order_id
                ));
            }
            let method = payment.get_untracked();
            if let Some(gw) = method.strip_prefix("online-") {
                pending_online.set(Some(r.clone()));
                start.dispatch((r.order_id.clone(), gw.to_string(), phone.get_untracked()));
            } else {
                done.set(Some(r));
            }
        }
        Some(Err(e)) => error.set(crate::admin::err_text(&e)),
        None => {}
    });

    let products = StoredValue::new(page.products.clone());
    let chosen = move || {
        let key = selected.get();
        products.with_value(|ps| ps.iter().find(|p| product_key(p) == key).cloned().or_else(|| ps.first().cloned()))
    };
    let delivery = move || crate::rules::delivery_fee(&district.get());
    let totals = move || {
        let p = chosen();
        let (unit, off) = p.map(|p| (p.price, p.discount_per_unit())).unwrap_or((0, 0));
        let subtotal = unit * qty.get();
        let discount = off * qty.get();
        (subtotal, discount, subtotal - discount + delivery())
    };

    let slug = StoredValue::new(page.slug.clone());
    let campaign = StoredValue::new(campaign);
    let ad = StoredValue::new(ad);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(p) = chosen() else {
            error.set("এই পেজে এখন কোনো পণ্য নেই।".into());
            return;
        };
        let err = if name.get().trim().is_empty() {
            "আপনার নাম লিখুন।"
        } else if !crate::rules::valid_mobile(&phone.get()) {
            "সঠিক মোবাইল নম্বর দিন (01XXXXXXXXX)।"
        } else if address.get().trim().chars().count() < 5 {
            "সম্পূর্ণ ঠিকানা লিখুন।"
        } else if district.get().trim().is_empty() {
            "জেলার নাম লিখুন।"
        } else if matches!(payment.get().as_str(), "bkash" | "nagad") && txn.get().trim().is_empty() {
            "টাকা পাঠিয়ে Transaction ID লিখুন।"
        } else if matches!(payment.get().as_str(), "bkash" | "nagad") && !crate::rules::valid_mobile(&sender.get()) {
            "যে নম্বর থেকে টাকা পাঠিয়েছেন সেটি লিখুন।"
        } else {
            ""
        };
        error.set(err.into());
        if !err.is_empty() {
            return;
        }
        act.dispatch(LandingOrderInput {
            slug: slug.get_value(),
            product_id: p.product_id.clone(),
            variant_id: p.variant_id.clone(),
            quantity: qty.get(),
            name: name.get(),
            phone: phone.get(),
            address: address.get(),
            district: district.get(),
            payment_method: payment.get(),
            transaction_id: txn.get(),
            sender_number: sender.get(),
            campaign: campaign.get_value(),
            ad: ad.get_value(),
        });
    };

    let input = format!(
        "width:100%;border:2px solid {};background:{};color:{};padding:10px 12px;outline:none",
        t.border, t.surface, t.text
    );
    let label_cls = "block text-sm font-semibold mb-1";
    let button_label = StoredValue::new(page.button_text().to_string());
    let input = StoredValue::new(input);
    let accent = StoredValue::new(accent);
    let note = StoredValue::new(note);
    let page_products = StoredValue::new(page.products.clone());
    let pay = page.payment.clone();
    let (cod_on, bkash_on, nagad_on, online_on) = (
        pay.cod_enabled,
        !pay.bkash_number.trim().is_empty(),
        !pay.nagad_number.trim().is_empty(),
        pay.online_enabled,
    );
    let bkash_detail = StoredValue::new(format!("{} নম্বরে Send Money করে Transaction ID দিন", pay.bkash_number.trim()));
    let nagad_detail = StoredValue::new(format!("{} নম্বরে Send Money করে Transaction ID দিন", pay.nagad_number.trim()));
    let pay_option = move |value: String, label: String, detail: String| {
        let border = t.border;
        let accent = accent.get_value();
        let (v_style, v_checked, v_change) = (value.clone(), value.clone(), value.clone());
        view! {
            <label class="flex cursor-pointer items-start gap-2 p-3"
                style=move || format!(
                    "border:2px solid {};background:{}",
                    if payment.get() == v_style { accent.clone() } else { border.to_string() },
                    t.surface
                )>
                <input type="radio" name="lp-payment" class="mt-1"
                    prop:checked=move || payment.get() == v_checked
                    on:change=move |_| payment.set(v_change.clone())/>
                <span>
                    <span class="block font-bold">{label}</span>
                    {(!detail.is_empty()).then(|| view! {
                        <span class="block text-sm" style=format!("color:{}", t.muted)>{detail}</span>
                    })}
                </span>
            </label>
        }
    };

    view! {
        <div id="order" class="mx-auto max-w-2xl scroll-mt-20">
            {(!title.is_empty()).then(|| view! {
                <h2 class="text-center text-2xl leading-tight md:text-3xl" style=format!("{}", t.heading)>{title}</h2>
            })}
            {(!subtitle.is_empty()).then(|| view! {
                <p class="mt-2 text-center" style=format!("color:{}", t.muted)>{subtitle}</p>
            })}
            <Show
                when=move || done.get().is_none()
                fallback=move || {
                    let r = done.get().unwrap_or_default();
                    view! {
                        <div class="mt-6 p-6 text-center" style=format!("background:{};border:2px solid {}", t.surface, accent.get_value())>
                            <span class="mx-auto grid h-14 w-14 place-items-center text-2xl font-extrabold"
                                style=format!("background:{};color:{}", accent.get_value(), on_accent(&accent.get_value()))>"✓"</span>
                            <h3 class="mt-3 text-xl font-bold">"অর্ডার সফল হয়েছে!"</h3>
                            <p class="mt-1">"অর্ডার আইডি: "<b class="font-mono">{r.order_id.clone()}</b></p>
                            <p class="mt-1">"মোট: "<b>{tk(r.total)}</b></p>
                            <p class="mt-2" style=format!("color:{}", t.muted)>
                                "আমাদের প্রতিনিধি শীঘ্রই কল করে অর্ডারটি নিশ্চিত করবেন।"
                            </p>
                        </div>
                    }
                }
            >
                <form on:submit=submit class="mt-6 space-y-4 p-5"
                    style=format!("background:{};border:2px solid {}", t.surface, t.border)>
                    <div>
                        <span class=label_cls>"পণ্য / প্যাকেজ বেছে নিন"</span>
                        <div class="space-y-2">
                            {page_products.get_value().into_iter().map(|p| {
                                let accent = accent.get_value();
                                let key = product_key(&p);
                                let key2 = key.clone();
                                let pname = if p.variant_label.is_empty() {
                                    p.name.clone()
                                } else {
                                    format!("{} — {}", p.name, p.variant_label)
                                };
                                view! {
                                    <label class="flex cursor-pointer items-center gap-3 p-3"
                                        style=move || format!(
                                            "border:2px solid {}",
                                            if selected.get() == key { accent.clone() } else { t.border.to_string() }
                                        )>
                                        <input type="radio" name="lp-product"
                                            prop:checked=move || selected.get() == key2
                                            on:change={
                                                let key3 = product_key(&p);
                                                move |_| selected.set(key3.clone())
                                            }/>
                                        {(!p.image.is_empty()).then(|| view! {
                                            <img src=p.image.clone() alt="" class="h-12 w-12 object-cover"/>
                                        })}
                                        <span class="min-w-0 flex-1">
                                            <span class="block font-bold">{pname}</span>
                                            {(p.stock <= 0).then(|| view! {
                                                <span class="block text-sm font-semibold" style=format!("color:{accent}")>"স্টক শেষ"</span>
                                            })}
                                        </span>
                                        <b style=format!("color:{accent}")>{tk(p.discounted_price())}</b>
                                    </label>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                    <div class="flex items-center gap-3">
                        <span class="text-sm font-semibold">"পরিমাণ"</span>
                        <span class="inline-flex items-center" style=format!("border:2px solid {}", t.border)>
                            <button type="button" class="px-3 py-1.5 text-lg font-bold"
                                on:click=move |_| qty.update(|q| *q = (*q - 1).max(1))>"−"</button>
                            <b class="min-w-10 text-center tabular-nums">{move || qty.get()}</b>
                            <button type="button" class="px-3 py-1.5 text-lg font-bold"
                                on:click=move |_| qty.update(|q| *q = (*q + 1).min(50))>"+"</button>
                        </span>
                    </div>
                    <div class="grid gap-3 sm:grid-cols-2">
                        <label class="block">
                            <span class=label_cls>"আপনার নাম *"</span>
                            <input style=input.get_value() bind:value=name autocomplete="name" placeholder="নাম লিখুন"/>
                        </label>
                        <label class="block">
                            <span class=label_cls>"মোবাইল নম্বর *"</span>
                            <input style=input.get_value() bind:value=phone type="tel" inputmode="numeric"
                                autocomplete="tel" placeholder="01XXXXXXXXX"/>
                        </label>
                        <label class="block sm:col-span-2">
                            <span class=label_cls>"সম্পূর্ণ ঠিকানা *"</span>
                            <textarea style=input.get_value() rows="2" bind:value=address
                                placeholder="বাসা/হোল্ডিং, রোড, এলাকা, থানা"></textarea>
                        </label>
                        <label class="block">
                            <span class=label_cls>"জেলা *"</span>
                            <input style=input.get_value() bind:value=district list="lp-districts"/>
                            <datalist id="lp-districts">
                                {["Dhaka", "Chattogram", "Gazipur", "Narayanganj", "Sylhet", "Rajshahi", "Khulna", "Barishal", "Rangpur", "Mymensingh", "Cumilla", "Bogura"]
                                    .map(|d| view! { <option value=d></option> })}
                            </datalist>
                        </label>
                        <div class="text-sm">
                            <span class=label_cls>"ডেলিভারি চার্জ"</span>
                            <p class="py-2.5">
                                {move || if district.get().trim().eq_ignore_ascii_case("dhaka") {
                                    format!("ঢাকার ভিতরে {}", tk(delivery()))
                                } else {
                                    format!("ঢাকার বাইরে {}", tk(delivery()))
                                }}
                            </p>
                        </div>
                    </div>
                    <div>
                        <span class=label_cls>"পেমেন্ট মাধ্যম"</span>
                        <div class="space-y-2">
                            {cod_on.then(|| pay_option(
                                "cash-on-delivery".to_string(),
                                "ক্যাশ অন ডেলিভারি".to_string(),
                                "পণ্য হাতে পেয়ে ডেলিভারি ম্যানকে টাকা দিন".to_string(),
                            ))}
                            {bkash_on.then(|| pay_option(
                                "bkash".to_string(),
                                "bKash (ম্যানুয়াল)".to_string(),
                                bkash_detail.get_value(),
                            ))}
                            {nagad_on.then(|| pay_option(
                                "nagad".to_string(),
                                "Nagad (ম্যানুয়াল)".to_string(),
                                nagad_detail.get_value(),
                            ))}
                            {online_on.then(|| view! {
                                <Transition fallback=|| ()>
                                {move || {
                                    let shop = shop.get().and_then(Result::ok).unwrap_or_default();
                                    let gateways = shop.gateways_for("landing");
                                    if gateways.is_empty() {
                                        view! {
                                            <p class="p-3 text-sm" style=format!("border:2px dashed {};color:{}", t.border, t.muted)>
                                                "অনলাইন পেমেন্ট এখন চালু নেই — ক্যাশ অন ডেলিভারি বা ম্যানুয়াল পেমেন্টে অর্ডার করুন।"
                                            </p>
                                        }.into_any()
                                    } else {
                                        let total = totals().2;
                                        let online_amount = if shop.pay_mode == "delivery_charge" && delivery() > 0 { delivery() } else { total };
                                        gateways.into_iter().map(|g| {
                                            pay_option(
                                                format!("online-{}", g.gateway),
                                                format!("{} অনলাইন", g.name),
                                                if shop.pay_mode == "delivery_charge" {
                                                    format!("এখন ডেলিভারি চার্জ {} দিন, বাকি টাকা ডেলিভারিতে", tk(online_amount))
                                                } else {
                                                    format!("এখন পুরো {} অনলাইনে দিন", tk(online_amount))
                                                },
                                            )
                                        }).collect_view().into_any()
                                    }
                                }}
                                </Transition>
                            })}
                        </div>
                    </div>
                    {view! {
                    <Show when=move || matches!(payment.get().as_str(), "bkash" | "nagad")>
                        <div class="grid gap-3 sm:grid-cols-2">
                            <label class="block">
                                <span class=label_cls>"Transaction ID *"</span>
                                <input style=input.get_value() bind:value=txn placeholder="যেমন: 9HX7K2LMNP"/>
                            </label>
                            <label class="block">
                                <span class=label_cls>"যে নম্বর থেকে পাঠিয়েছেন *"</span>
                                <input style=input.get_value() bind:value=sender type="tel" inputmode="numeric" placeholder="01XXXXXXXXX"/>
                            </label>
                        </div>
                    </Show>
                    }}
                    <div class="space-y-1 pt-1 text-sm" style=format!("border-top:2px solid {}", t.border)>
                        <p class="flex justify-between pt-2"><span>"সাবটোটাল"</span><span>{move || tk(totals().0)}</span></p>
                        {view! {
                        <Show when=move || { totals().1 > 0 }>
                            <p class="flex justify-between font-semibold" style=format!("color:{}", accent.get_value())>
                                <span>"অফার ছাড়"</span><span>{move || format!("-{}", tk(totals().1))}</span>
                            </p>
                        </Show>
                        }}
                        <p class="flex justify-between"><span>"ডেলিভারি চার্জ"</span><span>{move || tk(delivery())}</span></p>
                        <p class="flex justify-between text-lg font-extrabold">
                            <span>"সর্বমোট"</span>
                            <span style=format!("color:{}", accent.get_value())>{move || tk(totals().2)}</span>
                        </p>
                    </div>
                    {view! {
                    <Show when=move || !error.read().is_empty()>
                        <p role="alert" class="px-3 py-2 text-sm font-semibold"
                            style=format!("background:{};color:#ffffff", accent.get_value())>{move || error.get()}</p>
                    </Show>
                    }}
                    <button type="submit" disabled=move || act.pending().get() || start.pending().get()
                        class="w-full py-4 text-xl font-extrabold disabled:opacity-60"
                        style=format!("background:{};color:{};{}", accent.get_value(), on_accent(&accent.get_value()), t.button)>
                        {move || if act.pending().get() { "অর্ডার হচ্ছে…".to_string() } else { button_label.get_value() }}
                    </button>
                    {(!note.get_value().is_empty()).then(|| view! {
                        <p class="text-center text-sm" style=format!("color:{}", t.muted)>{note.get_value()}</p>
                    })}
                </form>
            </Show>
        </div>
    }
}

/// Public landing page (/lp/:slug). Live pages for everyone; drafts only with
/// the preview token in a staff session (checked server-side).
#[component]
pub fn LandingPageView() -> impl IntoView {
    use crate::api::landing::landing_get;
    let params = use_params_map();
    let query = use_query_map();
    let slug = move || params.read().get("slug").unwrap_or_default();
    let data = Resource::new(
        move || {
            let q = query.read();
            (
                slug(),
                q.get("preview").unwrap_or_default(),
                q.get("utm_campaign").unwrap_or_default(),
                q.get("utm_content").or_else(|| q.get("utm_ad")).unwrap_or_default(),
            )
        },
        |(slug, preview, campaign, ad)| landing_get(slug, preview, campaign, ad),
    );
    view! {
        <Suspense fallback=|| view! { <p class="py-20 text-center">"…"</p> }>
            {move || {
                let q = query.read();
                let campaign = q.get("utm_campaign").unwrap_or_default();
                let ad = q.get("utm_content").or_else(|| q.get("utm_ad")).unwrap_or_default();
                match data.get() {
                    None => view! { <p class="py-20 text-center">"…"</p> }.into_any(),
                    Some(Ok(Some(page))) => view! {
                        <LandingRender page=page campaign=campaign ad=ad/>
                    }.into_any(),
                    _ => view! {
                        <div class="mx-auto max-w-xl px-4 py-24 text-center">
                            <div class="mx-auto grid h-16 w-16 place-items-center bg-forest text-3xl font-bold text-white">"?"</div>
                            <h1 class="mt-4 text-2xl font-bold">"পেজটি পাওয়া যায়নি"</h1>
                            <p class="mt-2 text-gray-600">"এই অফারের পেজটি এখন চালু নেই।"</p>
                            <a href="/" class="mt-6 inline-block bg-brand px-6 py-2.5 font-semibold text-white">"হোমে যান"</a>
                        </div>
                    }.into_any(),
                }
            }}
        </Suspense>
    }
}

#[component]
fn LandingRender(page: LandingPage, campaign: String, ad: String) -> impl IntoView {
    let t = template(&page.template);
    let accent = accent_of(&page);
    let selected = RwSignal::new(page.products.first().map(product_key).unwrap_or_default());
    let ctx = Ctx { page: page.clone(), accent: accent.clone(), selected };
    let pixel: String = page.meta_pixel_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let pixel_script = if pixel.is_empty() {
        String::new()
    } else {
        format!(
            "!function(f,b,e,v,n,t,s){{if(f.fbq)return;n=f.fbq=function(){{n.callMethod?n.callMethod.apply(n,arguments):n.queue.push(arguments)}};if(!f._fbq)f._fbq=n;n.push=n;n.loaded=!0;n.version='2.0';n.queue=[];t=b.createElement(e);t.async=!0;t.src=v;s=b.getElementsByTagName(e)[0];s.parentNode.insertBefore(t,s)}}(window,document,'script','https://connect.facebook.net/en_US/fbevents.js');fbq('init','{pixel}');fbq('track','PageView');"
        )
    };
    let visible: Vec<LandingSection> = page.sections.iter().filter(|s| s.visible).cloned().collect();
    let has_form = visible.iter().any(|s| s.kind == "order_form");
    let headline = page.headline().to_string();
    let c = page.contact.clone();
    view! {
        <Title text=format!("{} — Amar Bazar", if headline.is_empty() { page.name.clone() } else { headline })/>
        {(!pixel_script.is_empty()).then(|| view! {
            <script inner_html=pixel_script></script>
            <noscript>
                <img height="1" width="1" style="display:none" alt=""
                    src=format!("https://www.facebook.com/tr?id={pixel}&ev=PageView&noscript=1")/>
            </noscript>
        })}
        <div class="min-h-screen pb-20" style=format!("background:{};color:{};font-family:{}", t.bg, t.text, t.font)>
            {visible.into_iter().map(|s| render_section(&ctx, &s, campaign.clone(), ad.clone())).collect_view()}
            {(!has_form).then(|| {
                let s = LandingSection::new("order_form");
                render_section(&ctx, &s, campaign.clone(), ad.clone())
            })}
        </div>
        <div class="fixed inset-x-0 bottom-0 z-40 px-3 py-2"
            style=format!("background:{};border-top:2px solid {}", t.surface, t.border)>
            <div class="mx-auto flex max-w-3xl items-stretch gap-2">
                {(!c.call.trim().is_empty()).then(|| view! {
                    <a href=format!("tel:{}", c.call.trim())
                        class="grid place-items-center px-4 font-bold"
                        style=format!("border:2px solid {};color:{}", t.border, t.text)>"কল করুন"</a>
                })}
                {(!c.whatsapp.trim().is_empty()).then(|| view! {
                    <a href=whatsapp_link(&c.whatsapp) target="_blank" rel="noopener"
                        class="grid place-items-center px-4 font-bold" style="background:#25d366;color:#ffffff">
                        "WhatsApp"
                    </a>
                })}
                <a href="#order" class="flex-1 py-3 text-center text-lg font-extrabold"
                    style=format!("background:{};color:{};{}", accent, on_accent(&accent), t.button)>
                    {page.button_text().to_string()}
                </a>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_and_sections_complete() {
        assert_eq!(TEMPLATES.len(), 10);
        for key in LANDING_TEMPLATES {
            assert_eq!(template(key).key, key);
        }
        assert_eq!(template("bogus").key, "pop");
        for kind in [
            "topbar", "header", "hero", "countdown", "trust", "features", "problems", "specifications", "steps",
            "packages", "product_card", "collection", "numbers", "reviews", "video", "gallery", "comparison",
            "photo_story", "price", "note", "faq", "size_guide", "contact", "closing", "order_form", "footer",
        ] {
            assert!(is_section_kind(kind), "{kind}");
            assert!(!section_fields(kind).is_empty(), "{kind}");
        }
        assert!(default_sections().iter().any(|s| s.kind == "order_form"));
    }

    #[test]
    fn accent_and_links() {
        let mut p = LandingPage { template: "noir".into(), ..Default::default() };
        assert_eq!(accent_of(&p), "#c9a227");
        p.accent_colour = "#FFB703".into();
        assert_eq!(accent_of(&p), "#ffb703");
        assert_eq!(on_accent("#ffb703"), "#111111");
        assert_eq!(on_accent("#111111"), "#ffffff");
        assert_eq!(whatsapp_link("01712-345678"), "https://wa.me/8801712345678");
        assert_eq!(messenger_link("amar.bazar"), "https://m.me/amar.bazar");
        assert_eq!(messenger_link("https://m.me/x"), "https://m.me/x");
        assert_eq!(video_embed("https://youtu.be/abc123XYZ_0?t=4"), "https://www.youtube-nocookie.com/embed/abc123XYZ_0");
        assert_eq!(video_embed("https://example.com/v"), "");
        assert!(video_embed("https://www.facebook.com/watch/?v=123").contains("plugins/video.php"));
    }

    #[test]
    fn demo_content_fills_empty_fields() {
        let page = LandingPage::default();
        let s = LandingSection::new("faq");
        assert_eq!(item_rows(&page, &s).len(), 3);
        let mut off = page.clone();
        off.demo_content = false;
        assert!(item_rows(&off, &s).is_empty());
        let mut typed = LandingSection::new("faq");
        typed.data.insert("items".into(), "প্রশ্ন? | উত্তর".into());
        assert_eq!(item_rows(&off, &typed)[0][0], "প্রশ্ন?");
    }
}
