//! Pure business rules ported from Flash-Shoe-Next (no I/O), shared by server and browser.

use crate::model::*;
use std::collections::{BTreeMap, HashSet};

// ---------- phone ----------

/// Comparable form of a Bangladeshi number: its last 11 digits ("01712345678"), Bangla digits
/// included. A 10-digit number typed without its leading 0 gets it back. "" when unusable.
pub fn phone_key(value: &str) -> String {
    let digits: String = value
        .chars()
        .filter_map(|c| match c {
            '0'..='9' => Some(c),
            '\u{09E6}'..='\u{09EF}' => char::from_digit(c as u32 - 0x09E6, 10),
            _ => None,
        })
        .collect();
    if digits.len() == 10 && digits.starts_with('1') {
        return format!("0{digits}");
    }
    if digits.len() >= 6 {
        digits[digits.len().saturating_sub(11)..].to_string()
    } else {
        String::new()
    }
}

/// Bangladeshi mobile: 01[3-9] + 8 digits, after normalising.
pub fn valid_mobile(value: &str) -> bool {
    let k = phone_key(value);
    k.len() == 11 && k.starts_with("01") && matches!(k.as_bytes()[2], b'3'..=b'9')
}

// ---------- pricing ----------

pub const FEE_INSIDE_DHAKA: i64 = 70;
pub const FEE_OUTSIDE_DHAKA: i64 = 130;

pub fn delivery_fee(district: &str) -> i64 {
    let d = district.trim().to_lowercase();
    if d == "dhaka" || d.starts_with("dhaka ") || d.contains("ঢাকা") {
        FEE_INSIDE_DHAKA
    } else {
        FEE_OUTSIDE_DHAKA
    }
}

/// Percentage coupons, by upper-case code.
pub fn coupon_discount(code: &str, subtotal: i64) -> i64 {
    let pct = match code.trim().to_uppercase().as_str() {
        "SAVE10" => 10,
        _ => 0,
    };
    ((subtotal * pct) as f64 / 100.0).round() as i64
}

pub const MAX_ITEM_QUANTITY: i64 = 50;
pub const MAX_ORDER_LINES: usize = 50;

// ---------- order status ----------

pub fn is_status(s: &str) -> bool {
    ORDER_STATUSES.contains(&s)
}

/// Forward moves may skip steps; a cancelled order can be reopened; Delivered is final.
pub fn allowed_next(from: &str) -> Vec<&'static str> {
    const OUT: [&str; 3] = ["Shipped", "Delivered", "Cancelled"];
    match from {
        "pending" => vec!["confirmed", "Processing", OUT[0], OUT[1], OUT[2]],
        "confirmed" => vec!["Processing", OUT[0], OUT[1], OUT[2]],
        "Processing" => OUT.to_vec(),
        "Shipped" => vec!["Delivered", "Cancelled"],
        "Cancelled" => vec!["Processing"],
        _ => vec![],
    }
}

pub fn check_transition(from: &str, to: &str) -> Result<(), String> {
    if !is_status(to) {
        return Err("Invalid order status".into());
    }
    if from != to && !allowed_next(from).contains(&to) {
        return Err(format!("An order that is {from} cannot be changed to {to}"));
    }
    Ok(())
}

/// Customers may cancel only before the order ships.
pub fn customer_can_cancel(status: &str) -> bool {
    matches!(status.to_lowercase().as_str(), "processing" | "pending" | "confirmed")
}

/// Admin list tab, from a stored status.
pub fn status_tab(status: &str) -> &'static str {
    match status {
        "Processing" | "pending" | "confirmed" => "processing",
        "Shipped" => "shipped",
        "Delivered" => "delivered",
        "Cancelled" => "cancelled",
        _ => "",
    }
}

pub fn tab_statuses(tab: &str) -> &'static [&'static str] {
    match tab {
        "processing" => &["Processing", "pending", "confirmed"],
        "shipped" => &["Shipped"],
        "delivered" => &["Delivered"],
        "cancelled" => &["Cancelled"],
        _ => &[],
    }
}

