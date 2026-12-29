use super::*;
use crate::api::inventory::*;
use crate::model::tk;

#[component]
pub fn Inventory() -> impl IntoView {
    let search = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());
    let list = Resource::new(move || (q.get(), status.get()), |(q, s)| inventory_list(q, s));
    let editing = RwSignal::new(None::<InventoryRow>);
    let report = RwSignal::new(None::<StockReport>);
    let error = RwSignal::new(String::new());
    let history_product = RwSignal::new(String::new());
    let history_name = RwSignal::new(String::new());
    let history = Resource::new(move || history_product.get(), |pid| stock_movements(pid, 100));
    let reload = move || {
        list.refetch();
        history.refetch();
    };
    let summary = move || list.get().and_then(Result::ok).map(|p| p.summary);
    let pct = move |n: i64| {
        let total = summary().map(|s| s.products).unwrap_or(0);
        if total == 0 { "0%".to_string() } else { format!("{}%", n * 100 / total) }
    };
    let tile_filter = move |st: &'static str| {
        Callback::new(move |_| status.update(|s| *s = if s == st { String::new() } else { st.to_string() }))
    };
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Inventory", "ইনভেন্টরি")}</h1>
            <Transition fallback=|| ()>
                <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
                    <Tile label=Signal::derive(t("Products", "পণ্য"))
                        value=Signal::derive(move || summary().map(|s| s.products.to_string()).unwrap_or_else(|| "—".into()))/>
                    <Tile label=Signal::derive(t("Units in stock", "মোট ইউনিট"))
                        value=Signal::derive(move || summary().map(|s| s.units.to_string()).unwrap_or_else(|| "—".into()))/>
                    <Tile label=Signal::derive(t("Stock value at cost", "ক্রয়মূল্যে স্টকের মূল্য"))
                        value=Signal::derive(move || summary().map(|s| tk(s.value_at_cost)).unwrap_or_else(|| "—".into()))
                        sub=Signal::derive(move || match summary() {
                            Some(s) if s.missing_cost_products > 0 => {
                                if is_bn() {
                                    format!("সতর্কতা: {}টি পণ্যের ক্রয়মূল্য নেই", s.missing_cost_products)
                                } else {
                                    format!("Warning: {} product(s) missing cost", s.missing_cost_products)
                                }
                            }
                            _ => String::new(),
                        })/>
                    <Tile label=Signal::derive(t("In stock", "স্টকে আছে"))
                        value=Signal::derive(move || summary().map(|s| s.in_stock.to_string()).unwrap_or_else(|| "—".into()))
                        sub=Signal::derive(move || pct(summary().map(|s| s.in_stock).unwrap_or(0)))
                        active=Signal::derive(move || status.get() == "in")
                        on_click=tile_filter("in")/>
                    <Tile label=Signal::derive(t("Low stock", "কম স্টক"))
                        value=Signal::derive(move || summary().map(|s| s.low.to_string()).unwrap_or_else(|| "—".into()))
                        sub=Signal::derive(move || pct(summary().map(|s| s.low).unwrap_or(0)))
                        active=Signal::derive(move || status.get() == "low")
                        on_click=tile_filter("low")/>
                    <Tile label=Signal::derive(t("Out of stock", "স্টক শেষ"))
                        value=Signal::derive(move || summary().map(|s| s.out.to_string()).unwrap_or_else(|| "—".into()))
                        sub=Signal::derive(move || pct(summary().map(|s| s.out).unwrap_or(0)))
                        active=Signal::derive(move || status.get() == "out")
                        on_click=tile_filter("out")/>
                </div>
            </Transition>
            <div class="flex flex-wrap items-center gap-3">
                <input class=format!("{INPUT} max-w-sm") placeholder=t("Search name, brand, category, SKU — Enter", "নাম, ব্র্যান্ড, ক্যাটাগরি, SKU — Enter")
                    bind:value=search on:keydown=move |ev| if ev.key() == "Enter" { q.set(search.get_untracked()) }/>
                <select class=format!("{INPUT} w-44") prop:value=move || status.get() on:change=move |ev| status.set(event_target_value(&ev))>
                    <option value="">{t("All statuses", "সব অবস্থা")}</option>
                    <option value="in">{t("In stock", "স্টকে আছে")}</option>
                    <option value="low">{t("Low stock", "কম স্টক")}</option>
                    <option value="out">{t("Out of stock", "স্টক শেষ")}</option>
                </select>
            </div>
            <ErrorLine msg=error/>
            {move || report.get().map(|r| view! {
                <div class="border border-gray-200 bg-white p-3 text-sm shadow-sm">
                    <p class="font-semibold">
                        {t("Stock saved: ", "স্টক সেভ হয়েছে: ")}{r.ok}{t(" change(s)", "টি পরিবর্তন")}
                        {(r.failed > 0).then(|| view! { <span class="text-red-600">", "{r.failed}{t(" failed", "টি ব্যর্থ")}</span> })}
                        <button class="ml-3 text-xs font-semibold text-brand" on:click=move |_| report.set(None)>{t("Dismiss", "বন্ধ করুন")}</button>
                    </p>
                    <ul class="mt-1 space-y-0.5 text-xs text-gray-600">
                        {r.results.into_iter().map(|x| view! {
                            <li>
                                {if x.ok {
                                    format!("{}: {:+} → {}", x.label, x.delta, x.stock_after)
                                } else {
                                    format!("{}: {}", if x.label.is_empty() { x.product_id.clone() } else { x.label.clone() }, x.error)
                                }}
                            </li>
                        }).collect_view()}
                    </ul>
                </div>
            })}
            <For each={move || editing.get().into_iter().collect::<Vec<_>>()} key={|row| row.product.id.clone()} let:row>
                <AdjustSheet row
                    on_close=Callback::new(move |_| editing.set(None))
                    on_saved=Callback::new(move |r: StockReport| {
                        report.set(Some(r));
                        editing.set(None);
                        reload();
                    })/>
            </For>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(page) => view! {
                        <div class=format!("{CARD} overflow-x-auto p-0")>
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("Product", "পণ্য")}</th>
                                    <th class=TH>{t("Combinations", "কম্বিনেশন")}</th>
                                    <th class=TH>{t("Stock", "স্টক")}</th>
                                    <th class=TH>{t("Value at cost", "ক্রয়মূল্যে মূল্য")}</th>
                                    <th class=TH></th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {page.rows.is_empty().then(|| view! { <tr><td colspan="5" class="py-10 text-center text-gray-500">{t("No products match", "কোনো পণ্য মিলছে না")}</td></tr> })}
                                    {page.rows.into_iter().map(|row| {
                                        let p = row.product.clone();
                                        let adjust_row = row.clone();
                                        let (pid, pname) = (p.id.clone(), p.name.clone());
                                        let badge = match row.status.as_str() {
                                            "out" => "bg-red-100 text-red-700",
                                            "low" => "bg-amber-100 text-amber-800",
                                            _ => "bg-green-100 text-green-800",
                                        };
                                        view! {
                                            <tr class="hover:bg-gray-50">
                                                <td class=TD>
                                                    <a href=format!("/admin/products/{}", p.id) class="flex items-center gap-3 hover:text-brand">
                                                        <span class="grid h-10 w-10 shrink-0 place-items-center overflow-hidden bg-cream">
                                                            {match p.image() { Some(u) => view! { <img src=u.to_string() class="h-full w-full object-cover" alt=""/> }.into_any(), None => view! { <span class="font-bold text-brand/60">"P"</span> }.into_any() }}
                                                        </span>
                                                        <span>
                                                            <span class="block font-medium">{p.name.clone()}{(!p.is_active).then(|| view! { <span class="ml-1 bg-gray-100 px-1 text-xs text-gray-500">{t("hidden", "লুকানো")}</span> })}</span>
                                                            <span class="block text-xs text-gray-500">{p.category.clone()}" · "{p.brand.clone()}</span>
                                                        </span>
                                                    </a>
                                                </td>
                                                <td class=TD>{if row.variants == 0 { "—".to_string() } else { row.variants.to_string() }}</td>
                                                <td class=TD><span class=format!("inline-block px-2 py-0.5 font-semibold {badge}")>{row.stock}</span></td>
                                                <td class=TD>
                                                    {tk(row.value_at_cost)}
                                                    {row.missing_cost.then(|| view! { <span class="block text-xs font-semibold text-red-600">{t("cost missing", "ক্রয়মূল্য নেই")}</span> })}
                                                </td>
                                                <td class=format!("{TD} whitespace-nowrap")>
                                                    <button class=BTN_SM on:click=move |_| { report.set(None); editing.set(Some(adjust_row.clone())) }>{t("Adjust stock", "স্টক ঠিক করুন")}</button>
                                                    <button class=format!("{BTN_GHOST} ml-2") on:click=move |_| { history_name.set(pname.clone()); history_product.set(pid.clone()); }>{t("History", "ইতিহাস")}</button>
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any(),
                })}
            </Transition>

            <div class=format!("{CARD} overflow-x-auto p-0")>
                <div class="flex flex-wrap items-center gap-3 p-4 pb-2">
                    <h2 class="font-semibold">{t("Stock movements", "স্টক মুভমেন্ট")}</h2>
                    {move || (!history_product.read().is_empty()).then(|| view! {
                        <span class="text-sm text-gray-600">{history_name.get()}</span>
                        <button class="text-xs font-semibold text-brand" on:click=move |_| { history_product.set(String::new()); history_name.set(String::new()); }>
                            {t("Show all", "সব দেখান")}
                        </button>
                    })}
                </div>
                <Transition fallback=Loading>
                    {move || history.get().map(|r| match r {
                        Err(e) => view! { <p class="p-4 text-red-600">{err_text(&e)}</p> }.into_any(),
                        Ok(moves) => view! {
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("When", "কখন")}</th>
                                    <th class=TH>{t("Product", "পণ্য")}</th>
                                    <th class=TH>{t("Change", "পরিবর্তন")}</th>
                                    <th class=TH>{t("Stock after", "পরের স্টক")}</th>
                                    <th class=TH>{t("Reason", "কারণ")}</th>
                                    <th class=TH>{t("By", "কে")}</th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {moves.is_empty().then(|| view! { <tr><td colspan="6" class="py-8 text-center text-gray-500">{t("No movements yet", "এখনো কোনো মুভমেন্ট নেই")}</td></tr> })}
                                    {moves.into_iter().map(|m| view! {
                                        <tr>
                                            <td class=format!("{TD} whitespace-nowrap text-xs text-gray-500")>{date_time(m.created_at)}</td>
                                            <td class=TD>{m.product_name.clone()}{(!m.variant_label.is_empty()).then(|| format!(" — {}", m.variant_label))}</td>
                                            <td class=format!("{TD} font-semibold {}", if m.delta >= 0 { "text-green-700" } else { "text-red-600" })>{format!("{:+}", m.delta)}</td>
                                            <td class=TD>{m.stock_after}</td>
                                            <td class=format!("{TD} text-gray-600")>{m.reason.clone()}</td>
                                            <td class=format!("{TD} text-gray-600")>{m.actor.name.clone()}</td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        }.into_any(),
                    })}
                </Transition>
            </div>
        </div>
    }
}

/// Per-variant adjust sheet: +/- steppers, direct set, zero and reset per row;
/// all changed rows save together and the report comes back to the page.
#[component]
fn AdjustSheet(row: InventoryRow, on_close: Callback<()>, on_saved: Callback<StockReport>) -> impl IntoView {
    // (variant_id, label, current, target)
    let lines = RwSignal::new(if row.product.variants.is_empty() {
        vec![(String::new(), row.product.name.clone(), row.stock, row.stock)]
    } else {
        row.product.variants.iter().map(|v| (v.id.clone(), v.label.clone(), v.stock, v.stock)).collect::<Vec<_>>()
    });
    let reason = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let product_id = row.product.id.clone();
    let save = Action::new(|(changes, reason): &(Vec<StockChange>, String)| bulk_adjust_stock(changes.clone(), reason.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(r)) => on_saved.run(r),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let changed = move || lines.read().iter().filter(|l| l.3 != l.2).count();
    let bump = move |i: usize, d: i64| lines.update(|ls| if let Some(l) = ls.get_mut(i) { l.3 = (l.3 + d).max(0) });
    view! {
        <div class=format!("{CARD} space-y-3 border-2 border-brand")>
            <div class="flex flex-wrap items-center gap-3">
                <h2 class="font-semibold">{t("Adjust stock", "স্টক ঠিক করুন")}": "{row.product.name.clone()}</h2>
                <button class=format!("{BTN_GHOST} ml-auto") on:click=move |_| on_close.run(())>{t("Close", "বন্ধ করুন")}</button>
            </div>
            <ErrorLine msg=error/>
            <div class="overflow-x-auto">
                <table class="min-w-full text-sm">
                    <thead><tr>
                        <th class=TH>{t("Combination", "কম্বিনেশন")}</th>
                        <th class=TH>{t("Current", "বর্তমান")}</th>
                        <th class=TH>{t("New stock", "নতুন স্টক")}</th>
                        <th class=TH>{t("Change", "পরিবর্তন")}</th>
                        <th class=TH></th>
                    </tr></thead>
                    <tbody class="divide-y divide-gray-100">
                        {move || lines.get().into_iter().enumerate().map(|(i, l)| view! {
                            <tr>
                                <td class=TD>{l.1.clone()}</td>
                                <td class=TD>{l.2}</td>
                                <td class=TD>
                                    <div class="flex items-center gap-1">
                                        <button class="h-7 w-7 border border-gray-300 hover:border-brand" aria-label="-1" on:click=move |_| bump(i, -1)>"−"</button>
                                        <input class="w-20 border border-gray-300 px-2 py-1 text-center text-sm" inputmode="numeric"
                                            prop:value=move || lines.read().get(i).map(|l| l.3.to_string()).unwrap_or_default()
                                            on:input=move |ev| {
                                                let v: i64 = event_target_value(&ev).trim().parse().unwrap_or(0);
                                                lines.update(|ls| if let Some(l) = ls.get_mut(i) { l.3 = v.max(0) });
                                            }/>
                                        <button class="h-7 w-7 border border-gray-300 hover:border-brand" aria-label="+1" on:click=move |_| bump(i, 1)>"+"</button>
                                        <button class="ml-1 border border-gray-300 px-2 py-1 text-xs hover:border-brand" on:click=move |_| bump(i, 10)>"+10"</button>
                                    </div>
                                </td>
                                <td class=TD>
                                    {move || {
                                        let d = lines.read().get(i).map(|l| l.3 - l.2).unwrap_or(0);
                                        if d == 0 {
                                            view! { <span class="text-gray-400">"—"</span> }.into_any()
                                        } else {
                                            view! { <span class={if d > 0 { "font-semibold text-green-700" } else { "font-semibold text-red-600" }}>{format!("{d:+}")}</span> }.into_any()
                                        }
                                    }}
                                </td>
                                <td class=format!("{TD} whitespace-nowrap")>
                                    <button class="text-xs font-semibold text-gray-600 hover:text-brand" on:click=move |_| lines.update(|ls| if let Some(l) = ls.get_mut(i) { l.3 = 0 })>{t("Set 0", "০ করুন")}</button>
                                    <button class="ml-2 text-xs font-semibold text-gray-600 hover:text-brand" on:click=move |_| lines.update(|ls| if let Some(l) = ls.get_mut(i) { l.3 = l.2 })>{t("Reset", "রিসেট")}</button>
                                </td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
            <div class="flex flex-wrap items-end gap-3">
                <div class="min-w-56 flex-1">
                    <label class=LABEL>{t("Reason", "কারণ")}</label>
                    <input class=INPUT placeholder=t("e.g. New delivery, damaged, recount", "যেমন নতুন ডেলিভারি, নষ্ট, পুনর্গণনা") bind:value=reason/>
                </div>
                <button class=BTN_SM disabled=move || changed() == 0 || save.pending().get() on:click=move |_| {
                    error.set(String::new());
                    let changes: Vec<StockChange> = lines.get_untracked().into_iter()
                        .filter(|l| l.3 != l.2)
                        .map(|l| StockChange { product_id: product_id.clone(), variant_id: l.0, mode: "set".into(), value: l.3 })
                        .collect();
                    save.dispatch((changes, reason.get_untracked()));
                }>
                    {move || if is_bn() { format!("{}টি পরিবর্তন সেভ করুন", changed()) } else { format!("Save {} change(s)", changed()) }}
                </button>
            </div>
        </div>
    }
}
