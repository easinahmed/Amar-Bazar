use super::*;
use crate::api::catalog::admin_products;
use crate::api::courier::bulk_dispatch;
use crate::api::orders::*;
use crate::api::payments::check_payment_status;
use crate::model::{tk, Order, Product, Shipping, ORDER_STATUSES};
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};

/// Stat filter tiles: (tile key, EN, BN).
const TILES: [(&str, &str, &str); 6] = [
    ("", "All orders", "সব অর্ডার"),
    ("today", "Today", "আজ"),
    ("to_pack", "To pack and send", "প্যাক করে পাঠাতে হবে"),
    ("with_courier", "With the courier", "কুরিয়ারের কাছে"),
    ("reached", "Reached customer", "কাস্টমারের কাছে পৌঁছেছে"),
    ("wont_deliver", "Will not be delivered", "ডেলিভারি হবে না"),
];

fn tile_count(c: &TabCounts, tile: &str) -> u64 {
    match tile {
        "today" => c.today,
        "to_pack" => c.to_pack,
        "with_courier" => c.with_courier,
        "reached" => c.reached,
        "wont_deliver" => c.wont_deliver,
        _ => c.all,
    }
}

fn print_href(ids: &[String], kind: &str) -> String {
    format!("/admin/orders/print?ids={}&kind={kind}", ids.join(","))
}

fn csv_href(q: &OrderQuery) -> String {
    let e = crate::ui::encode;
    format!("/api/orders/export.csv?status={}&tile={}&q={}&from={}&to={}&payment={}&sort={}", e(&q.status), e(&q.tile), e(&q.q), e(&q.from), e(&q.to), e(&q.payment), e(&q.sort))
}