/// Stat filter tiles on the orders page. "today" filters by date, not status.
pub fn tile_statuses(tile: &str) -> &'static [&'static str] {
    match tile {
        "to_pack" => &["confirmed", "Processing"],
        "with_courier" => &["Shipped"],
        "reached" => &["Delivered"],
        "wont_deliver" => &["Cancelled"],
        _ => &[],
    }
}

/// Orders staff may hand to a courier.
pub fn dispatchable(status: &str) -> bool {
    matches!(status, "pending" | "confirmed" | "Processing")
}

// ---------- fraud check verdict ----------

/// Verdict from this shop's own history for one phone. Courier data can only make it
/// stricter (see server::courier). Returns (verdict, reasons in plain words).
pub fn fraud_verdict(total: i64, delivered: i64, cancelled: i64) -> (&'static str, Vec<String>) {
    let finished = delivered + cancelled;
    if total <= 0 {
        return ("Call first", vec!["No previous orders from this number in this shop.".into()]);
    }
    if finished == 0 {
        return ("Call first", vec![format!("{total} previous order(s), none delivered or cancelled yet.")]);
    }
    let pct = delivered * 100 / finished;
    let mut reasons = vec![format!("This shop: {delivered} delivered, {cancelled} cancelled ({pct}% delivered).")];
    if cancelled >= 2 && pct < 50 {
        reasons.push("Half or more of finished orders were cancelled.".into());
        return ("High risk", reasons);
    }
    if cancelled >= 4 && pct < 70 {
        reasons.push("Many cancellations on this number.".into());
        return ("High risk", reasons);
    }
    if delivered >= 1 && pct >= 80 {
        reasons.push("Most orders from this number are delivered.".into());
        return ("Safe", reasons);
    }
    if cancelled > 0 {
        reasons.push("Some cancellations — confirm by phone before shipping.".into());
    }
    ("Call first", reasons)
}

// ---------- Code 39 barcode (print labels) ----------

/// 12-unit patterns (wide element = 2 units, narrow = 1): 5 bars + 4 spaces, 3 of them wide.
fn code39_pattern(c: char) -> Option<&'static str> {
    Some(match c {
        '0' => "101001101101",
        '1' => "110100101011",
        '2' => "101100101011",
        '3' => "110110010101",
        '4' => "101001101011",
        '5' => "110100110101",
        '6' => "101100110101",
        '7' => "101001011011",
        '8' => "110100101101",
        '9' => "101100101101",
        'A' => "110101001011",
        'B' => "101101001011",
        'C' => "110110100101",
        'D' => "101011001011",
        'E' => "110101100101",
        'F' => "101101100101",
        'G' => "101010011011",
        'H' => "110101001101",
        'I' => "101101001101",
        'J' => "101011001101",
        'K' => "110101010011",
        'L' => "101101010011",
        'M' => "110110101001",
        'N' => "101011010011",
        'O' => "110101101001",
        'P' => "101101101001",
        'Q' => "101010110011",
        'R' => "110101011001",
        'S' => "101101011001",
        'T' => "101011011001",
        'U' => "110010101011",
        'V' => "100110101011",
        'W' => "110011010101",
        'X' => "100101101011",
        'Y' => "110010110101",
        'Z' => "100110110101",
        '-' => "100101011011",
        '.' => "110010101101",
        ' ' => "100110101101",
        '$' => "100100100101",
        '/' => "100100101001",
        '+' => "100101001001",
        '%' => "101001001001",
        '*' => "100101101101",
        _ => return None,
    })
}

/// Bar/space units for `text` with start/stop `*` and one space unit between characters.
/// Lowercase is uppercased; characters Code 39 cannot carry become `-`.
pub fn code39_units(text: &str) -> Vec<bool> {
    let mut out = vec![];
    let chars: Vec<char> = std::iter::once('*')
        .chain(text.chars().map(|c| c.to_ascii_uppercase()))
        .chain(std::iter::once('*'))
        .collect();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 {
            out.push(false);
        }
        let pattern = code39_pattern(*c).unwrap_or_else(|| code39_pattern('-').expect("dash pattern"));
        out.extend(pattern.chars().map(|b| b == '1'));
    }
    out
}

