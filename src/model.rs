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

/// Discount percent of `price` against `original`, rounded half-up; 0 when there
/// is no real discount. The one formula every badge (card, detail, combo) uses,
/// so a product never shows two different percents in two places.
pub fn discount_pct(price: i64, original: i64) -> i64 {
    if original <= 0 || price < 0 || original <= price {
        0
    } else {
        ((original - price) * 100 + original / 2) / original
    }
}

impl Product {
    pub fn save(&self) -> i64 {
        (self.original_price - self.price).max(0)
    }
    pub fn save_pct(&self) -> i64 {
        discount_pct(self.price, self.original_price)
    }
    /// Any variant (or the base price) is discounted.
    pub fn has_discount(&self) -> bool {
        self.save() > 0 || self.variants.iter().any(|v| v.is_active && v.original_price > v.price)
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
    /// Navbar section: "none" | "featured" | "combos". Featured/combos categories are
    /// pulled forward in the storefront menu (see ui::CategoryNav).
    #[serde(default = "none_section")]
    pub navbar_section: String,
    pub sort: i64,
    #[serde(default = "yes")]
    pub is_active: bool,
    pub created_at: i64,
    /// Admin lists only; not stored.
    #[serde(skip_serializing_if = "is_zero")]
    pub product_count: i64,
}

fn none_section() -> String {
    "none".into()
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
            navbar_section: "none".into(),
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


// ---------- combo deals ----------

/// One component of a combo. `name` / `variant_label` / `price` are snapshots refreshed
/// from the catalog whenever combos are read, so the saving shown is always current.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ComboItem {
    pub product_id: String,
    pub variant_id: String,
    pub qty: i64,
    pub name: String,
    pub variant_label: String,
    /// Unit price of the component (variant price when a variant is chosen).
    pub price: i64,
}

/// A bundle sold as one line item with its own price and stock (`combos` collection).
/// Component stock is not touched when a combo sells, matching the original panel.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Combo {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub slug: String,
    pub items: Vec<ComboItem>,
    pub price: i64,
    /// Sum of component prices x qty; computed server-side, never trusted from the client.
    pub separately_price: i64,
    /// Sum of component costs x qty; zeroed before a combo reaches the storefront.
    pub cost_price: i64,
    pub stock: i64,
    pub images: Vec<String>,
    pub description_en: String,
    pub description_bn: String,
    pub full_description_en: String,
    pub full_description_bn: String,
    #[serde(default = "yes")]
    pub is_active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Default for Combo {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            slug: String::new(),
            items: vec![],
            price: 0,
            separately_price: 0,
            cost_price: 0,
            stock: 0,
            images: vec![],
            description_en: String::new(),
            description_bn: String::new(),
            full_description_en: String::new(),
            full_description_bn: String::new(),
            is_active: true,
            created_at: 0,
            updated_at: 0,
        }
    }
}

impl Combo {
    pub fn save(&self) -> i64 {
        (self.separately_price - self.price).max(0)
    }
    pub fn save_pct(&self) -> i64 {
        discount_pct(self.price, self.separately_price)
    }
    pub fn image(&self) -> Option<&str> {
        self.images.first().map(String::as_str)
    }
}

// ---------- stock movements & SMS opt-outs ----------

/// One manual stock adjustment (`stock_movements` collection). Order-driven stock
/// changes are not logged here; the order itself is their record.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StockMovement {
    #[serde(rename = "_id")]
    pub id: String,
    pub product_id: String,
    pub product_name: String,
    pub variant_id: String,
    pub variant_label: String,
    /// Signed change actually applied (clamping at 0 included).
    pub delta: i64,
    pub stock_after: i64,
    pub reason: String,
    pub actor: Actor,
    pub created_at: i64,
}

/// A phone that must not receive SMS (`sms_opt_outs`, `_id` = normalised phone).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SmsOptOut {
    #[serde(rename = "_id")]
    pub id: String,
    pub phone: String,
    pub created_at: i64,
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
    /// Set when this line is a combo deal: the combo's id (`product_id` mirrors it).
    /// Stock for the line moves on the combo's own stock, not on its components.
    pub combo_id: String,
    /// What was inside the combo at the time of sale (packing reference).
    pub combo_items: Vec<ComboItem>,
}

impl OrderItem {
    pub fn is_combo(&self) -> bool {
        !self.combo_id.is_empty()
    }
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

/// How an order was paid. Manual bKash/Nagad: staff check the Transaction ID and mark
/// it verified (`status` unverified|verified). Online gateways (Phase 9) fill the rest:
/// `gateway` bkash|nagad|sslcommerz, `state` pending|paid|failed|expired, and on a
/// verified gateway payment `status` also becomes "verified" (paid amount in
/// `paid_amount`, which is the full total or only the delivery charge per settings).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PaymentInfo {
    pub status: String,
    pub transaction_id: String,
    pub number: String,
    pub verified_at: i64,
    pub verified_by: Actor,
    /// Online gateway key; empty for manual/COD.
    pub gateway: String,
    /// pending | paid | failed | expired; empty for manual/COD.
    pub state: String,
    /// Taka actually taken online (whole taka).
    pub paid_amount: i64,
    pub paid_at: i64,
    /// Unpaid online orders expire at this time (unix ms); 0 = not set.
    pub expires_at: i64,
    /// SSLCommerz risk flag from the validation response.
    pub risky: bool,
    /// Latest `payments` row id for this order.
    pub payment_id: String,
}

