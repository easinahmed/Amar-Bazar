//! Dashboard numbers in Asia/Dhaka time, ported from the original's aggregation pipelines.
//! Revenue counts every order that is not Cancelled, by its total. The previous period is the
//! same length, immediately before the window.
//! shortcut: computed in Rust over the orders loaded for the window; move to Mongo aggregation past ~100k orders.

use crate::api::dashboard::*;
use crate::model::{Order, Product};
use crate::rules::{dhaka_date, DAY_MS, DHAKA_OFFSET_MS};
use chrono::{Datelike, NaiveDate, Timelike};
use std::collections::{BTreeMap, HashMap};

pub struct Window {
    pub range: String,
    pub from: i64,
    pub to: i64,
    pub prev_from: i64,
    pub monthly: bool,
    pub keys: Vec<String>,
}

fn utc_ms(d: NaiveDate) -> i64 {
    d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis() - DHAKA_OFFSET_MS
}

pub fn window(range: &str, now: i64) -> Window {
    let today = chrono::DateTime::from_timestamp_millis(now + DHAKA_OFFSET_MS).unwrap().date_naive();
    let days = match range {
        "7d" => Some(7),
        "90d" => Some(90),
        "12m" => None,
        _ => Some(30),
    };
    let range = match days {
        Some(7) => "7d",
        Some(90) => "90d",
        None => "12m",
        _ => "30d",
    }
    .to_string();
    if let Some(d) = days {
        let to = utc_ms(today.succ_opt().unwrap());
        let from = to - d * DAY_MS;
        let keys = (0..d).map(|i| dhaka_date(from + i * DAY_MS)).collect();
        return Window { range, from, to, prev_from: from - d * DAY_MS, monthly: false, keys };
    }
    let first = today.with_day(1).unwrap();
    let month = |offset: i32| {
        let m0 = first.year() * 12 + first.month0() as i32 + offset;
        NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1).unwrap()
    };
    let keys = (-11..=0).map(|o| month(o).format("%Y-%m").to_string()).collect();
    Window { range, from: utc_ms(month(-11)), to: utc_ms(month(1)), prev_from: utc_ms(month(-23)), monthly: true, keys }
}

