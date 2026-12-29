use super::*;
use crate::api::dashboard::*;
use crate::model::tk;

const RANGES: [(&str, &str, &str); 4] = [("7d", "7 days", "৭ দিন"), ("30d", "30 days", "৩০ দিন"), ("90d", "90 days", "৯০ দিন"), ("12m", "12 months", "১২ মাস")];
const DAYS_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const DAYS_BN: [&str; 7] = ["রবি", "সোম", "মঙ্গল", "বুধ", "বৃহঃ", "শুক্র", "শনি"];

#[component]
pub fn Dashboard() -> impl IntoView {
    let range = RwSignal::new("30d".to_string());
    let data = Resource::new(move || range.get(), get_analytics);
    let sum = Resource::new(|| (), |_| get_summary());
    let l = expect_context::<Lang>().0;
    view! {
        <div class="space-y-6">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Dashboard", "ড্যাশবোর্ড")}</h1>
                <div class="ml-auto inline-flex bg-white p-1 ring-1 ring-gray-200">
                    {RANGES.iter().map(|(k, en, bn)| {
                        let k = *k;
                        let (en, bn) = (*en, *bn);
                        view! {
                            <button
                                class=move || if range.get() == k { " bg-forest px-3 py-1 text-xs font-semibold text-white" } else { " px-3 py-1 text-xs font-semibold text-gray-600" }
                                on:click=move |_| range.set(k.to_string())
                            >{move || if l.get() { bn } else { en }}</button>
                        }
                    }).collect_view()}
                </div>
            </div>

            <Transition fallback=|| ()>
                {move || sum.get().and_then(Result::ok).map(|s| view! {
                    <div class="grid grid-cols-2 gap-3 md:grid-cols-5">
                        <Counter href="/admin/orders?status=processing" n=s.pending_orders label=t("Orders to process", "প্রসেস বাকি")/>
                        <Counter href="/admin/reviews" n=s.pending_reviews label=t("Reviews to check", "রিভিউ বাকি")/>
                        <Counter href="/admin/products" n=s.low_stock label=t("Low stock", "স্টক কম")/>
                        <Counter href="/admin/products" n=s.products label=t("Products", "পণ্য")/>
                        <Counter href="/admin/customers" n=s.customers label=t("Accounts", "অ্যাকাউন্ট")/>
                    </div>
                })}
            </Transition>

            <Transition fallback=|| ()>
                {move || sum.get().and_then(Result::ok).map(|s| view! {
                    <div class=CARD>
                        <h3 class="mb-2 font-semibold">{t("Needs attention", "মনোযোগ দরকার")}</h3>
                        <ul class="divide-y divide-gray-100">
                            <Attention href="/admin/orders?status=processing" n=s.pending_orders label=t("Orders to process", "প্রসেস বাকি অর্ডার")/>
                            <Attention href="/admin/inventory" n=s.low_stock label=t("Low-stock products", "স্টক কম পণ্য")/>
                            <Attention href="/admin/tasks" n=s.open_tasks label=t("Open tasks", "খোলা টাস্ক")/>
                            <Attention href="/admin/conversations" n=s.unread_chats label=t("Unread chats", "অপঠিত চ্যাট")/>
                            <Attention href="/admin/reviews" n=s.pending_reviews label=t("Reviews waiting", "অপেক্ষমাণ রিভিউ")/>
                        </ul>
                    </div>
                })}
            </Transition>

            <Transition fallback=Loading>
                {move || data.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(a) => view! { <Board a/> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn Counter(href: &'static str, n: u64, label: impl Fn() -> &'static str + Send + Sync + 'static) -> impl IntoView {
    view! {
        <a href=href class=format!("{CARD} block hover:ring-brand")>
            <p class="text-2xl font-bold">{n}</p>
            <p class="text-xs text-gray-500">{label}</p>
        </a>
    }
}

#[component]
fn Attention(href: &'static str, n: u64, label: impl Fn() -> &'static str + Send + Sync + 'static) -> impl IntoView {
    view! {
        <li>
            <a href=href class="flex items-center justify-between py-2 text-sm hover:text-brand">
                <span>{label}</span>
                <span class={if n > 0 { "bg-red-600 px-2 py-0.5 text-xs font-bold text-white" } else { "bg-gray-100 px-2 py-0.5 text-xs font-semibold text-gray-500" }}>{n}</span>
            </a>
        </li>
    }
}

#[component]
fn KpiCard(label: impl Fn() -> &'static str + Send + Sync + 'static, k: Kpi, money: bool, #[prop(optional)] pct: bool, #[prop(optional)] lower_is_better: bool) -> impl IntoView {
    let value = if money { tk(k.value as i64) } else if pct { format!("{:.1}%", k.value) } else { format!("{}", k.value as i64) };
    let change = k.change_pct.map(|c| {
        let good = if lower_is_better { c <= 0.0 } else { c >= 0.0 };
        let cls = if good { "text-green-700 bg-green-50" } else { "text-red-700 bg-red-50" };
        view! { <span class=format!(" px-1.5 py-0.5 text-xs font-semibold {cls}")>{format!("{}{:.1}%", if c >= 0.0 { "+" } else { "" }, c)}</span> }
    });
    view! {
        <div class=CARD>
            <p class="text-xs font-semibold text-gray-500">{label}</p>
            <div class="mt-1 flex items-center gap-2">
                <p class="text-2xl font-bold">{value}</p>
                {change}
            </div>
            <Spark values=k.spark/>
        </div>
    }
}

#[component]
fn Bars(title: impl Fn() -> &'static str + Send + Sync + 'static, rows: Vec<NamedTotal>, units: bool) -> impl IntoView {
    let max = rows.iter().map(|r| r.revenue.max(1)).max().unwrap_or(1);
    let empty = rows.is_empty();
    view! {
        <div class=CARD>
            <h3 class="mb-3 font-semibold">{title}</h3>
            {empty.then(|| view! { <p class="text-sm text-gray-400">"—"</p> })}
            <ul class="space-y-2">
                {rows.into_iter().map(|r| view! {
                    <li>
                        <div class="flex justify-between text-sm">
                            <span class="truncate">{r.name.clone()}</span>
                            <span class="text-gray-500">{tk(r.revenue)}" · "{r.orders}{if units { " pcs" } else { "" }}</span>
                        </div>
                        <div class="mt-1 h-1.5 bg-gray-100"><div class="h-1.5 bg-brand" style=format!("width:{}%", r.revenue * 100 / max)></div></div>
                    </li>
                }).collect_view()}
            </ul>
        </div>
    }
}

#[component]
fn Board(a: Analytics) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let bn = l.get_untracked();
    let max_rev = a.trend.iter().map(|p| p.revenue).max().unwrap_or(0).max(1);
    let n = a.trend.len().max(1);
    let bw = 100.0 / n as f64;
    let bars = a
        .trend
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let h = p.revenue as f64 / max_rev as f64 * 95.0;
            view! {
                <rect x=format!("{:.2}", i as f64 * bw + bw * 0.15) y=format!("{:.2}", 100.0 - h) width=format!("{:.2}", bw * 0.7) height=format!("{:.2}", h) rx="0.6" class="fill-brand">
                    <title>{format!("{}: {} · {} orders", p.key, tk(p.revenue), p.orders)}</title>
                </rect>
            }
        })
        .collect_view();
    let first = a.trend.first().map(|p| p.key.clone()).unwrap_or_default();
    let last = a.trend.last().map(|p| p.key.clone()).unwrap_or_default();
    let heat_max = a.heatmap.iter().map(|c| c.orders).max().unwrap_or(1).max(1);
    let heat = a.heatmap.clone();
    let cell = move |d: u32, h: u32| heat.iter().find(|c| c.dow == d && c.hour == h).map(|c| c.orders).unwrap_or(0);
    let total_cust = (a.new_customers + a.returning_customers).max(1);
    view! {
        <div class="space-y-6">
            <div class="grid grid-cols-2 gap-3 lg:grid-cols-5">
                <KpiCard label=t("Revenue", "বিক্রি") k=a.kpis.revenue money=true/>
                <KpiCard label=t("Orders", "অর্ডার") k=a.kpis.orders money=false/>
                <KpiCard label=t("Avg. order", "গড় অর্ডার") k=a.kpis.aov money=true/>
                <KpiCard label=t("New customers", "নতুন কাস্টমার") k=a.kpis.new_customers money=false/>
                <KpiCard label=t("Cancel rate", "বাতিলের হার") k=a.kpis.cancel_rate money=false pct=true lower_is_better=true/>
            </div>

            <div class=CARD>
                <h3 class="mb-3 font-semibold">{t("Revenue trend", "বিক্রির ধারা")}</h3>
                <svg viewBox="0 0 100 100" preserveAspectRatio="none" class="h-48 w-full" role="img" aria-label="Revenue per period">{bars}</svg>
                <div class="mt-1 flex justify-between text-xs text-gray-500"><span>{first}</span><span>{last}</span></div>
            </div>

            <div class="grid gap-4 lg:grid-cols-3">
                <div class=CARD>
                    <h3 class="mb-3 font-semibold">{t("Top products", "সেরা পণ্য")}</h3>
                    <ol class="space-y-2">
                        {a.top_products.iter().enumerate().map(|(i, p)| view! {
                            <li class="flex items-center gap-2 text-sm">
                                <span class="w-5 text-gray-400">{i + 1}</span>
                                <span class="flex-1 truncate">{p.name.clone()}</span>
                                <span class="text-gray-500">{p.qty}" × · "{tk(p.revenue)}</span>
                            </li>
                        }).collect_view()}
                    </ol>
                </div>
                <Bars title=t("Categories", "ক্যাটাগরি") rows=a.categories.clone() units=true/>
                <Bars title=t("Districts", "জেলা") rows=a.districts.clone() units=false/>
            </div>

            <div class="grid gap-4 lg:grid-cols-3">
                <div class=CARD>
                    <h3 class="mb-3 font-semibold">{t("Order status", "অর্ডার স্ট্যাটাস")}</h3>
                    <ul class="space-y-2">
                        {a.status.iter().map(|s| view! {
                            <li class="flex items-center justify-between text-sm">
                                <StatusBadge status=if s.name == "Pending" { "pending".to_string() } else { s.name.clone() }/>
                                <span class="font-semibold">{s.orders}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                </div>
                <Bars title=t("Payment methods", "পেমেন্ট মেথড") rows=a.payments.clone() units=false/>
                <div class=CARD>
                    <h3 class="mb-3 font-semibold">{t("Customers", "কাস্টমার")}</h3>
                    <div class="flex h-3 overflow-hidden bg-gray-100">
                        <div class="bg-brand" style=format!("width:{}%", a.new_customers * 100 / total_cust)></div>
                        <div class="bg-forest" style=format!("width:{}%", a.returning_customers * 100 / total_cust)></div>
                    </div>
                    <div class="mt-2 flex justify-between text-sm">
                        <span><span class="mr-1 inline-block h-2 w-2 bg-brand"></span>{t("New", "নতুন")}" "{a.new_customers}</span>
                        <span><span class="mr-1 inline-block h-2 w-2 bg-forest"></span>{t("Returning", "পুরনো")}" "{a.returning_customers}</span>
                    </div>
                </div>
            </div>

            <div class=CARD>
                <h3 class="mb-3 font-semibold">{t("When orders come in (Dhaka time)", "কখন অর্ডার আসে (ঢাকা সময়)")}</h3>
                <div class="overflow-x-auto">
                    <table class="text-[10px]">
                        <tbody>
                            {(0..7u32).map(|d| view! {
                                <tr>
                                    <th class="pr-2 text-left font-normal text-gray-500">{if bn { DAYS_BN[d as usize] } else { DAYS_EN[d as usize] }}</th>
                                    {(0..24u32).map(|h| {
                                        let n = cell(d, h);
                                        let op = if n == 0 { 0.06 } else { 0.2 + 0.8 * n as f64 / heat_max as f64 };
                                        view! { <td><div title=format!("{h}:00 — {n}") class="m-px h-4 w-4 bg-brand" style=format!("opacity:{op:.2}")></div></td> }
                                    }).collect_view()}
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </div>

            <div class="grid gap-4 lg:grid-cols-2">
                <div class=CARD>
                    <h3 class="mb-3 font-semibold">{t("Low stock", "স্টক কম")}</h3>
                    <ul class="divide-y divide-gray-100">
                        {a.low_stock.iter().map(|p| view! {
                            <li class="flex items-center justify-between py-2 text-sm">
                                <a href=format!("/admin/products/{}", p.id) class="truncate hover:text-brand">{p.name.clone()}</a>
                                <span class=if p.stock == 0 { "font-semibold text-red-600" } else { "font-semibold text-amber-600" }>{p.stock}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                </div>
                <div class=CARD>
                    <h3 class="mb-3 font-semibold">{t("Recent orders", "সাম্প্রতিক অর্ডার")}</h3>
                    <ul class="divide-y divide-gray-100">
                        {a.recent_orders.iter().map(|o| view! {
                            <li class="flex items-center gap-2 py-2 text-sm">
                                <a href=format!("/admin/orders/{}", o.order_id) class="font-mono text-xs hover:text-brand">{o.order_id.clone()}</a>
                                <span class="flex-1 truncate">{o.customer_name.clone()}</span>
                                <span>{tk(o.total)}</span>
                                <StatusBadge status=o.status.clone()/>
                            </li>
                        }).collect_view()}
                    </ul>
                </div>
            </div>
        </div>
    }
}