impl PaymentInfo {
    /// Online payment started but not settled (the expiry sweep's guard).
    pub fn online_pending(&self) -> bool {
        !self.gateway.is_empty() && self.state == "pending" && self.status != "verified"
    }
    pub fn online_unpaid(&self) -> bool {
        !self.gateway.is_empty() && matches!(self.state.as_str(), "pending" | "failed") && self.status != "verified"
    }
}

/// One online payment attempt (`payments` collection). A retry is a new row; the order
/// points at the latest via `PaymentInfo.payment_id`. `raw_summary` is a short,
/// secret-free digest of the last gateway response/callback for support.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Payment {
    #[serde(rename = "_id")]
    pub id: String,
    /// Public order id (ORD-...).
    pub order_id: String,
    /// bkash | nagad | sslcommerz
    pub gateway: String,
    /// sandbox | live, as configured when the attempt started.
    pub mode: String,
    /// Whole taka asked from the gateway.
    pub amount: i64,
    /// pending | paid | failed | expired
    pub status: String,
    /// Gateway reference used to look the attempt up on callback: bKash paymentID,
    /// Nagad paymentReferenceId, SSLCommerz tran_id.
    pub gateway_ref: String,
    /// Final gateway transaction id (bKash trxID, Nagad issuer ref, SSL bank_tran_id).
    pub gateway_txn_id: String,
    pub raw_summary: String,
    /// SSLCommerz val_id from IPN/success, needed for the validation API.
    pub val_id: String,
    pub risky: bool,
    pub paid_at: i64,
    pub expires_at: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Display name for a gateway key.
pub fn gateway_name(gateway: &str) -> &'static str {
    match gateway {
        "bkash" => "bKash",
        "nagad" => "Nagad",
        "sslcommerz" => "SSLCommerz",
        _ => "Online payment",
    }
}

/// One online gateway shoppers may pick: name + where it is shown, never credentials.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PublicGateway {
    pub gateway: String,
    pub name: String,
    /// checkout | landing
    pub visibility: String,
}

/// The shop settings subset checkout/landing may see: manual numbers, COD, pay mode
/// and the enabled+configured online gateways. No credentials, ever.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PublicShopSettings {
    pub manual_bkash_number: String,
    pub manual_nagad_number: String,
    pub manual_instructions: String,
    pub cod_enabled: bool,
    pub cod_instructions: String,
    /// full | delivery_charge
    pub pay_mode: String,
    pub gateways: Vec<PublicGateway>,
}

impl PublicShopSettings {
    pub fn gateways_for(&self, visibility: &str) -> Vec<PublicGateway> {
        self.gateways.iter().filter(|g| g.visibility == visibility).cloned().collect()
    }
}

/// Result of starting an online payment: send the shopper to `redirect_url`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StartPaymentResult {
    pub order_id: String,
    pub payment_id: String,
    pub gateway: String,
    pub amount: i64,
    pub redirect_url: String,
}

/// Payment state for the result page, account/track retry and the admin check button.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PaymentStateView {
    pub order_id: String,
    pub gateway: String,
    /// pending | paid | failed | expired | "" (no online payment)
    pub state: String,
    pub amount: i64,
    pub paid_amount: i64,
    pub transaction_id: String,
    pub risky: bool,
    pub expires_at: i64,
    pub message: String,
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
    /// Where the order came from: "" (storefront) | "landing:<slug>".
    #[serde(default)]
    pub source: String,
    /// Ad campaign / ad names from UTM parameters (landing pages).
    #[serde(default)]
    pub campaign: String,
    #[serde(default)]
    pub ad: String,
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
    /// Email confirmed via verification link (or Google sign-in).
    #[serde(default)]
    pub email_verified: bool,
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
            email_verified: false,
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

// ---------- finance (admin only) ----------

pub const FINANCE_ACCOUNT_TYPES: [&str; 5] = ["cash", "bkash", "nagad", "bank", "other"];
pub const FINANCE_ENTRY_TYPES: [&str; 3] = ["income", "expense", "transfer"];

/// Categories offered in the entry form; staff can also type their own.
pub const FINANCE_CATEGORIES: [&str; 14] = [
    "Sales", "Delivery charge", "Other income", "COGS", "Stock purchase", "Courier", "Rent", "Salary", "Marketing",
    "Packaging", "Utilities", "Transport", "Transfer", "Other expense",
];

/// Payment methods that can be mapped to a finance account for auto-booked sales.
/// "default" is the fallback for any method without its own mapping.
pub const FINANCE_PAYMENT_METHODS: [&str; 4] = ["cash-on-delivery", "bkash", "nagad", "default"];

/// One money pot (`finance_accounts`): cash box, bKash wallet, bank account...
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FinanceAccount {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    /// cash | bkash | nagad | bank | other
    #[serde(rename = "type")]
    pub kind: String,
    /// Balance before the first entry; entries move it from there.
    pub opening_balance: i64,
    pub archived: bool,
    pub created_at: i64,
    pub updated_at: i64,
    /// Computed on read (opening + entries); not trusted from the client.
    #[serde(skip_serializing_if = "is_zero")]
    pub balance: i64,
}