fn key_of(ms: i64, monthly: bool) -> String {
    let d = dhaka_date(ms);
    if monthly { d[..7].to_string() } else { d }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn kpi(value: f64, previous: f64, spark: Vec<f64>) -> Kpi {
    let change_pct = (previous != 0.0).then(|| round1((value - previous) / previous * 100.0));
    Kpi { value, previous, change_pct, spark }
}

#[derive(Default, Clone, Copy)]
struct Totals {
    revenue: i64,
    orders: i64,
    paid: i64,
    cancelled: i64,
}

impl Totals {
    fn add(&mut self, o: &Order) {
        self.orders += 1;
        if o.status == "Cancelled" {
            self.cancelled += 1;
        } else {
            self.paid += 1;
            self.revenue += o.total;
        }
    }
    fn aov(&self) -> f64 {
        if self.paid == 0 { 0.0 } else { (self.revenue as f64 / self.paid as f64).round() }
    }
    fn cancel_rate(&self) -> f64 {
        if self.orders == 0 { 0.0 } else { round1(self.cancelled as f64 * 100.0 / self.orders as f64) }
    }
}

/// `orders`: every order created before `win.to`. `products`: id -> product (for categories and low stock).
pub fn compute(win: &Window, orders: &[Order], products: &[Product], low_stock_at: i64) -> Analytics {
    let in_win: Vec<&Order> = orders.iter().filter(|o| o.created_at >= win.from && o.created_at < win.to).collect();
    let mut buckets: BTreeMap<String, Totals> = win.keys.iter().map(|k| (k.clone(), Totals::default())).collect();
    let mut prev = Totals::default();
    for o in orders {
        if o.created_at >= win.from && o.created_at < win.to {
            if let Some(b) = buckets.get_mut(&key_of(o.created_at, win.monthly)) {
                b.add(o);
            }
        } else if o.created_at >= win.prev_from && o.created_at < win.from {
            prev.add(o);
        }
    }
    let rows: Vec<Totals> = win.keys.iter().map(|k| buckets[k]).collect();
    let mut cur = Totals::default();
    for r in &rows {
        cur.revenue += r.revenue;
        cur.orders += r.orders;
        cur.paid += r.paid;
        cur.cancelled += r.cancelled;
    }

    // New vs returning customers by phone key; first order decides "new".
    let mut first_last: HashMap<&str, (i64, i64)> = HashMap::new();
    for o in orders.iter().filter(|o| !o.phone_digits.is_empty()) {
        let e = first_last.entry(o.phone_digits.as_str()).or_insert((o.created_at, o.created_at));
        e.0 = e.0.min(o.created_at);
        e.1 = e.1.max(o.created_at);
    }
    let (mut new, mut returning, mut prev_new) = (0, 0, 0);
    let mut new_by_key: HashMap<String, i64> = HashMap::new();
    for (first, last) in first_last.values() {
        if *first >= win.from {
            new += 1;
            *new_by_key.entry(key_of(*first, win.monthly)).or_default() += 1;
        } else if *last >= win.from {
            returning += 1;
        }
        if *first >= win.prev_from && *first < win.from {
            prev_new += 1;
        }
    }

    let by_id: HashMap<&str, &Product> = products.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut status: BTreeMap<String, i64> = BTreeMap::new();
    let mut top: HashMap<String, TopProduct> = HashMap::new();
    let mut cats: HashMap<String, (i64, i64)> = HashMap::new();
    let mut districts: HashMap<String, (i64, i64)> = HashMap::new();
    let mut payments: HashMap<String, (i64, i64)> = HashMap::new();
    let mut heat: BTreeMap<(u32, u32), i64> = BTreeMap::new();
    for o in &in_win {
        let s = if matches!(o.status.as_str(), "pending" | "confirmed") { "Pending" } else { o.status.as_str() };
        *status.entry(s.to_string()).or_default() += 1;
        let local = chrono::DateTime::from_timestamp_millis(o.created_at + DHAKA_OFFSET_MS).unwrap();
        *heat.entry((local.weekday().num_days_from_sunday(), local.hour())).or_default() += 1;
        if o.status == "Cancelled" {
            continue;
        }
        for i in &o.items {
            let line = i.price * i.quantity;
            let t = top.entry(i.product_id.clone()).or_insert_with(|| TopProduct { product_id: i.product_id.clone(), ..Default::default() });
            t.name = i.name.clone();
            t.image = i.image.clone();
            t.qty += i.quantity;
            t.revenue += line;
            let cat = by_id.get(i.product_id.as_str()).map(|p| p.category.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "Other".into());
            let c = cats.entry(cat).or_default();
            c.0 += line;
            c.1 += i.quantity;
        }
        if !o.shipping.district.is_empty() {
            let d = districts.entry(o.shipping.district.clone()).or_default();
            d.0 += 1;
            d.1 += o.total;
        }
        let m = if o.payment_method.is_empty() { "cash-on-delivery".to_string() } else { o.payment_method.clone() };
        let p = payments.entry(m).or_default();
        p.0 += 1;
        p.1 += o.total;
    }

    let mut top: Vec<_> = top.into_values().collect();
    top.sort_by(|a, b| b.revenue.cmp(&a.revenue).then(b.qty.cmp(&a.qty)));
    top.truncate(5);
    let mut categories: Vec<_> = cats.into_iter().map(|(name, (revenue, qty))| NamedTotal { name, orders: qty, revenue }).collect();
    categories.sort_by(|a, b| b.revenue.cmp(&a.revenue));
    let mut districts: Vec<_> = districts.into_iter().map(|(name, (orders, revenue))| NamedTotal { name, orders, revenue }).collect();
    districts.sort_by(|a, b| b.revenue.cmp(&a.revenue));
    districts.truncate(8);
    let mut payments: Vec<_> = payments.into_iter().map(|(name, (orders, revenue))| NamedTotal { name, orders, revenue }).collect();
    payments.sort_by(|a, b| b.revenue.cmp(&a.revenue));
    let mut status: Vec<_> = status.into_iter().map(|(name, orders)| NamedTotal { name, orders, revenue: 0 }).collect();
    status.sort_by(|a, b| b.orders.cmp(&a.orders));

    let mut low: Vec<_> = products.iter().filter(|p| p.is_active && p.stock <= low_stock_at).collect();
    low.sort_by(|a, b| a.stock.cmp(&b.stock).then(a.name.cmp(&b.name)));
    let mut recent: Vec<&Order> = orders.iter().collect();
    recent.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    Analytics {
        range: win.range.clone(),
        monthly: win.monthly,
        kpis: Kpis {
            revenue: kpi(cur.revenue as f64, prev.revenue as f64, rows.iter().map(|r| r.revenue as f64).collect()),
            orders: kpi(cur.orders as f64, prev.orders as f64, rows.iter().map(|r| r.orders as f64).collect()),
            aov: kpi(cur.aov(), prev.aov(), rows.iter().map(Totals::aov).collect()),
            new_customers: kpi(new as f64, prev_new as f64, win.keys.iter().map(|k| *new_by_key.get(k).unwrap_or(&0) as f64).collect()),
            cancel_rate: kpi(cur.cancel_rate(), prev.cancel_rate(), rows.iter().map(Totals::cancel_rate).collect()),
        },
        trend: win.keys.iter().zip(&rows).map(|(k, r)| TrendPoint { key: k.clone(), revenue: r.revenue, orders: r.orders }).collect(),
        status,
        top_products: top,
        categories,
        districts,
        payments,
        heatmap: heat.into_iter().map(|((dow, hour), orders)| HeatCell { dow, hour, orders }).collect(),
        new_customers: new,
        returning_customers: returning,
        low_stock: low.into_iter().take(8).map(|p| LowStock { id: p.id.clone(), name: p.name.clone(), image: p.images.first().cloned().unwrap_or_default(), stock: p.stock }).collect(),
        recent_orders: recent
            .into_iter()
            .take(6)
            .map(|o| RecentOrder { order_id: o.order_id.clone(), customer_name: o.customer_name.clone(), total: o.total, status: o.status.clone(), created_at: o.created_at })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::OrderItem;
    use crate::rules::dhaka_day_start;

    #[test]
    fn windows() {
        let now = dhaka_day_start("2026-12-28").unwrap() + 3600_000;
        let w = window("7d", now);
        assert_eq!(w.keys.first().unwrap(), "2026-12-22");
        assert_eq!(w.keys.last().unwrap(), "2026-12-28");
        assert_eq!(w.to - w.from, 7 * DAY_MS);
        let m = window("12m", now);
        assert_eq!((m.keys[0].as_str(), m.keys[11].as_str()), ("2026-01", "2026-12"));
        assert_eq!(window("bogus", now).range, "30d");
    }

    #[test]
    fn kpis_and_customers() {
        let now = dhaka_day_start("2026-12-28").unwrap() + 3600_000;
        let w = window("7d", now);
        let o = |at: i64, st: &str, total, phone: &str| Order {
            created_at: at,
            status: st.into(),
            total,
            phone_digits: phone.into(),
            items: vec![OrderItem { product_id: "p".into(), name: "P".into(), price: total, quantity: 1, ..Default::default() }],
            ..Default::default()
        };
        let orders = vec![
            o(w.from + 1000, "Delivered", 1000, "017"),
            o(w.from + 2000, "Cancelled", 500, "018"),
            o(w.prev_from + 1000, "Delivered", 400, "019"),
            o(w.from + 3000, "Processing", 600, "019"),
        ];
        let a = compute(&w, &orders, &[], 5);
        assert_eq!(a.kpis.revenue.value, 1600.0);
        assert_eq!(a.kpis.orders.value, 3.0);
        assert_eq!(a.kpis.revenue.change_pct, Some(300.0));
        assert_eq!(a.kpis.cancel_rate.value, 33.3);
        assert_eq!((a.new_customers, a.returning_customers), (2, 1));
        assert_eq!(a.top_products[0].revenue, 1600);
    }
}
