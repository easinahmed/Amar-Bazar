use super::*;
use crate::api::orders::*;
use crate::model::{tk, Order, Shipping, ORDER_STATUSES};
use leptos_router::hooks::{use_params_map, use_query_map};

const TABS: [(&str, &str, &str); 5] = [
    ("", "All", "সব"),
    ("processing", "Processing", "প্রসেসিং"),
    ("shipped", "Shipped", "পাঠানো"),
    ("delivered", "Delivered", "ডেলিভারি"),
    ("cancelled", "Cancelled", "বাতিল"),
];

fn tab_count(c: &TabCounts, tab: &str) -> u64 {
    match tab {
        "processing" => c.processing,
        "shipped" => c.shipped,
        "delivered" => c.delivered,
        "cancelled" => c.cancelled,
        _ => c.all,
    }
}

fn csv_href(q: &OrderQuery) -> String {
    let e = crate::ui::encode;
    format!("/api/orders/export.csv?status={}&q={}&from={}&to={}&payment={}&sort={}", e(&q.status), e(&q.q), e(&q.from), e(&q.to), e(&q.payment), e(&q.sort))
}

#[component]
pub fn Orders() -> impl IntoView {
    let start = use_query_map().get_untracked().get("status").unwrap_or_default();
    let query = RwSignal::new(OrderQuery { status: start, page: 1, ..Default::default() });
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
    let l = expect_context::<Lang>().0;
    let set_q = move |f: &dyn Fn(&mut OrderQuery)| query.update(|q| {
        f(q);
        q.page = 1;
    });
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Orders", "অর্ডার")}</h1>
                <a class=format!("{BTN_GHOST} ml-auto") href=move || csv_href(&query.get())>{t("Export CSV", "CSV ডাউনলোড")}</a>
            </div>

            // Counts read the page resource, so they sit inside a Transition (server rendering waits on it).
            <Transition fallback=|| ()>
            <div class="no-scrollbar flex gap-1 overflow-x-auto border-b border-gray-200">
                {TABS.iter().map(|(k, en, bn)| {
                    let (k, en, bn) = (*k, *en, *bn);
                    let count = move || page.get().and_then(Result::ok).map(|p| tab_count(&p.counts, k).to_string()).unwrap_or_default();
                    view! {
                        <button
                            class=move || if query.read().status == k { "shrink-0 border-b-2 border-brand px-3 py-2 text-sm font-semibold text-brand" } else { "shrink-0 border-b-2 border-transparent px-3 py-2 text-sm text-gray-600 hover:text-ink" }
                            on:click=move |_| { selected.set(vec![]); set_q(&|q| q.status = k.to_string()) }
                        >
                            {move || if l.get() { bn } else { en }}" "
                            <span class="rounded-full bg-gray-100 px-1.5 text-xs text-gray-600">{count}</span>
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
                </select>
                <select class=INPUT aria-label="Sort" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.sort = v.clone()) }>
                    <option value="-created_at">{t("Newest", "নতুন আগে")}</option>
                    <option value="created_at">{t("Oldest", "পুরনো আগে")}</option>
                    <option value="-total">{t("Highest total", "বেশি টাকা")}</option>
                    <option value="total">{t("Lowest total", "কম টাকা")}</option>
                </select>
            </div>

            <Show when=move || !selected.read().is_empty()>
                <div class="flex flex-wrap items-center gap-2 rounded-lg bg-forest px-3 py-2 text-sm text-white">
                    <span>{move || selected.read().len()}" "{t("selected", "নির্বাচিত")}</span>
                    <select class="rounded bg-white px-2 py-1 text-ink" on:change=move |ev| bulk_to.set(event_target_value(&ev))>
                        {ORDER_STATUSES.iter().map(|s| {
                            let s = *s;
                            view! { <option value=s selected=move || bulk_to.get() == s>{move || status_label(s, l.get())}</option> }
                        }).collect_view()}
                    </select>
                    <button class=BTN_SM disabled=move || bulk.pending().get() on:click=move |_| { bulk.dispatch((selected.get(), bulk_to.get())); }>
                        {t("Change status", "স্ট্যাটাস বদলান")}
                    </button>
                    <button class="ml-auto text-white/70 hover:text-white" on:click=move |_| selected.set(vec![])>{t("Clear", "বাদ দিন")}</button>
                </div>
            </Show>
            <Show when=move || !notice.read().is_empty()>
                <p class="rounded-md bg-blue-50 px-3 py-2 text-sm text-blue-800">{move || notice.get()}</p>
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
                                            <th class=TH>{t("Date", "তারিখ")}</th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y divide-gray-100">
                                        {p.items.is_empty().then(|| view! { <tr><td colspan="7" class="py-10 text-center text-gray-500">{t("No orders", "কোনো অর্ডার নেই")}</td></tr> })}
                                        {p.items.into_iter().map(|o| view! { <OrderRow o selected/> }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                            <div class="flex items-center justify-between text-sm text-gray-600">
                                <span>{p.total}" "{t("orders", "টি অর্ডার")}</span>
                                <div class="flex items-center gap-2">
                                    <button class=BTN_GHOST disabled=cur <= 1 on:click=move |_| query.update(|q| q.page = cur - 1)>"‹"</button>
                                    <span>{cur}" / "{pages.max(1)}</span>
                                    <button class=BTN_GHOST disabled=cur as i64 >= pages on:click=move |_| query.update(|q| q.page = cur + 1)>"›"</button>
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
        </div>
        <ErrorLine msg=error/>
        <div class="grid gap-4 lg:grid-cols-3">
            <div class="space-y-4 lg:col-span-2">
                <div class=CARD>
                    <h2 class="mb-3 font-semibold">{t("Items", "আইটেম")}</h2>
                    <ul class="divide-y divide-gray-100">
                        {o.items.iter().map(|i| view! {
                            <li class="flex items-center gap-3 py-2 text-sm">
                                <div class="h-12 w-12 shrink-0 overflow-hidden rounded bg-cream">
                                    {(!i.image.is_empty()).then(|| view! { <img src=i.image.clone() class="h-full w-full object-cover" alt=""/> })}
                                </div>
                                <div class="flex-1">
                                    <p class="font-medium">{i.name.clone()}</p>
                                    <p class="text-xs text-gray-500">{i.variant_label.clone()}{(!i.sku.is_empty()).then(|| format!(" · SKU {}", i.sku))}</p>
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
                    {(!o.notes.is_empty()).then(|| view! { <p class="mt-3 rounded bg-cream p-2 text-sm"><b>{t("Customer note: ", "কাস্টমারের নোট: ")}</b>{o.notes.clone()}</p> })}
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
                        <div class="rounded bg-gray-50 p-2"><p class="text-lg font-bold">{st.total_orders}</p>{t("orders", "অর্ডার")}</div>
                        <div class="rounded bg-green-50 p-2"><p class="text-lg font-bold text-green-700">{st.delivered}</p>{t("delivered", "ডেলিভারড")}</div>
                        <div class="rounded bg-red-50 p-2"><p class="text-lg font-bold text-red-600">{st.cancelled}</p>{t("cancelled", "বাতিল")}</div>
                    </div>
                    {success.map(|s| view! {
                        <p class=if s < 60 { "mt-2 text-sm font-semibold text-red-600" } else { "mt-2 text-sm font-semibold text-green-700" }>
                            {t("Delivery success: ", "ডেলিভারি সফলতা: ")}{s}"%"
                        </p>
                    })}
                    <p class="mt-1 text-xs text-gray-500">{t("Payment: ", "পেমেন্ট: ")}{o.payment_method.clone()}</p>
                    {o.payment.clone().filter(|p| !p.transaction_id.is_empty()).map(|p| {
                        let verified = p.status == "verified";
                        view! {
                            <div class="mt-2 rounded bg-gray-50 p-2 text-xs">
                                <p>"TrxID: "<b>{p.transaction_id.clone()}</b>" · "{p.number.clone()}</p>
                                <button class=BTN_GHOST on:click=move |_| { pay_act.dispatch(if verified { "unverified".into() } else { "verified".into() }); }>
                                    {if verified { "✓ Verified — undo" } else { "Mark verified" }}
                                </button>
                            </div>
                        }
                    })}
                </div>
            </div>
        </div>
    }
}