/// One money movement (`finance_entries`). Amount is always positive; `type` says
/// which way it moves. Transfers move between two accounts and are neither income
/// nor expense. Voided entries stay for the audit trail but count nowhere.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FinanceEntry {
    #[serde(rename = "_id")]
    pub id: String,
    /// income | expense | transfer
    #[serde(rename = "type")]
    pub entry_type: String,
    pub amount: i64,
    /// Empty only for non-cash auto entries (COGS): profit moves, no account does.
    pub account_id: String,
    /// Transfers only: where the money lands.
    pub to_account_id: String,
    pub category: String,
    /// When the money moved (Unix ms); may differ from when it was typed in.
    pub date_ms: i64,
    pub note: String,
    /// manual | order | stock
    pub source: String,
    /// Human order id (ORD-...) for order-sourced entries.
    pub order_id: String,
    /// sale | cogs | purchase | other — auto-booking idempotency is order_id + kind.
    pub kind: String,
    pub voided: bool,
    pub actor: Actor,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Single document (`_id` = "finance") in `finance_settings`: auto-booking switches.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FinanceSettings {
    #[serde(rename = "_id")]
    pub id: String,
    /// Book an income entry when an order is delivered.
    pub auto_book_sales: bool,
    /// Payment method -> finance account id the sale income lands in.
    pub sales_accounts: BTreeMap<String, String>,
    /// Book a COGS expense (item cost x qty) when an order is delivered.
    pub book_cogs: bool,
    /// Book a purchase expense when stock is increased by hand.
    pub book_stock_purchases: bool,
    /// Account stock purchases are paid from.
    pub stock_purchase_account_id: String,
    pub updated_at: i64,
    pub updated_by: String,
}

impl Default for FinanceSettings {
    fn default() -> Self {
        Self {
            id: "finance".into(),
            auto_book_sales: false,
            sales_accounts: BTreeMap::new(),
            book_cogs: false,
            book_stock_purchases: false,
            stock_purchase_account_id: String::new(),
            updated_at: 0,
            updated_by: String::new(),
        }
    }
}

impl FinanceSettings {
    /// Account a sale paid by `method` books into: its own mapping, else "default".
    pub fn sales_account(&self, method: &str) -> Option<&str> {
        self.sales_accounts
            .get(method)
            .filter(|a| !a.is_empty())
            .or_else(|| self.sales_accounts.get("default").filter(|a| !a.is_empty()))
            .map(String::as_str)
    }
}

// ---------- admin notifications (bell) ----------

/// One bell entry for the whole panel; `read_by` holds the staff ids who opened it.
/// `read` is computed for the signed-in staffer when listing, never stored true.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AdminNotification {
    #[serde(rename = "_id")]
    pub id: String,
    /// order | message | contact | task
    pub kind: String,
    pub title: String,
    pub body: String,
    /// Admin path to open, e.g. /admin/orders/<id>.
    pub link: String,
    pub read_by: Vec<String>,
    pub read: bool,
    pub created_at: i64,
}

// ---------- tasks ----------

