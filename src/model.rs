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
    pub provider: String,
    pub consignment_id: String,
    pub tracking_code: String,
    pub status: String,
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

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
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
    fn defaults_survive_missing_fields() {
        let p: Product = serde_json::from_str(r#"{"_id":"a","name":"x"}"#).unwrap();
        assert!(p.is_active);
        assert_eq!(p.save_pct(), 0);
        let p = Product { price: 1550, original_price: 1600, ..Default::default() };
        assert_eq!((p.save(), p.save_pct()), (50, 3));
    }
}