/// What a customer may see of their order: no costs, staff note, or who changed it and why.
pub fn customer_view(mut o: Order) -> Order {
    o.staff_note.clear();
    for i in &mut o.items {
        i.cost_price = 0;
    }
    for e in &mut o.status_history {
        e.by = Actor::default();
        e.reason.clear();
    }
    o
}

/// Tracking by order ID: progress only, never contact details.
pub fn public_view(o: Order) -> Order {
    let mut o = customer_view(o);
    o.customer_id.clear();
    o.customer_name.clear();
    o.phone.clear();
    o.phone_digits.clear();
    o.email.clear();
    o.notes.clear();
    o.shipping = Shipping { district: o.shipping.district, thana: o.shipping.thana, ..Default::default() };
    if let Some(p) = &mut o.payment {
        p.transaction_id.clear();
        p.number.clear();
        p.verified_by = Actor::default();
        p.payment_id.clear();
    }
    o
}

// ---------- text helpers ----------

pub fn clean(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

pub fn is_email(s: &str) -> bool {
    let s = s.trim();
    let Some((local, domain)) = s.split_once('@') else { return false };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !s.contains(char::is_whitespace) && s.len() <= 254
}

pub const MIN_PASSWORD: usize = 8;

/// Trimmed, case-insensitively unique, blanks dropped.
pub fn normalize_names(list: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    list.iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
        .collect()
}

/// Subcategories renamed in place (same length, entry replaced at the same index).
pub fn renamed(before: &[String], after: &[String]) -> Vec<(String, String)> {
    if before.len() != after.len() {
        return vec![];
    }
    let had: HashSet<_> = before.iter().map(|s| s.to_lowercase()).collect();
    let has: HashSet<_> = after.iter().map(|s| s.to_lowercase()).collect();
    before
        .iter()
        .zip(after)
        .filter(|(f, t)| {
            f != t && (f.eq_ignore_ascii_case(t) || (!has.contains(&f.to_lowercase()) && !had.contains(&t.to_lowercase())))
        })
        .map(|(f, t)| (f.clone(), t.clone()))
        .collect()
}

// ---------- products ----------

pub const MAX_OPTIONS: usize = 3;
pub const MAX_VALUES: usize = 30;
pub const MAX_VARIANTS: usize = 100;
pub const MAX_PHOTOS: usize = 8;

fn valid_hex(s: &str) -> bool {
    let h = s.strip_prefix('#').unwrap_or("");
    (h.len() == 3 || h.len() == 6) && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// "Black / 42": the variant's values in option order.
pub fn variant_label(options: &[ProductOption], attrs: &BTreeMap<String, String>) -> String {
    options.iter().filter_map(|o| attrs.get(&o.name)).filter(|v| !v.is_empty()).cloned().collect::<Vec<_>>().join(" / ")
}

/// Validates options and variants and derives label, colours, sizes, stock and price,
/// as the original product model's pre-validate hook does.
pub fn normalize_product(p: &mut Product) -> Result<(), String> {
    p.name = p.name.trim().to_string();
    if p.name.is_empty() {
        return Err("Product name is required".into());
    }
    if p.category.trim().is_empty() {
        return Err("Select a category".into());
    }
    if p.price < 0 || p.original_price < 0 || p.cost_price < 0 {
        return Err("Prices must be a number of 0 or more".into());
    }
    if p.original_price > 0 && p.original_price < p.price {
        return Err("Compare-at price must be higher than the selling price, or 0 for no discount".into());
    }
    p.stock = p.stock.max(0);
    let dedup = |imgs: &mut Vec<String>| {
        let mut seen = HashSet::new();
        imgs.retain(|u| !u.trim().is_empty() && seen.insert(u.clone()));
    };
    dedup(&mut p.images);
    if p.images.len() > MAX_PHOTOS {
        return Err(format!("A product can have at most {MAX_PHOTOS} photos"));
    }
    if p.options.len() > MAX_OPTIONS {
        return Err(format!("A product can have at most {MAX_OPTIONS} options"));
    }
    let mut names = HashSet::new();
    for o in &mut p.options {
        o.name = o.name.trim().to_string();
        if o.name.is_empty() || o.name.contains(['.', '$']) {
            return Err("Option names cannot be empty or contain \".\" or \"$\"".into());
        }
        if !names.insert(o.name.to_lowercase()) {
            return Err(format!("Option {} is listed twice", o.name));
        }
        if !["color", "size", "text"].contains(&o.kind.as_str()) {
            o.kind = "text".into();
        }
        if o.values.is_empty() || o.values.len() > MAX_VALUES {
            return Err(format!("{} needs 1 to {MAX_VALUES} values", o.name));
        }
        let mut labels = HashSet::new();
        for v in &mut o.values {
            v.label = v.label.trim().to_string();
            if v.label.is_empty() || !labels.insert(v.label.clone()) {
                return Err(format!("{} has an empty or duplicate value", o.name));
            }
            if !v.hex.is_empty() && !valid_hex(&v.hex) {
                return Err(format!("{} has an invalid colour code", v.label));
            }
            dedup(&mut v.images);
        }
    }
    if !p.variants.is_empty() {
        if p.options.is_empty() {
            return Err("Variants need at least one option".into());
        }
        if p.variants.len() > MAX_VARIANTS {
            return Err(format!("A product can have at most {MAX_VARIANTS} combinations"));
        }
        let mut combos = HashSet::new();
        let mut ids = HashSet::new();
        for v in &mut p.variants {
            if !v.id.is_empty() && !ids.insert(v.id.clone()) {
                return Err("Two combinations share one id".into());
            }
            for o in &p.options {
                let val = v.attrs.get(&o.name).ok_or(format!("Every combination needs a {}", o.name))?;
                if !o.values.iter().any(|x| &x.label == val) {
                    return Err(format!("{val} is not a {} value", o.name));
                }
            }
            if v.attrs.keys().any(|k| !p.options.iter().any(|o| &o.name == k)) {
                return Err("A combination uses an option the product does not have".into());
            }
            v.label = variant_label(&p.options, &v.attrs);
            let combo: Vec<_> = p.options.iter().map(|o| v.attrs[&o.name].clone()).collect();
            if !combos.insert(combo) {
                return Err(format!("Combination {} is listed twice", v.label));
            }
            if v.price < 0 || v.original_price < 0 || v.cost_price < 0 {
                return Err("Prices must be a number of 0 or more".into());
            }
            if v.original_price > 0 && v.original_price < v.price {
                return Err("Variant compare-at price must be higher than its selling price, or 0".into());
            }
            v.stock = v.stock.max(0);
            dedup(&mut v.images);
        }
    }
    let values_of = |kind: &str| -> Vec<String> {
        p.options.iter().filter(|o| o.kind == kind).flat_map(|o| o.values.iter().map(|v| v.label.clone())).collect()
    };
    p.colors = values_of("color");
    p.sizes = values_of("size");
    derive_variant_totals(p);
    if p.slug.is_empty() {
        p.slug = slugify(&p.name);
    }
    Ok(())
}

/// With variants: stock is their sum, price the cheapest active one's.
pub fn derive_variant_totals(p: &mut Product) {
    if p.variants.is_empty() {
        return;
    }
    p.stock = p.variants.iter().map(|v| v.stock).sum();
    let active: Vec<_> = p.variants.iter().filter(|v| v.is_active).collect();
    let pool = if active.is_empty() { p.variants.iter().collect() } else { active };
    if let Some(c) = pool.into_iter().min_by_key(|v| v.price) {
        p.price = c.price;
        p.original_price = c.original_price;
    }
}

/// What a shopper may see: never what a product costs the shop.
pub fn public_product(mut p: Product) -> Product {
    p.cost_price = 0;
    for v in &mut p.variants {
        v.cost_price = 0;
    }
    p
}

// ---------- CSV ----------

/// Spreadsheet-safe cell: formula-looking text gets a leading apostrophe; quotes doubled.
pub fn csv_cell(value: &str) -> String {
    let mut t = value.to_string();
    let numeric = t.trim_start_matches(['+', '-']).replacen('.', "", 1).chars().all(|c| c.is_ascii_digit()) && t.len() > 1;
    if t.starts_with(['=', '+', '-', '@', '\t', '\r']) && !numeric {
        t.insert(0, '\'');
    }
    if t.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", t.replace('"', "\"\""))
    } else {
        t
    }
}

pub const CSV_HEADER: [&str; 19] = [
    "Order ID", "Date (Dhaka)", "Status", "Customer", "Phone", "Email", "Address", "Thana", "District", "Items",
    "Quantity", "Subtotal", "Delivery fee", "Discount", "Total", "Payment", "Courier", "Customer note", "Staff note",
];

pub fn csv_line(cells: &[String]) -> String {
    cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",") + "\r\n"
}