#[component]
pub fn Orders() -> impl IntoView {
    let params = use_query_map().get_untracked();
    let start_tile = params.get("tile").unwrap_or_else(|| match params.get("status").unwrap_or_default().as_str() {
        "processing" => "to_pack".to_string(),
        "shipped" => "with_courier".to_string(),
        "delivered" => "reached".to_string(),
        "cancelled" => "wont_deliver".to_string(),
        _ => String::new(),
    });
    let query = RwSignal::new(OrderQuery { tile: start_tile, page: 1, ..Default::default() });
    let show_new = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let page = Resource::new(move || query.get(), admin_orders);
    let selected = RwSignal::new(Vec::<String>::new());
    let bulk_to = RwSignal::new("Shipped".to_string());
    let notice = RwSignal::new(String::new());
    let bulk = Action::new(|(ids, to): &(Vec<String>, String)| bulk_order_status(ids.clone(), to.clone(), String::new()));
    Effect::new(move |_| match bulk.value().get() {
        Some(Ok(r)) => {
            let failed: Vec<String> = r.results.iter().filter(|x| !x.ok).map(|x| format!("{}: {}", x.id, x.error)).collect();
            notice.set(format!("✓ {}  ✗ {}{}", r.ok, r.failed, if failed.is_empty() { String::new() } else { format!(" — {}", failed.join("; ")) }));
            selected.set(vec![]);
            page.refetch();
        }
        Some(Err(e)) => notice.set(err_text(&e)),
        None => {}
    });
    let bulk_provider = RwSignal::new(String::new());
    let bulk_ship = Action::new(|(ids, p): &(Vec<String>, String)| bulk_dispatch(ids.clone(), p.clone()));
    Effect::new(move |_| match bulk_ship.value().get() {
        Some(Ok(r)) => {
            let failed: Vec<String> = r.results.iter().filter(|x| !x.ok).map(|x| format!("{}: {}", x.id, x.error)).collect();
            notice.set(format!("✓ {}  ✗ {}{}", r.ok, r.failed, if failed.is_empty() { String::new() } else { format!(" — {}", failed.join("; ")) }));
            selected.set(vec![]);
            page.refetch();
        }
        Some(Err(e)) => notice.set(err_text(&e)),
        None => {}
    });
    let l = expect_context::<Lang>().0;
    let set_q = move |f: &dyn Fn(&mut OrderQuery)| query.update(|q| {
        f(q);
        q.page = 1;
    });
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Orders", "অর্ডার")}</h1>
                <button class=format!("{BTN_SM} ml-auto") on:click=move |_| show_new.update(|v| *v = !*v)>
                    {t("+ New order", "+ নতুন অর্ডার")}
                </button>
                <a class=BTN_GHOST href=move || csv_href(&query.get())>{t("Export CSV", "CSV ডাউনলোড")}</a>
            </div>
            <Show when=move || show_new.get()>
                <div class="space-y-2">
                    <div class="flex justify-end">
                        <button class=BTN_GHOST on:click=move |_| show_new.set(false)>{t("Cancel", "বাতিল")}</button>
                    </div>
                    <NewOrderForm reload=Callback::new(move |_| page.refetch())/>
                </div>
            </Show>

            // Counts read the page resource, so they sit inside a Transition (server rendering waits on it).
            <Transition fallback=|| ()>
            <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
                {TILES.iter().map(|(k, en, bn)| {
                    let (k, en, bn) = (*k, *en, *bn);
                    let count = move || page.get().and_then(Result::ok).map(|p| tile_count(&p.counts, k)).unwrap_or(0);
                    let pct = move || page.get().and_then(Result::ok).map(|p| {
                        if p.counts.all == 0 { 0 } else { tile_count(&p.counts, k) * 100 / p.counts.all }
                    }).unwrap_or(0);
                    view! {
                        <button
                            class=move || if query.read().tile == k {
                                "border-2 border-brand bg-white p-3 text-left shadow-sm"
                            } else {
                                "border border-gray-200 bg-white p-3 text-left shadow-sm hover:border-brand"
                            }
                            on:click=move |_| { selected.set(vec![]); set_q(&|q| { q.tile = k.to_string(); q.status = String::new() }) }
                        >
                            <span class="block text-2xl font-bold">{count}</span>
                            <span class="block text-xs font-semibold text-gray-600">{move || if l.get() { bn } else { en }}</span>
                            <span class="block text-[11px] text-gray-400">{pct}"% "{t("of orders", "অর্ডারের")}</span>
                        </button>
                    }
                }).collect_view()}
            </div>
            </Transition>

            <div class="grid gap-2 md:grid-cols-[1fr_auto_auto_auto_auto]">
                <input
                    class=INPUT
                    placeholder=t("Search order ID, name, phone, email", "অর্ডার আইডি, নাম, ফোন, ইমেইল খুঁজুন")
                    bind:value=search
                    on:keydown=move |ev| if ev.key() == "Enter" { set_q(&|q| q.q = search.get_untracked()) }
                    on:blur=move |_| if search.get_untracked() != query.read_untracked().q { set_q(&|q| q.q = search.get_untracked()) }
                />
                <input type="date" class=INPUT aria-label="From" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.from = v.clone()) }/>
                <input type="date" class=INPUT aria-label="To" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.to = v.clone()) }/>
                <select class=INPUT aria-label="Payment" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.payment = v.clone()) }>
                    <option value="">{t("All payments", "সব পেমেন্ট")}</option>
                    <option value="cod">"Cash on delivery"</option>
                    <option value="bkash">"bKash"</option>
                    <option value="nagad">"Nagad"</option>
                    <option value="online-bkash">"bKash online"</option>
                    <option value="online-nagad">"Nagad online"</option>
                    <option value="online-sslcommerz">"SSLCommerz"</option>
                </select>
                <select class=INPUT aria-label="Sort" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.sort = v.clone()) }>
                    <option value="-created_at">{t("Newest", "নতুন আগে")}</option>
                    <option value="created_at">{t("Oldest", "পুরনো আগে")}</option>
                    <option value="-total">{t("Highest total", "বেশি টাকা")}</option>
                    <option value="total">{t("Lowest total", "কম টাকা")}</option>
                </select>
            </div>

            <Show when=move || !selected.read().is_empty()>
                <div class="flex flex-wrap items-center gap-2 bg-forest px-3 py-2 text-sm text-white">
                    <span>{move || selected.read().len()}" "{t("selected", "নির্বাচিত")}</span>
                    <select class=" bg-white px-2 py-1 text-ink" on:change=move |ev| bulk_to.set(event_target_value(&ev))>
                        {ORDER_STATUSES.iter().map(|s| {
                            let s = *s;
                            view! { <option value=s selected=move || bulk_to.get() == s>{move || status_label(s, l.get())}</option> }
                        }).collect_view()}
                    </select>
                    <button class=BTN_SM disabled=move || bulk.pending().get() on:click=move |_| { bulk.dispatch((selected.get(), bulk_to.get())); }>
                        {t("Change status", "স্ট্যাটাস বদলান")}
                    </button>
                    <span class="mx-1 h-5 w-px bg-white/30"></span>
                    <select class="bg-white px-2 py-1 text-ink" aria-label="Courier" on:change=move |ev| bulk_provider.set(event_target_value(&ev))>
                        <option value="">{t("Default courier", "ডিফল্ট কুরিয়ার")}</option>
                        <option value="steadfast">"Steadfast"</option>
                        <option value="pathao">"Pathao"</option>
                    </select>
                    <button class=BTN_SM disabled=move || bulk_ship.pending().get()
                        on:click=move |_| { notice.set(String::new()); bulk_ship.dispatch((selected.get(), bulk_provider.get())); }>
                        {t("Dispatch", "ডিসপ্যাচ")}
                    </button>
                    <span class="mx-1 h-5 w-px bg-white/30"></span>
                    <a class=BTN_GHOST target="_blank" href=move || print_href(&selected.get(), "invoice")>{t("Invoices", "ইনভয়েস")}</a>
                    <a class=BTN_GHOST target="_blank" href=move || print_href(&selected.get(), "slip")>{t("Slips", "স্লিপ")}</a>
                    <a class=BTN_GHOST target="_blank" href=move || print_href(&selected.get(), "label")>{t("Labels", "লেবেল")}</a>
                    <a class=BTN_GHOST target="_blank" href=move || format!("{}&layout=a4", print_href(&selected.get(), "label"))>{t("Labels A4", "লেবেল A4")}</a>
                    <button class="ml-auto text-white/70 hover:text-white" on:click=move |_| selected.set(vec![])>{t("Clear", "বাদ দিন")}</button>
                </div>
            </Show>
            <Show when=move || !notice.read().is_empty()>
                <p class=" bg-blue-50 px-3 py-2 text-sm text-blue-800">{move || notice.get()}</p>
            </Show>

            <Transition fallback=Loading>
                {move || page.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(p) => {
                        let ids: Vec<String> = p.items.iter().map(|o| o.order_id.clone()).collect();
                        let all_ids = ids.clone();
                        let pages = (p.total as i64 + p.limit - 1) / p.limit.max(1);
                        let cur = p.page;
                        view! {
                            <div class=format!("{CARD} overflow-x-auto p-0")>
                                <table class="min-w-full text-sm">
                                    <thead class="bg-gray-50">
                                        <tr>
                                            <th class=TH>
                                                <input type="checkbox" aria-label="Select all"
                                                    prop:checked=move || !all_ids.is_empty() && all_ids.iter().all(|i| selected.read().contains(i))
                                                    on:change=move |ev| selected.set(if event_target_checked(&ev) { ids.clone() } else { vec![] })/>
                                            </th>
                                            <th class=TH>{t("Order", "অর্ডার")}</th>
                                            <th class=TH>{t("Customer", "কাস্টমার")}</th>
                                            <th class=TH>{t("Items", "আইটেম")}</th>
                                            <th class=TH>{t("Total", "মোট")}</th>
                                            <th class=TH>{t("Status", "স্ট্যাটাস")}</th>
                                            <th class=TH>{t("Courier", "কুরিয়ার")}</th>
                                            <th class=TH>{t("Date", "তারিখ")}</th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y divide-gray-100">
                                        {p.items.is_empty().then(|| view! { <tr><td colspan="8" class="py-10 text-center text-gray-500">{t("No orders", "কোনো অর্ডার নেই")}</td></tr> })}
                                        {p.items.into_iter().map(|o| view! { <OrderRow o selected/> }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                            <div class="flex items-center justify-between text-sm text-gray-600">
                                <span>{p.total}" "{t("orders", "টি অর্ডার")}</span>
                                <div class="flex items-center gap-2">
                                    <button class=BTN_GHOST disabled=cur <= 1 on:click=move |_| query.update(|q| q.page = cur - 1)>"‹"</button>
                                    <span>{cur}" / "{pages.max(1)}</span>
                                    <button class=BTN_GHOST disabled={cur as i64 >= pages} on:click=move |_| query.update(|q| q.page = cur + 1)>"›"</button>
                                </div>
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

#[component]
fn OrderRow(o: Order, selected: RwSignal<Vec<String>>) -> impl IntoView {
    let id = o.order_id.clone();
    let id2 = id.clone();
    view! {
        <tr class="hover:bg-gray-50">
            <td class=TD>
                <input type="checkbox" aria-label="Select"
                    prop:checked=move || selected.read().contains(&id)
                    on:change=move |ev| {
                        let on = event_target_checked(&ev);
                        selected.update(|s| { s.retain(|x| x != &id2); if on { s.push(id2.clone()) } });
                    }/>
            </td>
            <td class=TD><a href=format!("/admin/orders/{}", o.order_id) class="font-mono text-xs font-semibold text-brand hover:underline">{o.order_id.clone()}</a></td>
            <td class=TD>
                <p class="font-medium">{o.customer_name.clone()}</p>
                <p class="text-xs text-gray-500">{o.shipping.phone.clone()}" · "{o.shipping.district.clone()}</p>
            </td>
            <td class=TD>{o.item_count()}</td>
            <td class=format!("{TD} font-semibold")>{tk(o.total)}</td>
            <td class=TD><StatusBadge status=o.status.clone()/></td>
            <td class=format!("{TD} text-xs text-gray-600")>
                {if o.courier.provider.is_empty() {
                    "—".to_string()
                } else {
                    format!("{} {}{}", crate::model::courier_name(&o.courier.provider), o.courier.consignment_id,
                        if o.courier.status.is_empty() { String::new() } else { format!(" · {}", o.courier.status) })
                }}
            </td>
            <td class=format!("{TD} whitespace-nowrap text-xs text-gray-500")>{date_time(o.created_at)}</td>
        </tr>
    }
}

#[component]
pub fn OrderDetailPage() -> impl IntoView {
    let params = use_params_map();
    let id = move || params.read().get("id").unwrap_or_default();
    let detail = Resource::new(id, admin_order);
    view! {
        <div class="space-y-4">
            <a href="/admin/orders" class="text-sm text-gray-500 hover:text-brand">{t("‹ All orders", "‹ সব অর্ডার")}</a>
            <Transition fallback=Loading>
                {move || detail.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(d) => view! { <OrderView d reload=Callback::new(move |_| detail.refetch())/> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn OrderView(d: OrderDetail, reload: Callback<()>) -> impl IntoView {
    let o = d.order.clone();
    let l = expect_context::<Lang>().0;
    let error = RwSignal::new(String::new());
    let saved = RwSignal::new(false);

    // Status
    let next = RwSignal::new(d.allowed.first().cloned().unwrap_or_default());
    let reason = RwSignal::new(String::new());
    let oid = o.order_id.clone();
    let status_act = Action::new(move |(s, r): &(String, String)| set_order_status(oid.clone(), s.clone(), r.clone()));
    Effect::new(move |_| match status_act.value().get() {
        Some(Ok(_)) => reload.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    // Edits
    let ship = RwSignal::new(o.shipping.clone());
    let fee = RwSignal::new(o.delivery_fee.to_string());
    let discount = RwSignal::new(o.discount.to_string());
    let staff_note = RwSignal::new(o.staff_note.clone());
    let oid = o.order_id.clone();
    let save_act = Action::new(move |p: &OrderPatch| update_order(oid.clone(), p.clone()));
    Effect::new(move |_| match save_act.value().get() {
        Some(Ok(_)) => {
            saved.set(true);
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let save = move |_| {
        error.set(String::new());
        let (Ok(f), Ok(dc)) = (fee.get().trim().parse::<i64>(), discount.get().trim().parse::<i64>()) else {
            error.set("Delivery fee and discount must be numbers".into());
            return;
        };
        save_act.dispatch(OrderPatch { delivery_fee: Some(f), discount: Some(dc), staff_note: Some(staff_note.get()), shipping: Some(ship.get()), ..Default::default() });
    };
    let oid = o.order_id.clone();
    let pay_act = Action::new(move |s: &String| update_order(oid.clone(), OrderPatch { payment_status: Some(s.clone()), ..Default::default() }));
    Effect::new(move |_| match pay_act.value().get() {
        Some(Ok(_)) => reload.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let oid = o.order_id.clone();
    let check_act = Action::new(move |_: &()| check_payment_status(oid.clone()));
    let check_msg = RwSignal::new(String::new());
    Effect::new(move |_| match check_act.value().get() {
        Some(Ok(v)) => {
            check_msg.set(v.message.clone());
            reload.run(());
        }
        Some(Err(e)) => check_msg.set(err_text(&e)),
        None => {}
    });

    // Delete (admin only) + print links
    let me = expect_context::<MeResource>();
    let is_admin = move || matches!(me.get(), Some(Ok(Some(u))) if u.role == "admin");
    let navigate = use_navigate();
    let oid = o.order_id.clone();
    let delete_act = Action::new(move |_: &()| delete_order(oid.clone()));
    Effect::new(move |_| match delete_act.value().get() {
        Some(Ok(())) => navigate("/admin/orders", Default::default()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let print_id = o.order_id.clone();
    let order_for_courier = o.clone();
    let fraud_order_id = o.order_id.clone();
    let fraud_phone = o.phone_digits.clone();

    let st = d.stats.clone();
    let success = if st.delivered + st.cancelled > 0 { Some(st.delivered * 100 / (st.delivered + st.cancelled)) } else { None };
    let field = move |label: fn() -> &'static str, get: fn(&Shipping) -> String, set: fn(&mut Shipping, String)| {
        view! {
            <div>
                <label class=LABEL>{label}</label>
                <input class=INPUT prop:value=move || get(&ship.read()) on:input=move |ev| ship.update(|s| set(s, event_target_value(&ev)))/>
            </div>
        }
    };
    let delivered = o.status == "Delivered";
    let profit: i64 = o.items.iter().map(|i| (i.price - i.cost_price) * i.quantity).sum();
    let has_cost = o.items.iter().all(|i| i.cost_price > 0);
    view! {
        <div class="flex flex-wrap items-center gap-3">
            <h1 class="font-mono text-xl font-bold">{o.order_id.clone()}</h1>
            <StatusBadge status=o.status.clone()/>
            <span class="text-sm text-gray-500">{date_time(o.created_at)}</span>
            <span class="ml-auto flex flex-wrap gap-2">
                <a class=BTN_GHOST target="_blank" href=format!("/admin/orders/print?ids={print_id}&kind=invoice")>{t("Invoice", "ইনভয়েস")}</a>
                <a class=BTN_GHOST target="_blank" href=format!("/admin/orders/print?ids={print_id}&kind=slip")>{t("Packing slip", "প্যাকিং স্লিপ")}</a>
                <a class=BTN_GHOST target="_blank" href=format!("/admin/orders/print?ids={print_id}&kind=label")>{t("Courier label", "কুরিয়ার লেবেল")}</a>
            </span>
        </div>
        <ErrorLine msg=error/>
        <div class="grid gap-4 lg:grid-cols-3">
            <div class="space-y-4 lg:col-span-2">
                <div class=CARD>
                    <h2 class="mb-3 font-semibold">{t("Items", "আইটেম")}</h2>
                    <ul class="divide-y divide-gray-100">
                        {o.items.iter().map(|i| view! {
                            <li class="flex items-center gap-3 py-2 text-sm">
                                <div class="h-12 w-12 shrink-0 overflow-hidden bg-cream">
                                    {(!i.image.is_empty()).then(|| view! { <img src=i.image.clone() class="h-full w-full object-cover" alt=""/> })}
                                </div>
                                <div class="flex-1">
                                    <p class="font-medium">{i.name.clone()}{i.is_combo().then(|| view! { <span class="ml-1 bg-brand px-1 text-xs font-semibold text-white">"Combo"</span> })}</p>
                                    <p class="text-xs text-gray-500">{i.variant_label.clone()}{(!i.sku.is_empty()).then(|| format!(" · SKU {}", i.sku))}</p>
                                    {i.combo_items.iter().map(|ci| view! {
                                        <p class="text-xs text-gray-500">"· "{ci.name.clone()}{(!ci.variant_label.is_empty()).then(|| format!(" — {}", ci.variant_label))}" × "{ci.qty * i.quantity}</p>
                                    }).collect_view()}
                                </div>
                                <span class="text-gray-500">{tk(i.price)}" × "{i.quantity}</span>
                                <span class="w-20 text-right font-semibold">{tk(i.price * i.quantity)}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                    <dl class="mt-3 space-y-1 border-t border-gray-100 pt-3 text-sm">
                        <div class="flex justify-between"><dt>{t("Subtotal", "সাবটোটাল")}</dt><dd>{tk(o.subtotal)}</dd></div>
                        <div class="flex justify-between"><dt>{t("Delivery", "ডেলিভারি")}</dt><dd>{tk(o.delivery_fee)}</dd></div>
                        <div class="flex justify-between"><dt>{t("Discount", "ছাড়")}{(!o.coupon_code.is_empty()).then(|| format!(" ({})", o.coupon_code))}</dt><dd>"-"{tk(o.discount)}</dd></div>
                        <div class="flex justify-between text-base font-bold"><dt>{t("Total", "মোট")}</dt><dd>{tk(o.total)}</dd></div>
                        {has_cost.then(|| view! { <div class="flex justify-between text-xs text-gray-500"><dt>{t("Gross profit (items)", "মোট লাভ (আইটেম)")}</dt><dd>{tk(profit)}</dd></div> })}
                    </dl>
                    {(!o.notes.is_empty()).then(|| view! { <p class="mt-3 bg-cream p-2 text-sm"><b>{t("Customer note: ", "কাস্টমারের নোট: ")}</b>{o.notes.clone()}</p> })}
                </div>

                <div class=CARD>
                    <h2 class="mb-3 font-semibold">{t("Edit order", "অর্ডার এডিট")}</h2>
                    <div class="grid gap-3 sm:grid-cols-2">
                        {field(|| "Name / নাম", |s| s.full_name.clone(), |s, v| s.full_name = v)}
                        {field(|| "Phone / ফোন", |s| s.phone.clone(), |s, v| s.phone = v)}
                        {field(|| "District / জেলা", |s| s.district.clone(), |s, v| s.district = v)}
                        {field(|| "Thana / থানা", |s| s.thana.clone(), |s, v| s.thana = v)}
                        <div class="sm:col-span-2">{field(|| "Address / ঠিকানা", |s| s.address.clone(), |s, v| s.address = v)}</div>
                        <div>
                            <label class=LABEL>{t("Delivery fee", "ডেলিভারি চার্জ")}</label>
                            <input class=INPUT inputmode="numeric" disabled=delivered bind:value=fee/>
                        </div>
                        <div>
                            <label class=LABEL>{t("Discount", "ছাড়")}</label>
                            <input class=INPUT inputmode="numeric" disabled=delivered bind:value=discount/>
                        </div>
                        <div class="sm:col-span-2">
                            <label class=LABEL>{t("Staff note (customers never see it)", "স্টাফ নোট (কাস্টমার দেখবে না)")}</label>
                            <textarea class=INPUT rows="2" bind:value=staff_note></textarea>
                        </div>
                    </div>
                    <div class="mt-3 flex items-center gap-3">
                        <button class=BTN_SM disabled=move || save_act.pending().get() on:click=save>{t("Save changes", "সেভ করুন")}</button>
                        <Show when=move || saved.get()><span class="text-sm text-green-700">{t("Saved", "সেভ হয়েছে")}</span></Show>
                    </div>
                </div>
            </div>

            <div class="space-y-4">
                <div class=CARD>
                    <h2 class="mb-3 font-semibold">{t("Status", "স্ট্যাটাস")}</h2>
                    {if d.allowed.is_empty() {
                        view! { <p class="text-sm text-gray-500">{t("This order is final.", "এই অর্ডার চূড়ান্ত।")}</p> }.into_any()
                    } else {
                        let allowed = d.allowed.clone();
                        view! {
                            <div class="space-y-2">
                                <select class=INPUT on:change=move |ev| next.set(event_target_value(&ev))>
                                    {allowed.into_iter().map(|s| {
                                        let s2 = s.clone();
                                        view! { <option value=s.clone()>{move || status_label(&s2, l.get())}</option> }
                                    }).collect_view()}
                                </select>
                                <input class=INPUT placeholder=t("Reason (optional)", "কারণ (ঐচ্ছিক)") bind:value=reason/>
                                <button class=format!("{BTN_SM} w-full justify-center") disabled=move || status_act.pending().get()
                                    on:click=move |_| { error.set(String::new()); status_act.dispatch((next.get(), reason.get())); }>
                                    {t("Update status", "স্ট্যাটাস আপডেট")}
                                </button>
                                <p class="text-xs text-gray-500">{t("Cancelling returns stock; reopening takes it again.", "বাতিল করলে স্টক ফেরত যায়; আবার খুললে স্টক কমে।")}</p>
                            </div>
                        }.into_any()
                    }}
                    <ol class="mt-4 space-y-2 border-t border-gray-100 pt-3">
                        {o.status_history.iter().rev().map(|e| view! {
                            <li class="text-xs">
                                <StatusBadge status=e.status.clone()/>
                                <span class="ml-2 text-gray-500">{date_time(e.at)}</span>
                                {(!e.by.name.is_empty()).then(|| view! { <span class="text-gray-500">" · "{e.by.name.clone()}</span> })}
                                {(!e.reason.is_empty()).then(|| view! { <p class="mt-0.5 text-gray-600">{e.reason.clone()}</p> })}
                            </li>
                        }).collect_view()}
                    </ol>
                </div>

                <div class=CARD>
                    <h2 class="mb-2 font-semibold">{t("Customer", "কাস্টমার")}</h2>
                    <p class="font-medium">{o.shipping.full_name.clone()}</p>
                    <p class="text-sm"><a class="text-brand" href=format!("tel:{}", o.shipping.phone)>{o.shipping.phone.clone()}</a></p>
                    {(!o.shipping.email.is_empty()).then(|| view! { <p class="text-sm text-gray-600">{o.shipping.email.clone()}</p> })}
                    <p class="mt-1 text-sm text-gray-600">{o.shipping.address.clone()}", "{o.shipping.thana.clone()}" "{o.shipping.district.clone()}</p>
                    <div class="mt-3 grid grid-cols-3 gap-2 text-center text-xs">
                        <div class=" bg-gray-50 p-2"><p class="text-lg font-bold">{st.total_orders}</p>{t("orders", "অর্ডার")}</div>
                        <div class=" bg-green-50 p-2"><p class="text-lg font-bold text-green-700">{st.delivered}</p>{t("delivered", "ডেলিভারড")}</div>
                        <div class=" bg-red-50 p-2"><p class="text-lg font-bold text-red-600">{st.cancelled}</p>{t("cancelled", "বাতিল")}</div>
                    </div>
                    {success.map(|s| view! {
                        <p class=if s < 60 { "mt-2 text-sm font-semibold text-red-600" } else { "mt-2 text-sm font-semibold text-green-700" }>
                            {t("Delivery success: ", "ডেলিভারি সফলতা: ")}{s}"%"
                        </p>
                    })}
                    <p class="mt-1 text-xs text-gray-500">{t("Payment: ", "পেমেন্ট: ")}{o.payment_method.clone()}</p>
                </div>

                <div class=CARD>
                    <h2 class="mb-2 font-semibold">{t("Payment", "পেমেন্ট")}</h2>
                    {match o.payment.clone() {
                        None => view! { <p class="text-sm text-gray-500">{t("Cash on delivery — nothing paid online.", "ক্যাশ অন ডেলিভারি — অনলাইনে কিছু পরিশোধ হয়নি।")}</p> }.into_any(),
                        Some(p) if p.gateway.is_empty() => {
                            let verified = p.status == "verified";
                            view! {
                                <div class="space-y-2 text-sm">
                                    <p>{t("Manual payment", "ম্যানুয়াল পেমেন্ট")}" · "{if verified { t("Verified", "যাচাই করা") } else { t("Unverified", "যাচাই বাকি") }}</p>
                                    {(!p.transaction_id.is_empty()).then(|| view! {
                                        <p class="text-xs">"TrxID: "<b>{p.transaction_id.clone()}</b>" · "{p.number.clone()}</p>
                                    })}
                                    <button class=BTN_GHOST on:click=move |_| { pay_act.dispatch(if verified { "unverified".into() } else { "verified".into() }); }>
                                        {if verified { t("Verified — undo", "যাচাই করা — ফেরত নিন") } else { t("Mark verified", "যাচাই করা হিসেবে চিহ্নিত করুন") }}
                                    </button>
                                </div>
                            }.into_any()
                        }
                        Some(p) => {
                            let txn = p.transaction_id.clone();
                            let txn_copy = txn.clone();
                            view! {
                                <div class="space-y-2 text-sm">
                                    <p><b>{crate::model::gateway_name(&p.gateway)}</b>" · "{p.state.clone()}
                                        {(p.state == "paid").then(|| format!(" · {}", tk(p.paid_amount)))}
                                    </p>
                                    {p.risky.then(|| view! {
                                        <p class="bg-red-50 px-2 py-1 text-xs font-semibold text-red-700">
                                            {t("Risky transaction (SSLCommerz risk flag) — verify before shipping.", "ঝুঁকিপূর্ণ লেনদেন (SSLCommerz risk flag) — পাঠানোর আগে যাচাই করুন।")}
                                        </p>
                                    })}
                                    {(!txn.is_empty()).then(|| view! {
                                        <p class="flex items-center gap-2 text-xs">
                                            <span>"TrxID: "<b class="font-mono">{txn.clone()}</b></span>
                                            <button class=BTN_GHOST on:click=move |_| {
                                                let safe: String = txn_copy.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect();
                                                crate::landing::run_js(&format!("navigator.clipboard&&navigator.clipboard.writeText('{safe}')"));
                                            }>{t("Copy", "কপি")}</button>
                                        </p>
                                    })}
                                    {(p.paid_at > 0).then(|| view! {
                                        <p class="text-xs text-gray-500">{t("Paid at ", "পরিশোধের সময় ")}{date_time(p.paid_at)}</p>
                                    })}
                                    {(p.state == "pending" && p.expires_at > 0).then(|| view! {
                                        <p class="text-xs text-gray-500">{t("Expires at ", "মেয়াদ শেষ ")}{date_time(p.expires_at)}</p>
                                    })}
                                    <button class=BTN_GHOST disabled=move || check_act.pending().get()
                                        on:click=move |_| { check_msg.set(String::new()); check_act.dispatch(()); }>
                                        {t("Check status with gateway", "গেটওয়েতে অবস্থা যাচাই করুন")}
                                    </button>
                                    <Show when=move || !check_msg.read().is_empty()>
                                        <p class="text-xs text-gray-600">{move || check_msg.get()}</p>
                                    </Show>
                                </div>
                            }.into_any()
                        }
                    }}
                </div>

                <CourierPanel order=order_for_courier reload/>
                <FraudPanel order_id=fraud_order_id phone=fraud_phone/>

                <Show when=is_admin>
                    <div class=format!("{CARD} space-y-2")>
                        <h2 class="font-semibold text-red-700">{t("Delete order", "অর্ডার মুছুন")}</h2>
                        <p class="text-xs text-gray-500">
                            {t("Admin only. Stock goes back if the parcel never left; shipped or delivered orders do not restock.",
                               "শুধু অ্যাডমিন। পার্সেল না গেলে স্টক ফেরত যাবে; পাঠানো বা ডেলিভারি হওয়া অর্ডারে স্টক ফেরত যাবে না।")}
                        </p>
                        <ConfirmButton
                            label=Signal::derive(move || if l.get() { "অর্ডার মুছুন" } else { "Delete order" })
                            on_confirm=Callback::new(move |_| { error.set(String::new()); delete_act.dispatch(()); })/>
                    </div>
                </Show>
            </div>
        </div>
    }
}

/// Manual order from the panel (phone / Facebook orders): customer, product picker with
/// variant + quantity, delivery charge, COD or manual bKash/Nagad.
#[component]
fn NewOrderForm(reload: Callback<()>) -> impl IntoView {
    let products = Resource::new(|| (), |_| admin_products(false));
    let name = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let address = RwSignal::new(String::new());
    let district = RwSignal::new(String::new());
    let thana = RwSignal::new(String::new());
    let notes = RwSignal::new(String::new());
    let fee = RwSignal::new(String::new());
    let discount = RwSignal::new("0".to_string());
    let payment = RwSignal::new("cash-on-delivery".to_string());
    let txn = RwSignal::new(String::new());
    let sender = RwSignal::new(String::new());
    let status = RwSignal::new("confirmed".to_string());
    let chosen = RwSignal::new(String::new());
    let variant = RwSignal::new(String::new());
    let qty = RwSignal::new("1".to_string());
    let lines = RwSignal::new(Vec::<CartLine>::new());
    let error = RwSignal::new(String::new());
    let created = RwSignal::new(String::new());

    let find_product = move |id: &str| -> Option<Product> {
        products.get_untracked().and_then(Result::ok).and_then(|list| list.into_iter().find(|p| p.id == id))
    };
    let add_line = move |_| {
        error.set(String::new());
        let Some(p) = find_product(&chosen.get()) else {
            error.set("Choose a product first".into());
            return;
        };
        if !p.variants.is_empty() && variant.get().is_empty() {
            error.set(format!("Choose the options for {}", p.name));
            return;
        }
        let q: i64 = qty.get().trim().parse().unwrap_or(0);
        if q < 1 {
            error.set("Quantity must be at least 1".into());
            return;
        }
        lines.update(|l| l.push(CartLine { product_id: p.id.clone(), variant_id: variant.get(), quantity: q, ..Default::default() }));
    };
    let create = Action::new(|input: &ManualOrderInput| manual_create_order(input.clone()));
    Effect::new(move |_| match create.value().get() {
        Some(Ok(o)) => {
            error.set(String::new());
            created.set(o.order_id.clone());
            lines.set(vec![]);
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let submit = move |_| {
        error.set(String::new());
        created.set(String::new());
        if lines.read().is_empty() {
            error.set("Add at least one product".into());
            return;
        }
        let fee_value = if fee.get().trim().is_empty() {
            None
        } else {
            match fee.get().trim().parse::<i64>() {
                Ok(f) => Some(f),
                Err(_) => {
                    error.set("Delivery charge must be a number".into());
                    return;
                }
            }
        };
        let discount_value: i64 = discount.get().trim().parse().unwrap_or(-1);
        if discount_value < 0 {
            error.set("Discount must be a number".into());
            return;
        }
        create.dispatch(ManualOrderInput {
            items: lines.get(),
            shipping: Shipping {
                full_name: name.get(),
                phone: phone.get(),
                email: String::new(),
                address: address.get(),
                district: district.get(),
                thana: thana.get(),
            },
            notes: notes.get(),
            delivery_fee: fee_value,
            discount: discount_value,
            payment_method: payment.get(),
            transaction_id: txn.get(),
            sender_number: sender.get(),
            status: status.get(),
        });
    };
    let line_label = move |line: &CartLine| -> String {
        match find_product(&line.product_id) {
            Some(p) => {
                let v = p.variants.iter().find(|v| v.id == line.variant_id);
                let price = v.map(|v| v.price).unwrap_or(p.price);
                format!("{}{} — {} x{} = {}", p.name, v.map(|v| format!(" ({})", v.label)).unwrap_or_default(), tk(price), line.quantity, tk(price * line.quantity))
            }
            None => line.product_id.clone(),
        }
    };
    view! {
        <div class=format!("{CARD} space-y-4")>
            <h2 class="font-semibold">{t("New order (manual)", "নতুন অর্ডার (ম্যানুয়াল)")}</h2>
            <ErrorLine msg=error/>
            <Show when=move || !created.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">
                    {t("Order created: ", "অর্ডার তৈরি হয়েছে: ")}
                    <a class="font-mono font-semibold underline" href=move || format!("/admin/orders/{}", created.get())>{move || created.get()}</a>
                </p>
            </Show>
            <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                <div><label class=LABEL>{t("Customer name", "কাস্টমারের নাম")}</label><input class=INPUT bind:value=name/></div>
                <div><label class=LABEL>{t("Phone", "ফোন")}</label><input class=INPUT inputmode="tel" placeholder="01XXXXXXXXX" bind:value=phone/></div>
                <div><label class=LABEL>{t("District", "জেলা")}</label><input class=INPUT bind:value=district/></div>
                <div class="sm:col-span-2"><label class=LABEL>{t("Address", "ঠিকানা")}</label><input class=INPUT bind:value=address/></div>
                <div><label class=LABEL>{t("Thana", "থানা")}</label><input class=INPUT bind:value=thana/></div>
            </div>

            <div class="space-y-2 border-t border-gray-100 pt-3">
                <h3 class="text-sm font-semibold">{t("Products", "পণ্য")}</h3>
                <Transition fallback=Loading>
                    {move || products.get().map(|r| match r {
                        Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                        Ok(list) => {
                            let list_for_variants = list.clone();
                            view! {
                                <div class="grid gap-2 sm:grid-cols-[1fr_1fr_auto_auto]">
                                    <select class=INPUT aria-label="Product" on:change=move |ev| { chosen.set(event_target_value(&ev)); variant.set(String::new()); }>
                                        <option value="">{t("Choose product", "পণ্য বেছে নিন")}</option>
                                        {list.into_iter().map(|p| view! {
                                            <option value=p.id.clone()>{p.name.clone()}" — "{tk(p.price)}</option>
                                        }).collect_view()}
                                    </select>
                                    {move || {
                                        let p = list_for_variants.iter().find(|p| p.id == chosen.get());
                                        match p {
                                            Some(p) if !p.variants.is_empty() => {
                                                let variants = p.variants.clone();
                                                view! {
                                                    <select class=INPUT aria-label="Variant" on:change=move |ev| variant.set(event_target_value(&ev))>
                                                        <option value="">{t("Choose options", "অপশন বেছে নিন")}</option>
                                                        {variants.into_iter().filter(|v| v.is_active).map(|v| view! {
                                                            <option value=v.id.clone()>{v.label.clone()}" — "{tk(v.price)}" ("{v.stock}")"</option>
                                                        }).collect_view()}
                                                    </select>
                                                }.into_any()
                                            }
                                            _ => view! { <span></span> }.into_any(),
                                        }
                                    }}
                                    <input class=format!("{INPUT} w-20") type="number" min="1" aria-label="Quantity" bind:value=qty/>
                                    <button class=BTN_GHOST on:click=add_line>{t("Add", "যোগ করুন")}</button>
                                </div>
                            }.into_any()
                        }
                    })}
                </Transition>
                <ul class="divide-y divide-gray-100 text-sm">
                    {move || lines.get().into_iter().enumerate().map(|(i, line)| view! {
                        <li class="flex items-center gap-3 py-1.5">
                            <span class="flex-1">{line_label(&line)}</span>
                            <button class="text-xs font-semibold text-red-600 hover:bg-red-50 px-2 py-1"
                                on:click=move |_| lines.update(|l| { l.remove(i); })>
                                {t("Remove", "বাদ দিন")}
                            </button>
                        </li>
                    }).collect_view()}
                </ul>
            </div>

            <div class="grid gap-3 border-t border-gray-100 pt-3 sm:grid-cols-2 lg:grid-cols-4">
                <div>
                    <label class=LABEL>{t("Delivery charge (blank = by district)", "ডেলিভারি চার্জ (খালি = জেলা অনুযায়ী)")}</label>
                    <input class=INPUT inputmode="numeric" bind:value=fee/>
                </div>
                <div>
                    <label class=LABEL>{t("Discount", "ছাড়")}</label>
                    <input class=INPUT inputmode="numeric" bind:value=discount/>
                </div>
                <div>
                    <label class=LABEL>{t("Payment", "পেমেন্ট")}</label>
                    <select class=INPUT on:change=move |ev| payment.set(event_target_value(&ev))>
                        <option value="cash-on-delivery">{t("Cash on delivery", "ক্যাশ অন ডেলিভারি")}</option>
                        <option value="bkash">"bKash (manual)"</option>
                        <option value="nagad">"Nagad (manual)"</option>
                    </select>
                </div>
                <div>
                    <label class=LABEL>{t("Starting status", "শুরুর স্ট্যাটাস")}</label>
                    <select class=INPUT on:change=move |ev| status.set(event_target_value(&ev))>
                        <option value="pending">{t("Pending", "অপেক্ষমাণ")}</option>
                        <option value="confirmed" selected=true>{t("Confirmed", "নিশ্চিত")}</option>
                        <option value="Processing">{t("Processing", "প্রসেসিং")}</option>
                    </select>
                </div>
                <Show when=move || payment.get() != "cash-on-delivery">
                    <div><label class=LABEL>{t("Transaction ID", "ট্রানজ্যাকশন আইডি")}</label><input class=INPUT bind:value=txn/></div>
                    <div><label class=LABEL>{t("Sender number", "প্রেরকের নম্বর")}</label><input class=INPUT inputmode="tel" bind:value=sender/></div>
                </Show>
                <div class="sm:col-span-2">
                    <label class=LABEL>{t("Note", "নোট")}</label>
                    <input class=INPUT bind:value=notes/>
                </div>
            </div>
            <button class=BTN_SM disabled=move || create.pending().get() on:click=submit>
                {t("Create order", "অর্ডার তৈরি করুন")}
            </button>
        </div>
    }
}
