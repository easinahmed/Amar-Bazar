//! Types shared by the server and the browser. Ids are hex strings (also stored as string `_id` in
//! MongoDB), times are Unix milliseconds and money is whole taka, so one struct serves both sides.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OptionValue {
    pub label: String,
    pub hex: String,
    pub images: Vec<String>,
}

/// kind: "color" | "size" | "text".
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProductOption {
    pub name: String,
    pub kind: String,
    pub values: Vec<OptionValue>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Variant {
    pub id: String,
    pub attrs: BTreeMap<String, String>,
    pub label: String,
    pub sku: String,
    pub price: i64,
    pub original_price: i64,
    pub cost_price: i64,
    pub stock: i64,
    pub images: Vec<String>,
    #[serde(default = "yes")]
    pub is_active: bool,
}

impl Default for Variant {
    fn default() -> Self {
        Self {
            id: String::new(),
            attrs: BTreeMap::new(),
            label: String::new(),
            sku: String::new(),
            price: 0,
            original_price: 0,
            cost_price: 0,
            stock: 0,
            images: vec![],
            is_active: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Product {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description_en: String,
    pub description_bn: String,
    pub full_description_en: String,
    pub full_description_bn: String,
    pub category: String,
    pub subcategory: String,
    pub brand: String,
    pub price: i64,
    pub original_price: i64,
    /// What one unit costs the shop. Zeroed before a product reaches the storefront.
    pub cost_price: i64,
    pub stock: i64,
    pub images: Vec<String>,
    pub options: Vec<ProductOption>,
    pub variants: Vec<Variant>,
    pub colors: Vec<String>,
    pub sizes: Vec<String>,
    pub featured: bool,
    pub best_seller: bool,
    pub just_landed: bool,
    pub combo_deal: bool,
    pub pre_order: bool,
    #[serde(default = "yes")]
    pub is_active: bool,
    pub rating: f64,
    pub reviews: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Default for Product {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            slug: String::new(),
            description_en: String::new(),
            description_bn: String::new(),
            full_description_en: String::new(),
            full_description_bn: String::new(),
            category: String::new(),
            subcategory: String::new(),
            brand: String::new(),
            price: 0,
            original_price: 0,
            cost_price: 0,
            stock: 0,
            images: vec![],
            options: vec![],
            variants: vec![],
            colors: vec![],
            sizes: vec![],
            featured: false,
            best_seller: false,
            just_landed: false,
            combo_deal: false,
            pre_order: false,
            is_active: true,
            rating: 0.0,
            reviews: 0,
            created_at: 0,
            updated_at: 0,
        }
    }
}

impl Product {
    pub fn save(&self) -> i64 {
        (self.original_price - self.price).max(0)
    }
    pub fn save_pct(&self) -> i64 {
        if self.original_price <= 0 {
            0
        } else {
            (self.save() * 100 + self.original_price / 2) / self.original_price
        }
    }
    /// Storefront badge text, strongest first.
    pub fn tag(&self) -> &'static str {
        if self.pre_order {
            "PRE ORDER"
        } else if self.best_seller {
            "Best Selling"
        } else if self.just_landed {
            "New Arrival"
        } else {
            ""
        }
    }
    pub fn image(&self) -> Option<&str> {
        self.images.first().map(String::as_str)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Category {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub subcategories: Vec<String>,
    pub image: String,
    /// Placeholder picture for products without photos.
    pub emoji: String,
    pub show_in_nav: bool,
    pub sort: i64,
    #[serde(default = "yes")]
    pub is_active: bool,
    pub created_at: i64,
    /// Admin lists only; not stored.
    #[serde(skip_serializing_if = "is_zero")]
    pub product_count: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Default for Category {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            slug: String::new(),
            description: String::new(),
            subcategories: vec![],
            image: String::new(),
            emoji: String::new(),
            show_in_nav: true,
            sort: 0,
            is_active: true,
            created_at: 0,
            product_count: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Brand {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub slug: String,
    pub image: String,
    #[serde(default = "yes")]
    pub is_active: bool,
    pub created_at: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub product_count: i64,
}

impl Default for Brand {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), slug: String::new(), image: String::new(), is_active: true, created_at: 0, product_count: 0 }
    }
}

// ---------- orders ----------

pub const ORDER_STATUSES: [&str; 6] = ["pending", "confirmed", "Processing", "Shipped", "Delivered", "Cancelled"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OrderItem {
    pub product_id: String,
    pub name: String,
    pub image: String,
    pub price: i64,
    pub quantity: i64,
    pub size: String,
    pub color: String,
    pub variant_id: String,
    pub variant_label: String,
    pub sku: String,
    /// Unit cost at the time of sale; staff only.
    pub cost_price: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Shipping {
    pub full_name: String,
    pub phone: String,
    pub email: String,
    pub address: String,
    pub district: String,
    pub thana: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Actor {
    pub id: String,
    pub name: String,
    pub role: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StatusEvent {
    pub status: String,
    pub at: i64,
    pub by: Actor,
    pub reason: String,
}

/// bKash / Nagad paid by hand: staff check the Transaction ID and mark it verified.
/// Online gateways (phase 4) extend this.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PaymentInfo {
    pub status: String,
    pub transaction_id: String,
    pub number: String,
    pub verified_at: i64,
    pub verified_by: Actor,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CourierInfo {
    /// steadfast | pathao
    pub provider: String,
    pub consignment_id: String,
    pub tracking_code: String,
    /// Last status the courier reported (their wording).
    pub status: String,
    /// Cash the courier collects on delivery; 0 when already paid.
    pub cod_amount: i64,
    pub dispatched_at: i64,
    /// Pathao delivery area, chosen in the panel before dispatch.
    pub pathao_city_id: i64,
    pub pathao_zone_id: i64,
    pub pathao_area_id: i64,
    pub pathao_city_name: String,
    pub pathao_zone_name: String,
    pub pathao_area_name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Order {
    #[serde(rename = "_id")]
    pub id: String,
    pub order_id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub phone: String,
    /// Last 11 digits of the phone: groups one customer's orders.
    pub phone_digits: String,
    pub email: String,
    pub shipping: Shipping,
    pub items: Vec<OrderItem>,
    pub subtotal: i64,
    pub delivery_fee: i64,
    pub discount: i64,
    pub coupon_code: String,
    pub total: i64,
    pub status: String,
    pub payment_method: String,
    pub payment: Option<PaymentInfo>,
    pub notes: String,
    pub cancel_reason: String,
    pub staff_note: String,
    pub status_history: Vec<StatusEvent>,
    pub stock_reserved: bool,
    pub courier: CourierInfo,
    /// Optimistic lock: every save bumps it; a save from an older copy is refused.
    pub version: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Order {
    pub fn item_count(&self) -> i64 {
        self.items.iter().map(|i| i.quantity).sum()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomerStats {
    pub total_orders: i64,
    pub delivered: i64,
    pub cancelled: i64,
    pub total_spent: i64,
    pub last_order_at: i64,
}

// ---------- users & reviews ----------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PublicUser {
    pub id: String,
    pub full_name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    /// customer | moderator | admin
    pub role: String,
    pub is_active: bool,
    pub created_at: i64,
    /// Staff email notification preferences (Settings page).
    #[serde(default = "yes")]
    pub notify_new_order: bool,
    #[serde(default = "yes")]
    pub notify_task: bool,
    #[serde(default = "yes")]
    pub notify_message: bool,
}

impl Default for PublicUser {
    fn default() -> Self {
        Self {
            id: String::new(),
            full_name: String::new(),
            email: String::new(),
            phone: String::new(),
            address: String::new(),
            role: String::new(),
            is_active: false,
            created_at: 0,
            notify_new_order: true,
            notify_task: true,
            notify_message: true,
        }
    }
}

impl PublicUser {
    pub fn is_staff(&self) -> bool {
        self.role == "admin" || self.role == "moderator"
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Review {
    #[serde(rename = "_id")]
    pub id: String,
    pub product_id: String,
    pub product_name: String,
    pub user_id: String,
    pub reviewer_name: String,
    pub rating: i64,
    pub comment: String,
    pub images: Vec<String>,
    /// pending | approved | rejected
    pub status: String,
    pub created_at: i64,
}

// ---------- settings (payment gateways + shop) ----------

/// Credential field keys per gateway, in display order. Values are stored server-side only;
/// the client only ever sees them masked (see `mask_secret`).
pub const GATEWAY_FIELDS: [(&str, &[&str]); 3] = [
    ("bkash", &["app_key", "app_secret", "username", "password"]),
    ("nagad", &["merchant_id", "merchant_number", "private_key", "pg_public_key"]),
    ("sslcommerz", &["store_id", "store_password"]),
];

pub fn gateway_fields(gateway: &str) -> Option<&'static [&'static str]> {
    GATEWAY_FIELDS.iter().find(|(g, _)| *g == gateway).map(|(_, f)| *f)
}

/// "••••1234" — last four characters only; empty stays empty.
pub fn mask_secret(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() {
        return String::new();
    }
    let tail: String = v.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("••••{tail}")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GatewaySettings {
    pub enabled: bool,
    /// sandbox | live
    pub mode: String,
    /// checkout | landing | nowhere
    pub visibility: String,
    /// Credential key -> value. Masked in anything sent to the client; on save an empty or
    /// masked value means "keep the stored one".
    pub credentials: BTreeMap<String, String>,
    pub last_test_at: i64,
    /// Human-readable result of the last test-connection attempt.
    pub last_test_result: String,
}

impl Default for GatewaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: "sandbox".into(),
            visibility: "nowhere".into(),
            credentials: BTreeMap::new(),
            last_test_at: 0,
            last_test_result: String::new(),
        }
    }
}

/// Single document (`_id` = "payment") in `payment_settings`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PaymentSettings {
    #[serde(rename = "_id")]
    pub id: String,
    pub bkash: GatewaySettings,
    pub nagad: GatewaySettings,
    pub sslcommerz: GatewaySettings,
    /// full | delivery_charge — pay the whole order online, or only the delivery charge.
    pub pay_mode: String,
    /// Minutes before an unpaid online order expires (10–1440).
    pub unpaid_expiry_minutes: i64,
    pub updated_at: i64,
    pub updated_by: String,
}

impl Default for PaymentSettings {
    fn default() -> Self {
        Self {
            id: "payment".into(),
            bkash: GatewaySettings::default(),
            nagad: GatewaySettings::default(),
            sslcommerz: GatewaySettings::default(),
            pay_mode: "full".into(),
            unpaid_expiry_minutes: 60,
            updated_at: 0,
            updated_by: String::new(),
        }
    }
}

impl PaymentSettings {
    pub fn gateway(&self, name: &str) -> Option<&GatewaySettings> {
        match name {
            "bkash" => Some(&self.bkash),
            "nagad" => Some(&self.nagad),
            "sslcommerz" => Some(&self.sslcommerz),
            _ => None,
        }
    }
    pub fn gateway_mut(&mut self, name: &str) -> Option<&mut GatewaySettings> {
        match name {
            "bkash" => Some(&mut self.bkash),
            "nagad" => Some(&mut self.nagad),
            "sslcommerz" => Some(&mut self.sslcommerz),
            _ => None,
        }
    }
    /// Copy with every credential masked — the only form that may reach the client.
    pub fn masked(&self) -> Self {
        let mut out = self.clone();
        for g in [&mut out.bkash, &mut out.nagad, &mut out.sslcommerz] {
            for v in g.credentials.values_mut() {
                *v = mask_secret(v);
            }
        }
        out
    }
}

/// Single document (`_id` = "shop") in `shop_settings`: manual payment numbers + COD.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ShopSettings {
    #[serde(rename = "_id")]
    pub id: String,
    pub manual_bkash_number: String,
    pub manual_nagad_number: String,
    pub manual_instructions: String,
    #[serde(default = "yes")]
    pub cod_enabled: bool,
    pub cod_instructions: String,
    pub updated_at: i64,
    pub updated_by: String,
}

impl Default for ShopSettings {
    fn default() -> Self {
        Self {
            id: "shop".into(),
            manual_bkash_number: String::new(),
            manual_nagad_number: String::new(),
            manual_instructions: String::new(),
            cod_enabled: true,
            cod_instructions: String::new(),
            updated_at: 0,
            updated_by: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GatewayTestResult {
    pub gateway: String,
    pub ok: bool,
    pub message: String,
    pub tested_at: i64,
}

// ---------- courier (Steadfast / Pathao) + fraud check ----------

/// Credential field keys per courier provider, in display order. Like gateway credentials,
/// values live server-side only and reach the client masked.
pub const COURIER_FIELDS: [(&str, &[&str]); 2] = [
    ("steadfast", &["api_key", "secret_key"]),
    ("pathao", &["client_id", "client_secret", "username", "password", "store_id"]),
];

pub fn courier_fields(provider: &str) -> Option<&'static [&'static str]> {
    COURIER_FIELDS.iter().find(|(p, _)| *p == provider).map(|(_, f)| *f)
}

pub fn courier_name(provider: &str) -> &'static str {
    match provider {
        "steadfast" => "Steadfast",
        "pathao" => "Pathao",
        _ => "Courier",
    }
}

/// One document per provider in `courier_settings` (`_id` = provider key).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CourierSettings {
    #[serde(rename = "_id")]
    pub id: String,
    pub enabled: bool,
    pub is_default: bool,
    /// Credential key -> value. Masked in anything sent to the client; on save an empty or
    /// masked value means "keep the stored one".
    pub credentials: BTreeMap<String, String>,
    /// API base URL override; empty uses the provider's public API.
    pub base_url: String,
    /// Parcel weight sent to Pathao, kg.
    pub weight_kg: f64,
    pub last_test_at: i64,
    pub last_test_result: String,
    pub updated_at: i64,
    pub updated_by: String,
}

impl Default for CourierSettings {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: false,
            is_default: false,
            credentials: BTreeMap::new(),
            base_url: String::new(),
            weight_kg: 0.5,
            last_test_at: 0,
            last_test_result: String::new(),
            updated_at: 0,
            updated_by: String::new(),
        }
    }
}

impl CourierSettings {
    pub fn new(provider: &str) -> Self {
        Self { id: provider.to_string(), ..Default::default() }
    }
    /// Credential keys still missing a value.
    pub fn missing(&self) -> Vec<&'static str> {
        courier_fields(&self.id)
            .unwrap_or(&[])
            .iter()
            .copied()
            .filter(|f| self.credentials.get(*f).map(|v| v.trim().is_empty()).unwrap_or(true))
            .collect()
    }
    pub fn configured(&self) -> bool {
        self.enabled && self.missing().is_empty()
    }
    /// Copy with every credential masked — the only form that may reach the client.
    pub fn masked(&self) -> Self {
        let mut out = self.clone();
        for v in out.credentials.values_mut() {
            *v = mask_secret(v);
        }
        out
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CourierTestResult {
    pub provider: String,
    pub ok: bool,
    pub message: String,
    pub tested_at: i64,
}

/// A Pathao city / zone / area option.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PathaoPlace {
    pub id: i64,
    pub name: String,
}

/// Courier page: masked settings, dispatch tiles and the quick-dispatch list.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CourierOverview {
    pub settings: Vec<CourierSettings>,
    pub ready_to_ship: u64,
    pub sent_steadfast: u64,
    pub sent_pathao: u64,
    pub with_courier: u64,
    /// Confirmed / Processing orders waiting for dispatch, newest first.
    pub quick_dispatch: Vec<Order>,
}

/// One cached fraud check per phone per Dhaka day (`_id` = "phone:YYYY-MM-DD").
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FraudCheck {
    #[serde(rename = "_id")]
    pub id: String,
    /// Normalised phone (last 11 digits).
    pub phone: String,
    pub day: String,
    /// Safe | Call first | High risk
    pub verdict: String,
    pub reasons: Vec<String>,
    /// This shop's history for the phone.
    pub own_total: i64,
    pub own_delivered: i64,
    pub own_cancelled: i64,
    /// Delivered share of finished orders, percent; -1 when nothing has finished yet.
    pub success_pct: i64,
    /// What the courier fraud API said, when it could be asked.
    pub courier_detail: String,
    /// Where the verdict came from, e.g. ["own history", "steadfast"].
    pub sources: Vec<String>,
    pub checked_at: i64,
}

/// Formats ৳1,940.
pub fn tk(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}৳{out}", if n < 0 { "-" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_format() {
        assert_eq!(tk(0), "৳0");
        assert_eq!(tk(1940), "৳1,940");
        assert_eq!(tk(-50), "-৳50");
    }

    #[test]
    fn secrets_are_masked() {
        assert_eq!(mask_secret(""), "");
        assert_eq!(mask_secret("  abc1234 "), "••••1234");
        assert_eq!(mask_secret("xy"), "••••xy");
        let mut p = PaymentSettings::default();
        p.bkash.credentials.insert("app_secret".into(), "s3cr3t-value".into());
        assert_eq!(p.masked().bkash.credentials["app_secret"], "••••alue");
        assert_eq!(p.unpaid_expiry_minutes, 60);
        assert!(ShopSettings::default().cod_enabled);
    }

    #[test]
    fn courier_settings_mask_and_missing() {
        let mut s = CourierSettings::new("steadfast");
        assert_eq!(s.missing(), vec!["api_key", "secret_key"]);
        assert!(!s.configured());
        s.credentials.insert("api_key".into(), "key-1234".into());
        s.credentials.insert("secret_key".into(), "secret-9876".into());
        s.enabled = true;
        assert!(s.configured());
        let m = s.masked();
        assert_eq!(m.credentials["api_key"], "••••1234");
        assert_eq!(m.credentials["secret_key"], "••••9876");
        assert_eq!(CourierSettings::new("pathao").weight_kg, 0.5);
        assert!(courier_fields("bogus").is_none());
    }

    #[test]
    fn defaults_survive_missing_fields() {
        let p: Product = serde_json::from_str(r#"{"_id":"a","name":"x"}"#).unwrap();
        assert!(p.is_active);
        assert_eq!(p.save_pct(), 0);
        let p = Product { price: 1550, original_price: 1600, ..Default::default() };
        assert_eq!((p.save(), p.save_pct()), (50, 3));
    }
}