pub fn order_csv_row(o: &Order) -> Vec<String> {
    let items = o
        .items
        .iter()
        .map(|i| {
            let var = [i.size.as_str(), i.color.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
            if var.is_empty() { format!("{} x{}", i.name, i.quantity) } else { format!("{} ({var}) x{}", i.name, i.quantity) }
        })
        .collect::<Vec<_>>()
        .join("; ");
    vec![
        o.order_id.clone(),
        dhaka_datetime(o.created_at),
        o.status.clone(),
        o.shipping.full_name.clone(),
        o.shipping.phone.clone(),
        o.shipping.email.clone(),
        o.shipping.address.clone(),
        o.shipping.thana.clone(),
        o.shipping.district.clone(),
        items,
        o.item_count().to_string(),
        o.subtotal.to_string(),
        o.delivery_fee.to_string(),
        o.discount.to_string(),
        o.total.to_string(),
        o.payment_method.clone(),
        o.courier.provider.clone(),
        o.notes.clone(),
        o.staff_note.clone(),
    ]
}

// ---------- Dhaka time (UTC+6, no DST) ----------

pub const DHAKA_OFFSET_MS: i64 = 6 * 3600 * 1000;
pub const DAY_MS: i64 = 24 * 3600 * 1000;

/// "YYYY-MM-DD" in Dhaka -> the UTC millisecond it starts.
pub fn dhaka_day_start(s: &str) -> Option<i64> {
    let d = chrono::NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()?;
    Some(d.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis() - DHAKA_OFFSET_MS)
}

/// "2026-10-24 00:30" in Dhaka time.
pub fn dhaka_datetime(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms + DHAKA_OFFSET_MS).map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

pub fn dhaka_date(ms: i64) -> String {
    dhaka_datetime(ms).chars().take(10).collect()
}

/// Start of the Dhaka day containing `ms`, as a UTC millisecond.
pub fn dhaka_day_floor(ms: i64) -> i64 {
    (ms + DHAKA_OFFSET_MS).div_euclid(DAY_MS) * DAY_MS - DHAKA_OFFSET_MS
}

/// Start of the Dhaka month containing `ms`, as a UTC millisecond.
pub fn dhaka_month_floor(ms: i64) -> i64 {
    use chrono::Datelike;
    let d = chrono::DateTime::from_timestamp_millis(ms + DHAKA_OFFSET_MS).map(|d| d.date_naive());
    match d {
        Some(d) => {
            let first = chrono::NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d);
            first.and_hms_opt(0, 0, 0).map(|t| t.and_utc().timestamp_millis() - DHAKA_OFFSET_MS).unwrap_or(ms)
        }
        None => ms,
    }
}