pub const TASK_STATUSES: [&str; 4] = ["todo", "in_progress", "review", "done"];
pub const TASK_PRIORITIES: [&str; 3] = ["low", "medium", "high"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TaskChecklistItem {
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TaskComment {
    pub author_id: String,
    pub author_name: String,
    pub text: String,
    pub at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TaskActivity {
    /// created | status | assigned | edited | comment | checklist
    pub kind: String,
    pub actor: String,
    pub at: i64,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Task {
    #[serde(rename = "_id")]
    pub id: String,
    pub title: String,
    pub details: String,
    /// todo | in_progress | review | done
    pub status: String,
    /// low | medium | high
    pub priority: String,
    pub assignee_id: String,
    pub assignee_name: String,
    pub creator_id: String,
    pub creator_name: String,
    /// 0 = no due date. Start of the due day in Dhaka.
    pub due_at: i64,
    /// Linked order `_id` (empty = none) and its display code (ORD-...).
    pub order_id: String,
    pub order_code: String,
    pub checklist: Vec<TaskChecklistItem>,
    pub comments: Vec<TaskComment>,
    pub activity: Vec<TaskActivity>,
    pub version: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Task {
    pub fn is_open(&self) -> bool {
        self.status != "done"
    }
    /// Past its due day and not done. `now` is Unix ms.
    pub fn is_overdue(&self, now: i64) -> bool {
        self.is_open() && self.due_at > 0 && self.due_at + 24 * 3600 * 1000 <= now
    }
    pub fn checklist_done(&self) -> (usize, usize) {
        (self.checklist.iter().filter(|c| c.done).count(), self.checklist.len())
    }
}

// ---------- conversations (support chat + contact form) ----------

/// Single document (`_id` = "support") in `support_settings`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SupportSettings {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(default = "yes")]
    pub chat_enabled: bool,
    pub whatsapp_number: String,
    pub updated_at: i64,
    pub updated_by: String,
}

impl Default for SupportSettings {
    fn default() -> Self {
        Self { id: "support".into(), chat_enabled: true, whatsapp_number: String::new(), updated_at: 0, updated_by: String::new() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Conversation {
    #[serde(rename = "_id")]
    pub id: String,
    /// chat | contact
    pub kind: String,
    pub customer_name: String,
    pub phone: String,
    pub email: String,
    /// bn | en
    pub lang: String,
    pub subject: String,
    /// chat: waiting | active | ended; contact: new | replied | closed
    pub status: String,
    pub assigned_to: String,
    pub assigned_name: String,
    pub unread_staff: i64,
    pub unread_customer: i64,
    pub last_message: String,
    pub last_message_at: i64,
    /// Guest identity for the storefront widget. Blanked before any admin view.
    pub guest_token: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Conversation {
    /// A live chat nobody has touched for 24h gets ended by the lazy sweep.
    pub fn idle_expired(&self, now: i64) -> bool {
        self.kind == "chat" && matches!(self.status.as_str(), "waiting" | "active") && self.last_message_at > 0 && now - self.last_message_at > 24 * 3600 * 1000
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChatMessage {
    #[serde(rename = "_id")]
    pub id: String,
    pub conversation_id: String,
    /// customer | staff | system
    pub from: String,
    pub author_name: String,
    pub text: String,
    pub at: i64,
    pub read: bool,
    /// Contact reply stored but not emailed (no mail infra yet).
    pub unsent: bool,
}

// ---------- CMS + homepage sections ----------

/// One home hero slide. `word` is the big decorative word and `bg` a solid-colour
/// class from the allowlist in `content::SLIDE_BGS`; both keep the original look
/// when no `image` is uploaded.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HeroSlide {
    pub image: String,
    pub title_en: String,
    pub title_bn: String,
    pub subtitle_en: String,
    pub subtitle_bn: String,
    pub link: String,
    pub word: String,
    pub bg: String,
}

impl HeroSlide {
    pub fn title(&self) -> &str {
        if self.title_bn.trim().is_empty() { &self.title_en } else { &self.title_bn }
    }
    pub fn subtitle(&self) -> &str {
        if self.subtitle_bn.trim().is_empty() { &self.subtitle_en } else { &self.subtitle_bn }
    }
}

/// One edited CMS section (`site_content` collection, unique page + section).
/// `fields` keys are `<field>_en` / `<field>_bn`; the schema and defaults live in
/// `crate::content`, so a missing document simply means "show the defaults".
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SiteContentDoc {
    #[serde(rename = "_id")]
    pub id: String,
    pub page: String,
    pub section: String,
    pub fields: BTreeMap<String, String>,
    /// Only the home hero section carries slides.
    pub slides: Vec<HeroSlide>,
    pub updated_by: String,
    pub updated_at: i64,
}

/// An info page (`site_pages` collection): about, faq, privacy, ... Body is
/// markdown-ish (headings, bold, links, bullets), rendered by `content::render_markdown`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SitePage {
    #[serde(rename = "_id")]
    pub id: String,
    pub slug: String,
    pub title_en: String,
    pub title_bn: String,
    pub body_en: String,
    pub body_bn: String,
    #[serde(default = "yes")]
    pub published: bool,
    pub updated_by: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Default for SitePage {
    fn default() -> Self {
        Self {
            id: String::new(),
            slug: String::new(),
            title_en: String::new(),
            title_bn: String::new(),
            body_en: String::new(),
            body_bn: String::new(),
            published: true,
            updated_by: String::new(),
            created_at: 0,
            updated_at: 0,
        }
    }
}

impl SitePage {
    pub fn title(&self) -> &str {
        if self.title_bn.trim().is_empty() { &self.title_en } else { &self.title_bn }
    }
    pub fn body(&self) -> &str {
        if self.body_bn.trim().is_empty() { &self.body_en } else { &self.body_bn }
    }
}

/// One row of the home page (`homepage_sections` collection).
/// kind: "collection" (ref = featured | best_seller | just_landed | all) |
/// "category" (ref = category slug, comma list allowed, plus offer/certified/combo) |
/// "brand" (ref = brand slug) | "categories" | "brands" | "combos" (built-in rows).
/// layout: "row" | "big" | "grid". Non-empty `product_ids` curates the row by hand;
/// empty means automatic from kind + ref. Built-in rows can be disabled/reordered
/// but not deleted.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HomepageSection {
    #[serde(rename = "_id")]
    pub id: String,
    pub key: String,
    pub title_en: String,
    pub title_bn: String,
    pub kind: String,
    pub ref_slug: String,
    pub layout: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    pub product_ids: Vec<String>,
    pub sort: i64,
    pub builtin: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Default for HomepageSection {
    fn default() -> Self {
        Self {
            id: String::new(),
            key: String::new(),
            title_en: String::new(),
            title_bn: String::new(),
            kind: "category".into(),
            ref_slug: String::new(),
            layout: "row".into(),
            enabled: true,
            product_ids: vec![],
            sort: 0,
            builtin: false,
            created_at: 0,
            updated_at: 0,
        }
    }
}

impl HomepageSection {
    pub fn title(&self) -> &str {
        if self.title_bn.trim().is_empty() { &self.title_en } else { &self.title_bn }
    }
    /// "SEE ALL" target for the row, empty when there is nowhere sensible to go.
    pub fn href(&self) -> String {
        match self.kind.as_str() {
            "category" => {
                let first = self.ref_slug.split(',').next().unwrap_or("").trim();
                if first.is_empty() { String::new() } else { format!("/category/{first}") }
            }
            "collection" => "/category/all".into(),
            "combos" => "/category/combo".into(),
            _ => String::new(),
        }
    }
}

/// A homepage section with its products resolved server-side, for the storefront.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ResolvedSection {
    pub key: String,
    pub title: String,
    pub kind: String,
    pub layout: String,
    pub href: String,
    pub product_ids: Vec<String>,
    /// True when staff curated `product_ids` by hand (combos row then shows products).
    pub curated: bool,
}

// ---------- landing pages ----------

pub const LANDING_TEMPLATES: [&str; 16] = [
    "pop", "harvest", "emerald", "poster", "noir", "daylight", "electric", "festive", "cinema", "organic",
    // FB-ad archetype styles (layout + section order, not just colours).
    "fb_video", "problem_solution", "review_wall", "offer_blast", "minimal_order", "before_after",
];
pub const LANDING_STATUSES: [&str; 3] = ["draft", "live", "archived"];

/// One product offered on a landing page, with its per-page offer discount.
/// `name`/`image`/`price`/... are snapshots refreshed from the catalog on read
/// (like combo items), so the page always shows the live price.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingProduct {
    pub product_id: String,
    pub variant_id: String,
    /// percent | amount | none
    #[serde(default = "none_section")]
    pub discount_type: String,
    pub discount_value: i64,
    pub name: String,
    pub variant_label: String,
    pub image: String,
    pub price: i64,
    pub original_price: i64,
    pub stock: i64,
}

impl LandingProduct {
    /// Unit price after the page's offer discount; never below 0.
    pub fn discounted_price(&self) -> i64 {
        discounted(self.price, &self.discount_type, self.discount_value)
    }
    pub fn discount_per_unit(&self) -> i64 {
        (self.price - self.discounted_price()).max(0)
    }
}

/// percent: value% off (rounded); amount: value taka off; anything else: full price.
pub fn discounted(price: i64, discount_type: &str, discount_value: i64) -> i64 {
    let price = price.max(0);
    let off = match discount_type {
        "percent" => (price * discount_value.clamp(0, 100) + 50) / 100,
        "amount" => discount_value.max(0),
        _ => 0,
    };
    (price - off).max(0)
}

/// One builder block. `data` is a flat JSON object of string fields whose keys
/// depend on `kind` (see `crate::landing::section_fields`); repeatable rows live
/// in `items`, one per line as "Title | Text".
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingSection {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default = "yes")]
    pub visible: bool,
    pub data: BTreeMap<String, String>,
}

impl Default for LandingSection {
    fn default() -> Self {
        Self { kind: String::new(), visible: true, data: BTreeMap::new() }
    }
}

impl LandingSection {
    pub fn new(kind: &str) -> Self {
        Self { kind: kind.to_string(), visible: true, data: BTreeMap::new() }
    }
    pub fn get(&self, key: &str) -> &str {
        self.data.get(key).map(String::as_str).unwrap_or("")
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingContact {
    pub whatsapp: String,
    /// Full Messenger link or a page username.
    pub messenger: String,
    pub call: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingPayment {
    /// Manual bKash/Nagad numbers shown on the page; empty falls back to shop settings.
    pub bkash_number: String,
    pub nagad_number: String,
    #[serde(default = "yes")]
    pub cod_enabled: bool,
    /// Online gateways on this page (the gateway flow itself is Phase 9; flag only).
    pub online_enabled: bool,
}

impl Default for LandingPayment {
    fn default() -> Self {
        Self { bkash_number: String::new(), nagad_number: String::new(), cod_enabled: true, online_enabled: false }
    }
}

/// One ad landing page (`landing_pages` collection, slug unique).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingPage {
    #[serde(rename = "_id")]
    pub id: String,
    pub name: String,
    pub slug: String,
    pub template: String,
    /// draft | live | archived
    pub status: String,
    pub products: Vec<LandingProduct>,
    pub headline_en: String,
    pub headline_bn: String,
    pub subheadline_en: String,
    pub subheadline_bn: String,
    pub badge_en: String,
    pub badge_bn: String,
    pub button_text_en: String,
    pub button_text_bn: String,
    /// Hex like "#e63946"; empty keeps the template's accent.
    pub accent_colour: String,
    pub photos: Vec<String>,
    pub video_url: String,
    /// Unix ms; 0 = no countdown deadline.
    pub countdown_ends_at: i64,
    pub sections: Vec<LandingSection>,
    pub contact: LandingContact,
    pub payment: LandingPayment,
    pub meta_pixel_id: String,
    /// Conversions API token. Server-side only: masked in the admin API,
    /// blanked in the public API, and an empty/masked save keeps the stored one.
    pub capi_token: String,
    pub capi_test_code: String,
    /// Lets staff preview a draft at /lp/:slug?preview=<token> (staff session also required).
    pub preview_token: String,
    /// Fill empty section fields with demo content on the public page.
    #[serde(default = "yes")]
    pub demo_content: bool,
    /// Result of the last server-side CAPI event (server-owned).
    pub last_capi_at: i64,
    pub last_capi_status: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// Admin list only; computed on read, reset before storing.
    #[serde(skip_serializing_if = "is_zero")]
    pub views_30d: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub orders_30d: i64,
}

impl Default for LandingPage {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            slug: String::new(),
            template: "pop".into(),
            status: "draft".into(),
            products: vec![],
            headline_en: String::new(),
            headline_bn: String::new(),
            subheadline_en: String::new(),
            subheadline_bn: String::new(),
            badge_en: String::new(),
            badge_bn: String::new(),
            button_text_en: String::new(),
            button_text_bn: String::new(),
            accent_colour: String::new(),
            photos: vec![],
            video_url: String::new(),
            countdown_ends_at: 0,
            sections: vec![],
            contact: LandingContact::default(),
            payment: LandingPayment::default(),
            meta_pixel_id: String::new(),
            capi_token: String::new(),
            capi_test_code: String::new(),
            preview_token: String::new(),
            demo_content: true,
            last_capi_at: 0,
            last_capi_status: String::new(),
            created_at: 0,
            updated_at: 0,
            views_30d: 0,
            orders_30d: 0,
        }
    }
}

impl LandingPage {
    /// Bangla first (the ad audience), English when Bangla is empty.
    pub fn headline(&self) -> &str {
        pick(&self.headline_bn, &self.headline_en)
    }
    pub fn subheadline(&self) -> &str {
        pick(&self.subheadline_bn, &self.subheadline_en)
    }
    pub fn badge(&self) -> &str {
        pick(&self.badge_bn, &self.badge_en)
    }
    pub fn button_text(&self) -> &str {
        let b = pick(&self.button_text_bn, &self.button_text_en);
        if b.is_empty() { "অর্ডার করুন" } else { b }
    }
    pub fn is_live(&self) -> bool {
        self.status == "live"
    }
    /// Copy safe for the admin panel: CAPI token masked, never raw.
    pub fn masked(&self) -> Self {
        let mut out = self.clone();
        out.capi_token = mask_secret(&out.capi_token);
        out
    }
    /// Copy safe for shoppers: no token, no test code, no preview token.
    pub fn public(&self) -> Self {
        let mut out = self.clone();
        out.capi_token.clear();
        out.capi_test_code.clear();
        out.preview_token.clear();
        out.last_capi_status.clear();
        out.views_30d = 0;
        out.orders_30d = 0;
        out
    }
    /// Orders per 100 views over the list window; 0 when there were no views.
    pub fn conversion_pct(&self) -> f64 {
        if self.views_30d <= 0 {
            0.0
        } else {
            self.orders_30d as f64 * 100.0 / self.views_30d as f64
        }
    }
}

fn pick<'a>(bn: &'a str, en: &'a str) -> &'a str {
    if bn.trim().is_empty() { en } else { bn }
}

/// Aggregated view counter (`landing_views`): one row per page/day/campaign/ad,
/// bumped with `$inc` — never one document per hit.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingView {
    #[serde(rename = "_id")]
    pub id: String,
    pub page_id: String,
    /// Dhaka day, YYYY-MM-DD.
    pub day: String,
    pub campaign: String,
    pub ad: String,
    pub count: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingBreakdown {
    /// Campaign or ad name; "" shows as direct / no campaign.
    pub key: String,
    pub views: i64,
    pub orders: i64,
    pub revenue: i64,
}

impl LandingBreakdown {
    pub fn conversion_pct(&self) -> f64 {
        if self.views <= 0 { 0.0 } else { self.orders as f64 * 100.0 / self.views as f64 }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LandingStats {
    pub days: i64,
    pub views: i64,
    pub orders: i64,
    /// Non-cancelled order totals in the window.
    pub revenue: i64,
    pub by_campaign: Vec<LandingBreakdown>,
    pub by_ad: Vec<LandingBreakdown>,
}

impl LandingStats {
    pub fn conversion_pct(&self) -> f64 {
        if self.views <= 0 { 0.0 } else { self.orders as f64 * 100.0 / self.views as f64 }
    }
}

// ---------- notifications: push, SMS, email (Phase 10) ----------

/// One browser push subscription (`push_subscriptions`, endpoint unique). Guests have
/// an empty `customer_id`; `phone` (normalised) links a guest device to their orders.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PushSubscription {
    #[serde(rename = "_id")]
    pub id: String,
    pub endpoint: String,
    /// Browser ECDH public key, base64url uncompressed point.
    pub p256dh: String,
    /// Subscription auth secret, base64url.
    pub auth: String,
    pub customer_id: String,
    pub phone: String,
    /// Marketing campaigns may go to this device.
    #[serde(default = "yes")]
    pub offers_allowed: bool,
    /// Order-status updates may go to this device.
    #[serde(default = "yes")]
    pub order_updates: bool,
    /// bn | en — language for order-update messages.
    pub lang: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Default for PushSubscription {
    fn default() -> Self {
        Self {
            id: String::new(),
            endpoint: String::new(),
            p256dh: String::new(),
            auth: String::new(),
            customer_id: String::new(),
            phone: String::new(),
            offers_allowed: true,
            order_updates: true,
            lang: "bn".into(),
            created_at: 0,
            updated_at: 0,
        }
    }
}

/// One campaign send (`notification_campaigns`); counts fill in as the background
/// sender works. status: sending | done | failed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotificationCampaign {
    #[serde(rename = "_id")]
    pub id: String,
    /// push | sms | both
    pub channel: String,
    /// everyone | ordered | registered | guests | one
    pub audience: String,
    /// For audience "one": the normalised phone.
    pub audience_phone: String,
    pub title: String,
    pub message: String,
    pub link: String,
    pub picture: String,
    pub push_recipients: i64,
    pub sms_recipients: i64,
    pub push_sent: i64,
    pub push_failed: i64,
    pub sms_sent: i64,
    pub sms_failed: i64,
    pub status: String,
    pub sender: Actor,
    pub error: String,
    pub created_at: i64,
    pub finished_at: i64,
}

/// Notification settings, one document (`notification_settings`, `_id` = "notifications").
/// Secrets (BulkSMSBD key, SMTP password, VAPID private key) live server-side only:
/// `masked()` is the only form that may reach the client, and the VAPID private key
/// is blanked entirely there.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotificationSettings {
    #[serde(rename = "_id")]
    pub id: String,
    // Order-status push automation toggles, one per status.
    pub push_pending: bool,
    #[serde(default = "yes")]
    pub push_confirmed: bool,
    #[serde(default = "yes")]
    pub push_processing: bool,
    #[serde(default = "yes")]
    pub push_shipped: bool,
    #[serde(default = "yes")]
    pub push_delivered: bool,
    #[serde(default = "yes")]
    pub push_cancelled: bool,
    /// SMS the customer when their order ships (needs SMS configured below).
    pub sms_on_shipped: bool,
    // BulkSMSBD.
    pub sms_enabled: bool,
    pub bulksmsbd_api_key: String,
    pub bulksmsbd_sender_id: String,
    /// Estimated cost per SMS part in paisa, for the composer cost preview only.
    pub sms_cost_per_part_paisa: i64,
    // VAPID (self-generated on first use; private key never leaves the server).
    pub vapid_public_key: String,
    pub vapid_private_key: String,
    /// mailto: or https: contact in the VAPID JWT `sub` claim.
    pub vapid_subject: String,
    // SMTP email.
    pub email_enabled: bool,
    pub smtp_host: String,
    pub smtp_port: i64,
    pub smtp_user: String,
    pub smtp_password: String,
    pub smtp_from: String,
    pub smtp_from_name: String,
    pub updated_at: i64,
    pub updated_by: String,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            id: "notifications".into(),
            push_pending: false,
            push_confirmed: true,
            push_processing: true,
            push_shipped: true,
            push_delivered: true,
            push_cancelled: true,
            sms_on_shipped: false,
            sms_enabled: false,
            bulksmsbd_api_key: String::new(),
            bulksmsbd_sender_id: String::new(),
            sms_cost_per_part_paisa: 30,
            vapid_public_key: String::new(),
            vapid_private_key: String::new(),
            vapid_subject: String::new(),
            email_enabled: false,
            smtp_host: String::new(),
            smtp_port: 587,
            smtp_user: String::new(),
            smtp_password: String::new(),
            smtp_from: String::new(),
            smtp_from_name: String::new(),
            updated_at: 0,
            updated_by: String::new(),
        }
    }
}

impl NotificationSettings {
    pub fn push_for_status(&self, status: &str) -> bool {
        match status {
            "pending" => self.push_pending,
            "confirmed" => self.push_confirmed,
            "Processing" => self.push_processing,
            "Shipped" => self.push_shipped,
            "Delivered" => self.push_delivered,
            "Cancelled" => self.push_cancelled,
            _ => false,
        }
    }
    pub fn sms_configured(&self) -> bool {
        self.sms_enabled && !self.bulksmsbd_api_key.trim().is_empty() && !self.bulksmsbd_sender_id.trim().is_empty()
    }
    pub fn email_configured(&self) -> bool {
        self.email_enabled && !self.smtp_host.trim().is_empty() && !self.smtp_from.trim().is_empty()
    }
    /// Copy safe for the admin panel: API key / SMTP password masked, VAPID private
    /// key removed outright (the public key is meant to be shared).
    pub fn masked(&self) -> Self {
        let mut s = self.clone();
        s.bulksmsbd_api_key = mask_secret(&s.bulksmsbd_api_key);
        s.smtp_password = mask_secret(&s.smtp_password);
        s.vapid_private_key = String::new();
        s
    }
}

/// One email attempt (`email_logs`): the queue record and the audit trail.
/// status: sent | failed | unsent (email not configured — stored, never sent).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EmailLog {
    #[serde(rename = "_id")]
    pub id: String,
    pub to: String,
    pub subject: String,
    pub body: String,
    /// contact_reply | password_reset | email_verify | test | campaign
    pub kind: String,
    pub status: String,
    pub error: String,
    pub created_at: i64,
    pub sent_at: i64,
}

/// One emailed auth link (`auth_tokens`): only the SHA-256 hash of the token is
/// stored. kind: reset | verify. Single use, short expiry.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AuthToken {
    #[serde(rename = "_id")]
    pub id: String,
    pub user_id: String,
    pub email: String,
    pub kind: String,
    pub token_hash: String,
    pub expires_at: i64,
    pub used_at: i64,
    pub created_at: i64,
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
    fn combo_saving_and_defaults() {
        let c: Combo = serde_json::from_str(r#"{"_id":"c1","name":"Pack","price":900,"separately_price":1200}"#).unwrap();
        assert!(c.is_active);
        assert_eq!((c.save(), c.save_pct()), (300, 25));
        let c = Combo { price: 1500, separately_price: 1200, ..Default::default() };
        assert_eq!((c.save(), c.save_pct()), (0, 0));
        let cat: Category = serde_json::from_str(r#"{"_id":"a","name":"Honey"}"#).unwrap();
        assert_eq!(cat.navbar_section, "none");
        assert_eq!(Category::default().navbar_section, "none");
        let item = OrderItem { combo_id: "c1".into(), ..Default::default() };
        assert!(item.is_combo());
        assert!(!OrderItem::default().is_combo());
    }

    #[test]
    fn finance_defaults_and_mapping() {
        let a: FinanceAccount = serde_json::from_str(r#"{"_id":"a","name":"Cash","type":"cash"}"#).unwrap();
        assert_eq!((a.kind.as_str(), a.opening_balance, a.archived), ("cash", 0, false));
        let e: FinanceEntry = serde_json::from_str(r#"{"_id":"e","type":"income","amount":500}"#).unwrap();
        assert_eq!((e.entry_type.as_str(), e.amount, e.voided), ("income", 500, false));
        let mut s = FinanceSettings::default();
        assert!(!s.auto_book_sales && !s.book_cogs && !s.book_stock_purchases);
        assert_eq!(s.sales_account("bkash"), None);
        s.sales_accounts.insert("default".into(), "cash1".into());
        s.sales_accounts.insert("bkash".into(), "bk1".into());
        assert_eq!(s.sales_account("bkash"), Some("bk1"));
        assert_eq!(s.sales_account("cash-on-delivery"), Some("cash1"));
        s.sales_accounts.insert("nagad".into(), String::new());
        assert_eq!(s.sales_account("nagad"), Some("cash1"));
    }

    #[test]
    fn task_and_conversation_defaults() {
        let t: Task = serde_json::from_str(r#"{"_id":"t1","title":"Pack","status":"todo","due_at":1000}"#).unwrap();
        assert!(t.is_open() && t.is_overdue(1000 + 24 * 3600 * 1000));
        assert!(!t.is_overdue(1000));
        let done = Task { status: "done".into(), due_at: 1, ..Default::default() };
        assert!(!done.is_open() && !done.is_overdue(i64::MAX / 2));
        let t = Task { checklist: vec![TaskChecklistItem { text: "a".into(), done: true }, TaskChecklistItem::default()], ..Default::default() };
        assert_eq!(t.checklist_done(), (1, 2));
        assert!(SupportSettings::default().chat_enabled);
        let c: Conversation = serde_json::from_str(r#"{"_id":"c","kind":"chat","status":"waiting","last_message_at":1000}"#).unwrap();
        assert!(c.idle_expired(1000 + 24 * 3600 * 1000 + 1));
        assert!(!c.idle_expired(1000 + 3600 * 1000));
        let contact = Conversation { kind: "contact".into(), status: "new".into(), last_message_at: 1, ..Default::default() };
        assert!(!contact.idle_expired(i64::MAX / 2));
        let n: AdminNotification = serde_json::from_str(r#"{"_id":"n","kind":"order"}"#).unwrap();
        assert!(!n.read && n.read_by.is_empty());
    }

    #[test]
    fn landing_discounts_and_masking() {
        assert_eq!(discounted(1000, "percent", 10), 900);
        assert_eq!(discounted(999, "percent", 10), 899);
        assert_eq!(discounted(1000, "amount", 150), 850);
        assert_eq!(discounted(100, "amount", 500), 0);
        assert_eq!(discounted(1000, "none", 50), 1000);
        assert_eq!(discounted(1000, "percent", 500), 0);
        let p: LandingPage =
            serde_json::from_str(r#"{"_id":"l1","name":"Offer","capi_token":"EAAB-secret-1234","sections":[{"type":"hero"}]}"#).unwrap();
        assert_eq!((p.template.as_str(), p.status.as_str(), p.demo_content), ("pop", "draft", true));
        assert!(p.sections[0].visible && p.payment.cod_enabled);
        assert_eq!(p.masked().capi_token, "••••1234");
        let public = p.public();
        assert!(public.capi_token.is_empty() && public.preview_token.is_empty());
        let item = LandingProduct { price: 800, discount_type: "percent".into(), discount_value: 25, ..Default::default() };
        assert_eq!((item.discounted_price(), item.discount_per_unit()), (600, 200));
        let o: Order = serde_json::from_str(r#"{"_id":"o1"}"#).unwrap();
        assert!(o.source.is_empty() && o.campaign.is_empty() && o.ad.is_empty());
    }

    #[test]
    fn notification_settings_masking_and_defaults() {
        let mut s = NotificationSettings::default();
        assert!(s.push_shipped && !s.push_pending && !s.sms_on_shipped);
        assert_eq!(s.smtp_port, 587);
        assert!(!s.sms_configured() && !s.email_configured());
        s.bulksmsbd_api_key = "bulk-key-9876".into();
        s.smtp_password = "smtp-pass-4321".into();
        s.vapid_private_key = "vapid-private-secret".into();
        s.vapid_public_key = "vapid-public".into();
        let m = s.masked();
        assert_eq!(m.bulksmsbd_api_key, "••••9876");
        assert_eq!(m.smtp_password, "••••4321");
        assert!(m.vapid_private_key.is_empty());
        assert_eq!(m.vapid_public_key, "vapid-public");
        let sub: PushSubscription = serde_json::from_str(r#"{"_id":"s1","endpoint":"https://x"}"#).unwrap();
        assert!(sub.offers_allowed && sub.order_updates && sub.lang == "bn");
    }

    #[test]
    fn defaults_survive_missing_fields() {
        let p: Product = serde_json::from_str(r#"{"_id":"a","name":"x"}"#).unwrap();
        assert!(p.is_active);
        assert_eq!(p.save_pct(), 0);
        // Badge percent: half-up rounding, no discount / inverted prices = 0,
        // a 1-taka cut on 10000 rounds to 0 (badge hidden, strikethrough stays).
        assert_eq!(discount_pct(1940, 1990), 3);
        assert_eq!(discount_pct(850, 900), 6);
        assert_eq!(discount_pct(900, 850), 0);
        assert_eq!(discount_pct(9999, 10000), 0);
        assert_eq!(discount_pct(0, 0), 0);
        let p = Product { price: 1550, original_price: 1600, ..Default::default() };
        assert_eq!((p.save(), p.save_pct()), (50, 3));
    }
}