// ---------- inventory & customer risk ----------

/// "out" (0 or less) | "low" (1..=low_at) | "in".
pub fn stock_status(stock: i64, low_at: i64) -> &'static str {
    if stock <= 0 {
        "out"
    } else if stock <= low_at {
        "low"
    } else {
        "in"
    }
}

/// (value at cost, cost missing?) for one product. A variant without its own cost
/// falls back to the product cost; stock held with no cost anywhere flags missing,
/// so the inventory total is never silently understated.
pub fn product_stock_value(p: &Product) -> (i64, bool) {
    if p.variants.is_empty() {
        return (p.stock.max(0) * p.cost_price.max(0), p.stock > 0 && p.cost_price <= 0);
    }
    let mut value = 0;
    let mut missing = false;
    for v in &p.variants {
        let cost = if v.cost_price > 0 { v.cost_price } else { p.cost_price };
        value += v.stock.max(0) * cost.max(0);
        missing |= v.stock > 0 && cost <= 0;
    }
    (value, missing)
}

/// True when the product has stock but no usable cost price (products-page tile).
pub fn product_missing_cost(p: &Product) -> bool {
    product_stock_value(p).1 || (p.stock <= 0 && p.cost_price <= 0 && p.variants.iter().all(|v| v.cost_price <= 0))
}

/// Cancelled share of finished orders, percent; -1 when nothing has finished yet.
pub fn risk_pct(delivered: i64, cancelled: i64) -> i64 {
    let finished = delivered + cancelled;
    if finished <= 0 {
        -1
    } else {
        (cancelled.max(0) * 100 + finished / 2) / finished
    }
}

/// Risky segment: at least one cancellation and half or more of finished orders cancelled.
pub fn is_risky(delivered: i64, cancelled: i64) -> bool {
    cancelled > 0 && risk_pct(delivered, cancelled) >= 50
}


// ---------- notifications (Phase 10) ----------

/// SMS billing parts: (parts, is_unicode). GSM-7 text fits 160 chars in one part
/// (153 per part when concatenated); anything else (Bangla included) is Unicode:
/// 70 in one part, 67 per concatenated part. Characters counted as Unicode scalars.
pub fn sms_parts(message: &str) -> (i64, bool) {
    let gsm = message.chars().all(|c| {
        c.is_ascii_graphic() || c == ' ' || c == '\n' || c == '\r'
            || "£¥èéùìòÇØøÅåΔΦΓΛΩΠΨΣΘΞÆæßÉ¤¡ÄÖÑÜ§¿äöñüà".contains(c)
    });
    let len = message.chars().count() as i64;
    if len == 0 {
        return (0, !gsm);
    }
    let parts = if gsm {
        if len <= 160 { 1 } else { (len + 152) / 153 }
    } else if len <= 70 {
        1
    } else {
        (len + 66) / 67
    };
    (parts, !gsm)
}

/// (title, body) for the order-status push, in the subscriber's language.
pub fn order_status_message(status: &str, order_id: &str, bn: bool) -> (String, String) {
    let (en_t, bn_t, en_b, bn_b) = match status {
        "pending" => ("Order received", "অর্ডার পেয়েছি", "We received your order", "আপনার অর্ডারটি পেয়েছি"),
        "confirmed" => ("Order confirmed", "অর্ডার নিশ্চিত", "Your order is confirmed", "আপনার অর্ডার নিশ্চিত করা হয়েছে"),
        "Processing" => ("Order processing", "অর্ডার প্রসেসিং", "We are packing your order", "আপনার অর্ডার প্যাক করা হচ্ছে"),
        "Shipped" => ("Order shipped", "অর্ডার পাঠানো হয়েছে", "Your order is on its way", "আপনার অর্ডার রওনা দিয়েছে"),
        "Delivered" => ("Order delivered", "ডেলিভারি সম্পন্ন", "Your order was delivered. Thank you!", "আপনার অর্ডার ডেলিভারি সম্পন্ন। ধন্যবাদ!"),
        "Cancelled" => ("Order cancelled", "অর্ডার বাতিল", "Your order was cancelled", "আপনার অর্ডার বাতিল করা হয়েছে"),
        _ => ("Order update", "অর্ডার আপডেট", "Your order status changed", "আপনার অর্ডারের অবস্থা বদলেছে"),
    };
    if bn {
        (bn_t.to_string(), format!("{bn_b} ({order_id})"))
    } else {
        (en_t.to_string(), format!("{en_b} ({order_id})"))
    }
}

/// SMS text for a shipped order, with the courier tracking code when there is one.
pub fn shipped_sms(order_id: &str, tracking: &str, bn: bool) -> String {
    match (bn, tracking.trim().is_empty()) {
        (true, true) => format!("Amar Bazar: আপনার অর্ডার {order_id} পাঠানো হয়েছে। শীঘ্রই পৌঁছাবে ইনশাআল্লাহ।"),
        (true, false) => format!("Amar Bazar: আপনার অর্ডার {order_id} পাঠানো হয়েছে। ট্র্যাকিং: {tracking}"),
        (false, true) => format!("Amar Bazar: Your order {order_id} has been shipped and will arrive soon."),
        (false, false) => format!("Amar Bazar: Your order {order_id} has been shipped. Tracking: {tracking}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sms_part_counting() {
        assert_eq!(sms_parts(""), (0, false));
        assert_eq!(sms_parts(&"a".repeat(160)), (1, false));
        assert_eq!(sms_parts(&"a".repeat(161)), (2, false));
        assert_eq!(sms_parts(&"a".repeat(306)), (2, false));
        assert_eq!(sms_parts(&"a".repeat(307)), (3, false));
        assert_eq!(sms_parts(&"ক".repeat(70)), (1, true));
        assert_eq!(sms_parts(&"ক".repeat(71)), (2, true));
        assert_eq!(sms_parts("Offer 50% off!"), (1, false));
        assert!(order_status_message("Shipped", "ORD-1", true).1.contains("ORD-1"));
        assert!(shipped_sms("ORD-1", "TRK9", false).contains("TRK9"));
    }

    #[test]
    fn phones() {
        assert_eq!(phone_key("+880 1712-345678"), "01712345678");
        assert_eq!(phone_key("১৭১২৩৪৫৬৭৮"), "01712345678");
        assert_eq!(phone_key("12"), "");
        assert!(valid_mobile("01912345678"));
        assert!(!valid_mobile("01212345678"));
    }

    #[test]
    fn transitions() {
        assert!(check_transition("Processing", "Shipped").is_ok());
        assert!(check_transition("Delivered", "Cancelled").is_err());
        assert!(check_transition("Cancelled", "Processing").is_ok());
        assert!(check_transition("Processing", "Bogus").is_err());
        assert!(check_transition("Shipped", "Shipped").is_ok());
    }

    #[test]
    fn pricing() {
        assert_eq!(delivery_fee(" dhaka "), 70);
        assert_eq!(delivery_fee("Khulna"), 130);
        assert_eq!(coupon_discount("save10", 1555), 156);
        assert_eq!(coupon_discount("nope", 1000), 0);
    }

    #[test]
    fn csv_safety() {
        assert_eq!(csv_cell("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(csv_cell("+8801712345678"), "+8801712345678");
        assert_eq!(csv_cell("a,\"b\""), "\"a,\"\"b\"\"\"");
    }

    #[test]
    fn dhaka_time() {
        let start = dhaka_day_start("2026-10-24").unwrap();
        assert_eq!(dhaka_datetime(start), "2026-10-24 00:00");
        assert!(dhaka_day_start("2026-02-30").is_none());
        assert_eq!(dhaka_day_floor(start + 5 * 3600 * 1000), start);
        assert_eq!(dhaka_day_floor(start - 1), start - DAY_MS);
    }

    #[test]
    fn fraud_verdicts() {
        assert_eq!(fraud_verdict(0, 0, 0).0, "Call first");
        assert_eq!(fraud_verdict(2, 0, 0).0, "Call first");
        assert_eq!(fraud_verdict(5, 5, 0).0, "Safe");
        assert_eq!(fraud_verdict(10, 8, 2).0, "Safe");
        assert_eq!(fraud_verdict(3, 1, 2).0, "High risk");
        assert_eq!(fraud_verdict(10, 6, 4).0, "High risk");
        assert_eq!(fraud_verdict(4, 3, 1).0, "Call first");
    }

    #[test]
    fn code39_shape() {
        // Every pattern: 12 units, 9 runs, exactly 3 wide (2-unit) elements.
        for c in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*".chars() {
            let p = code39_pattern(c).unwrap();
            assert_eq!(p.len(), 12, "{c}");
            let runs: Vec<usize> = p.as_bytes().chunk_by(|a, b| a == b).map(|r| r.len()).collect();
            assert_eq!(runs.len(), 9, "{c}: {p}");
            assert_eq!(runs.iter().filter(|r| **r == 2).count(), 3, "{c}: {p}");
            assert!(p.starts_with('1') && p.ends_with('1'), "{c}");
        }
        // "*A*": 3 chars x 12 units + 2 inter-character spaces.
        let units = code39_units("a");
        assert_eq!(units.len(), 38);
        assert!(units[0] && *units.last().unwrap());
        assert_eq!(code39_units("ORD-1").len(), 7 * 12 + 6);
        assert!(dispatchable("confirmed") && !dispatchable("Shipped"));
    }

    #[test]
    fn subcategory_renames() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(renamed(&s(&["Tea", "Coffee"]), &s(&["Green Tea", "Coffee"])), vec![("Tea".into(), "Green Tea".into())]);
        assert!(renamed(&s(&["Tea"]), &s(&["Tea", "X"])).is_empty());
        assert_eq!(normalize_names(&s(&[" a ", "A", "", "b"])), s(&["a", "b"]));
    }

    #[test]
    fn product_variants() {
        let mut p = Product {
            name: "Shoe".into(),
            category: "shoes".into(),
            options: vec![ProductOption {
                name: "Size".into(),
                kind: "size".into(),
                values: vec![OptionValue { label: "40".into(), ..Default::default() }, OptionValue { label: "41".into(), ..Default::default() }],
            }],
            variants: vec![
                Variant { id: "a".into(), attrs: [("Size".into(), "40".into())].into(), price: 900, stock: 2, ..Default::default() },
                Variant { id: "b".into(), attrs: [("Size".into(), "41".into())].into(), price: 800, stock: 3, ..Default::default() },
            ],
            ..Default::default()
        };
        normalize_product(&mut p).unwrap();
        assert_eq!((p.stock, p.price, p.sizes.len(), p.slug.as_str()), (5, 800, 2, "shoe"));
        assert_eq!(p.variants[0].label, "40");
        p.variants[1].attrs.insert("Size".into(), "40".into());
        assert!(normalize_product(&mut p).unwrap_err().contains("twice"));
    }

    #[test]
    fn inventory_and_risk_math() {
        assert_eq!(stock_status(0, 5), "out");
        assert_eq!(stock_status(5, 5), "low");
        assert_eq!(stock_status(6, 5), "in");
        let plain = Product { stock: 10, cost_price: 80, ..Default::default() };
        assert_eq!(product_stock_value(&plain), (800, false));
        let no_cost = Product { stock: 3, ..Default::default() };
        assert_eq!(product_stock_value(&no_cost), (0, true));
        assert!(product_missing_cost(&no_cost));
        let with_variants = Product {
            cost_price: 50,
            variants: vec![
                Variant { stock: 2, cost_price: 70, ..Default::default() },
                Variant { stock: 4, cost_price: 0, ..Default::default() },
            ],
            ..Default::default()
        };
        assert_eq!(product_stock_value(&with_variants), (2 * 70 + 4 * 50, false));
        assert_eq!(risk_pct(0, 0), -1);
        assert_eq!(risk_pct(3, 1), 25);
        assert_eq!(risk_pct(1, 1), 50);
        assert!(is_risky(1, 1));
        assert!(!is_risky(3, 1));
        assert!(!is_risky(0, 0));
        let mid = dhaka_day_start("2026-12-29").unwrap() + 12 * 3600 * 1000;
        assert_eq!(dhaka_month_floor(mid), dhaka_day_start("2026-12-01").unwrap());
    }
}
