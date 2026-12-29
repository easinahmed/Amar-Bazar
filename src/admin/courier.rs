//! Courier page (/admin/courier): provider settings, test, dispatch tiles, quick dispatch.
//! Also the order-detail courier + fraud panels and the Pathao area picker.

use super::*;
use crate::api::courier::*;
use crate::model::{courier_name, tk, CourierSettings, FraudCheck, Order};

/// (provider, display name, [(credential key, EN label, BN label)])
const PROVIDERS: [(&str, &str, &[(&str, &str, &str)]); 2] = [
    ("steadfast", "Steadfast", &[("api_key", "API key", "API কী"), ("secret_key", "Secret key", "সিক্রেট কী")]),
    (
        "pathao",
        "Pathao",
        &[
            ("client_id", "Client ID", "ক্লায়েন্ট আইডি"),
            ("client_secret", "Client secret", "ক্লায়েন্ট সিক্রেট"),
            ("username", "Username (email)", "ইউজারনেম (ইমেইল)"),
            ("password", "Password", "পাসওয়ার্ড"),
            ("store_id", "Store ID", "স্টোর আইডি"),
        ],
    ),
];

#[component]
pub fn CourierPage() -> impl IntoView {
    let overview = Resource::new(|| (), |_| courier_overview());
    let reload = Callback::new(move |_| overview.refetch());
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Courier", "কুরিয়ার")}</h1>
            <p class="text-sm text-gray-600">
                {t("Credentials are stored on the server and shown masked only. Leave a credential field as it is to keep the saved value; type a new value to replace it. Until credentials are saved, dispatch is switched off and orders are never changed by a failed attempt.",
                   "তথ্য সার্ভারে থাকে এবং শুধু আড়াল করে দেখানো হয়। সেভ করা মান রাখতে ফিল্ডটি যেমন আছে তেমন রাখুন; বদলাতে নতুন মান লিখুন। তথ্য সেভ না করা পর্যন্ত ডিসপ্যাচ বন্ধ থাকবে এবং ব্যর্থ চেষ্টায় অর্ডার বদলাবে না।")}
            </p>
            <Transition fallback=Loading>
                {move || overview.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(o) => {
                        let tiles = [
                            (o.ready_to_ship, "Ready to send", "পাঠানোর জন্য তৈরি"),
                            (o.with_courier, "With the courier", "কুরিয়ারের কাছে"),
                            (o.sent_steadfast, "Sent with Steadfast", "Steadfast-এ পাঠানো"),
                            (o.sent_pathao, "Sent with Pathao", "Pathao-তে পাঠানো"),
                        ];
                        view! {
                            <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                {tiles.into_iter().map(|(n, en, bn)| view! {
                                    <div class=CARD>
                                        <p class="text-2xl font-bold">{n}</p>
                                        <p class="text-xs text-gray-500">{t(en, bn)}</p>
                                    </div>
                                }).collect_view()}
                            </div>
                            <div class="grid gap-4 lg:grid-cols-2">
                                {o.settings.into_iter().map(|s| view! { <ProviderCard initial=s reload/> }).collect_view()}
                            </div>
                            <QuickDispatch orders=o.quick_dispatch reload/>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

#[component]
fn ProviderCard(initial: CourierSettings, reload: Callback<()>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let provider = initial.id.clone();
    let fields = PROVIDERS.iter().find(|(p, _, _)| *p == provider).map(|(_, _, f)| *f).unwrap_or(&[]);
    let title = courier_name(&provider);
    let settings = RwSignal::new(initial);
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let save = Action::new(|s: &CourierSettings| courier_settings_save(s.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(all)) => {
            if let Some(s) = all.into_iter().find(|s| s.id == settings.read_untracked().id) {
                settings.set(s);
            }
            error.set(String::new());
            notice.set(if l.get_untracked() { "সেভ হয়েছে।" } else { "Saved." }.into());
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let test = Action::new(|p: &String| courier_test(p.clone()));
    Effect::new(move |_| match test.value().get() {
        Some(Ok(r)) => {
            error.set(String::new());
            notice.set(r.message.clone());
            settings.update(|s| {
                s.last_test_at = r.tested_at;
                s.last_test_result = r.message.clone();
            });
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let provider_for_test = provider.clone();
    view! {
        <div class=format!("{CARD} space-y-3")>
            <div class="flex flex-wrap items-center gap-3">
                <h2 class="text-lg font-semibold">{title}</h2>
                {move || {
                    let s = settings.read();
                    let (cls, en, bn) = if s.configured() {
                        ("bg-green-100 text-green-800", "Ready", "তৈরি")
                    } else if s.enabled {
                        ("bg-amber-100 text-amber-800", "Credentials incomplete", "তথ্য অসম্পূর্ণ")
                    } else {
                        ("bg-gray-100 text-gray-600", "Switched off", "বন্ধ")
                    };
                    view! { <span class=format!("px-2 py-0.5 text-xs font-semibold {cls}")>{if l.get() { bn } else { en }}</span> }
                }}
                <label class="ml-auto flex items-center gap-2 text-sm font-semibold">
                    <input type="checkbox"
                        prop:checked=move || settings.read().enabled
                        on:change=move |ev| settings.update(|s| s.enabled = event_target_checked(&ev))/>
                    {t("Enabled", "চালু")}
                </label>
                <label class="flex items-center gap-2 text-sm font-semibold">
                    <input type="checkbox"
                        prop:checked=move || settings.read().is_default
                        on:change=move |ev| settings.update(|s| s.is_default = event_target_checked(&ev))/>
                    {t("Default courier", "ডিফল্ট কুরিয়ার")}
                </label>
            </div>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-amber-50 px-3 py-2 text-sm text-amber-900">{move || notice.get()}</p>
            </Show>
            <div class="grid gap-3 sm:grid-cols-2">
                {fields.iter().map(|(field, en, bn)| {
                    let (field, en, bn) = (*field, *en, *bn);
                    view! {
                        <div>
                            <label class=LABEL>{move || if l.get() { bn } else { en }}</label>
                            <input class=INPUT type="text" autocomplete="off" spellcheck="false"
                                placeholder=t("Type to set or replace", "সেট/বদলাতে লিখুন")
                                prop:value=move || settings.read().credentials.get(field).cloned().unwrap_or_default()
                                on:input=move |ev| settings.update(|s| { s.credentials.insert(field.to_string(), event_target_value(&ev)); })/>
                        </div>
                    }
                }).collect_view()}
                <div>
                    <label class=LABEL>{t("API base URL (optional)", "API বেস URL (ঐচ্ছিক)")}</label>
                    <input class=INPUT type="text" autocomplete="off" spellcheck="false" placeholder="https://…"
                        prop:value=move || settings.read().base_url.clone()
                        on:input=move |ev| settings.update(|s| s.base_url = event_target_value(&ev))/>
                </div>
                {(provider == "pathao").then(|| view! {
                    <div>
                        <label class=LABEL>{t("Parcel weight (kg)", "পার্সেলের ওজন (কেজি)")}</label>
                        <input class=INPUT type="number" step="0.1" min="0.1"
                            prop:value=move || settings.read().weight_kg.to_string()
                            on:input=move |ev| settings.update(|s| s.weight_kg = event_target_value(&ev).trim().parse().unwrap_or(0.0))/>
                    </div>
                })}
            </div>
            <div class="flex flex-wrap items-center gap-3 border-t border-gray-100 pt-3">
                <button class=BTN_SM disabled=move || save.pending().get()
                    on:click=move |_| { error.set(String::new()); notice.set(String::new()); save.dispatch(settings.get()); }>
                    {t("Save settings", "সেটিংস সেভ করুন")}
                </button>
                <button class=BTN_GHOST disabled=move || test.pending().get()
                    on:click=move |_| { error.set(String::new()); notice.set(String::new()); test.dispatch(provider_for_test.clone()); }>
                    {t("Test connection", "সংযোগ টেস্ট করুন")}
                </button>
                <span class="text-xs text-gray-500">
                    {move || {
                        let s = settings.read();
                        if s.last_test_at > 0 {
                            format!("{} · {}", date_time(s.last_test_at), s.last_test_result)
                        } else if l.get() {
                            "এখনো টেস্ট হয়নি".to_string()
                        } else {
                            "Not tested yet".to_string()
                        }
                    }}
                </span>
            </div>
        </div>
    }
}

#[component]
fn QuickDispatch(orders: Vec<Order>, reload: Callback<()>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let provider = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let dispatch = Action::new(move |id: &String| {
        let p = provider.get_untracked();
        let id = id.clone();
        async move { dispatch_order(id, p).await }
    });
    Effect::new(move |_| match dispatch.value().get() {
        Some(Ok(o)) => {
            error.set(String::new());
            notice.set(format!("{} → {} ({})", o.order_id, courier_name(&o.courier.provider), o.courier.consignment_id));
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class=format!("{CARD} space-y-3")>
            <div class="flex flex-wrap items-center gap-3">
                <h2 class="font-semibold">{t("Quick dispatch — confirmed and processing orders", "দ্রুত ডিসপ্যাচ — নিশ্চিত ও প্রসেসিং অর্ডার")}</h2>
                <select class=format!("{INPUT} ml-auto w-auto") aria-label="Courier"
                    on:change=move |ev| provider.set(event_target_value(&ev))>
                    <option value="">{t("Default courier", "ডিফল্ট কুরিয়ার")}</option>
                    <option value="steadfast">"Steadfast"</option>
                    <option value="pathao">"Pathao"</option>
                </select>
                <button class=BTN_GHOST on:click=move |_| reload.run(())>{t("Refresh", "রিফ্রেশ")}</button>
            </div>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            {if orders.is_empty() {
                view! { <p class="py-6 text-center text-sm text-gray-500">{t("Nothing waiting to be sent.", "পাঠানোর মতো কিছু নেই।")}</p> }.into_any()
            } else {
                view! {
                    <div class="overflow-x-auto">
                        <table class="min-w-full text-sm">
                            <thead class="bg-gray-50"><tr>
                                <th class=TH>{t("Order", "অর্ডার")}</th>
                                <th class=TH>{t("Customer", "কাস্টমার")}</th>
                                <th class=TH>{t("Amount", "পরিমাণ")}</th>
                                <th class=TH>{t("Status", "স্ট্যাটাস")}</th>
                                <th class=TH>{t("Consignment", "কনসাইনমেন্ট")}</th>
                                <th class=TH></th>
                            </tr></thead>
                            <tbody class="divide-y divide-gray-100">
                                {orders.into_iter().map(|o| {
                                    let id = o.order_id.clone();
                                    let consignment = if o.courier.consignment_id.is_empty() { "—".to_string() } else { o.courier.consignment_id.clone() };
                                    view! {
                                        <tr class="hover:bg-gray-50">
                                            <td class=TD><a href=format!("/admin/orders/{}", o.order_id) class="font-mono text-xs font-semibold text-brand hover:underline">{o.order_id.clone()}</a></td>
                                            <td class=TD>
                                                <p class="font-medium">{o.customer_name.clone()}</p>
                                                <p class="text-xs text-gray-500">{o.shipping.phone.clone()}" · "{o.shipping.district.clone()}</p>
                                            </td>
                                            <td class=format!("{TD} font-semibold")>{tk(o.total)}</td>
                                            <td class=TD><StatusBadge status=o.status.clone()/></td>
                                            <td class=format!("{TD} text-xs text-gray-500")>{consignment}</td>
                                            <td class=TD>
                                                <ConfirmButton
                                                    label=Signal::derive(move || if l.get() { "কুরিয়ারে পাঠান" } else { "Send to courier" })
                                                    cls=BTN_SM
                                                    on_confirm=Callback::new(move |_| { error.set(String::new()); notice.set(String::new()); dispatch.dispatch(id.clone()); })/>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

// ---------- order detail panels ----------

/// Courier actions on one order: dispatch, refresh status, Pathao area picker.
#[component]
pub fn CourierPanel(order: Order, reload: Callback<()>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let provider = RwSignal::new(if order.courier.provider.is_empty() { String::new() } else { order.courier.provider.clone() });
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let oid = order.order_id.clone();
    let dispatch = Action::new(move |p: &String| dispatch_order(oid.clone(), p.clone()));
    Effect::new(move |_| match dispatch.value().get() {
        Some(Ok(o)) => {
            error.set(String::new());
            notice.set(format!("{} ({})", courier_name(&o.courier.provider), o.courier.consignment_id));
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let oid = order.order_id.clone();
    let refresh = Action::new(move |_: &()| refresh_courier_status(oid.clone()));
    Effect::new(move |_| match refresh.value().get() {
        Some(Ok(_)) => {
            error.set(String::new());
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let c = order.courier.clone();
    let dispatched = !c.consignment_id.is_empty();
    let can_dispatch = crate::rules::dispatchable(&order.status) && !dispatched;
    let order_for_picker = order.clone();
    let picker_is_pathao = order.courier.provider == "pathao";
    view! {
        <div class=format!("{CARD} space-y-3")>
            <h2 class="font-semibold">{t("Courier", "কুরিয়ার")}</h2>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            {dispatched.then(|| view! {
                <dl class="space-y-1 text-sm">
                    <div class="flex justify-between"><dt class="text-gray-500">{t("Provider", "প্রোভাইডার")}</dt><dd class="font-semibold">{courier_name(&c.provider)}</dd></div>
                    <div class="flex justify-between"><dt class="text-gray-500">{t("Consignment", "কনসাইনমেন্ট")}</dt><dd class="font-mono text-xs">{c.consignment_id.clone()}</dd></div>
                    {(!c.tracking_code.is_empty() && c.tracking_code != c.consignment_id).then(|| view! {
                        <div class="flex justify-between"><dt class="text-gray-500">{t("Tracking code", "ট্র্যাকিং কোড")}</dt><dd class="font-mono text-xs">{c.tracking_code.clone()}</dd></div>
                    })}
                    <div class="flex justify-between"><dt class="text-gray-500">{t("Courier status", "কুরিয়ার স্ট্যাটাস")}</dt><dd>{if c.status.is_empty() { "—".to_string() } else { c.status.clone() }}</dd></div>
                    <div class="flex justify-between"><dt class="text-gray-500">{t("Cash to collect", "সংগ্রহের টাকা")}</dt><dd class="font-semibold">{tk(c.cod_amount)}</dd></div>
                    {(c.dispatched_at > 0).then(|| view! {
                        <div class="flex justify-between"><dt class="text-gray-500">{t("Dispatched", "পাঠানো হয়েছে")}</dt><dd class="text-xs">{date_time(c.dispatched_at)}</dd></div>
                    })}
                </dl>
                <button class=BTN_GHOST disabled=move || refresh.pending().get()
                    on:click=move |_| { error.set(String::new()); refresh.dispatch(()); }>
                    {t("Refresh courier status", "কুরিয়ার স্ট্যাটাস রিফ্রেশ")}
                </button>
            })}
            {can_dispatch.then(|| view! {
                <div class="space-y-2">
                    <label class=LABEL>{t("Send with", "যার মাধ্যমে পাঠাবেন")}</label>
                    <select class=INPUT on:change=move |ev| provider.set(event_target_value(&ev))>
                        <option value="" selected=move || provider.get().is_empty()>{t("Default courier", "ডিফল্ট কুরিয়ার")}</option>
                        <option value="steadfast" selected=move || provider.get() == "steadfast">"Steadfast"</option>
                        <option value="pathao" selected=move || provider.get() == "pathao">"Pathao"</option>
                    </select>
                    <ConfirmButton
                        label=Signal::derive(move || if l.get() { "কুরিয়ারে পাঠান" } else { "Send to courier" })
                        cls="inline-flex w-full items-center justify-center gap-1 bg-brand px-3 py-1.5 text-xs font-semibold text-white hover:bg-brand-dark disabled:opacity-50"
                        on_confirm=Callback::new(move |_| { error.set(String::new()); notice.set(String::new()); dispatch.dispatch(provider.get()); })/>
                    <p class="text-xs text-gray-500">
                        {t("Dispatch marks the order Shipped. If the courier is not configured, nothing changes.",
                           "ডিসপ্যাচ করলে অর্ডার Shipped হবে। কুরিয়ার সেট করা না থাকলে কিছুই বদলাবে না।")}
                    </p>
                </div>
            })}
            <Show when=move || provider.get() == "pathao" || picker_is_pathao>
                <PathaoPicker order=order_for_picker.clone() reload/>
            </Show>
        </div>
    }
}

/// Pathao city / zone / area selects. Without Pathao credentials the lists cannot load,
/// so the panel says so plainly and shows any location already saved.
#[component]
fn PathaoPicker(order: Order, reload: Callback<()>) -> impl IntoView {
    let city = RwSignal::new(order.courier.pathao_city_id);
    let zone = RwSignal::new(order.courier.pathao_zone_id);
    let area = RwSignal::new(order.courier.pathao_area_id);
    let city_name = RwSignal::new(order.courier.pathao_city_name.clone());
    let zone_name = RwSignal::new(order.courier.pathao_zone_name.clone());
    let area_name = RwSignal::new(order.courier.pathao_area_name.clone());
    let error = RwSignal::new(String::new());
    let saved = RwSignal::new(false);

    let cities = Resource::new(|| (), |_| pathao_cities());
    let zones = Resource::new(move || city.get(), |c| async move { if c <= 0 { Ok(vec![]) } else { pathao_zones(c).await } });
    let areas = Resource::new(move || zone.get(), |z| async move { if z <= 0 { Ok(vec![]) } else { pathao_areas(z).await } });

    let oid = order.order_id.clone();
    let save = Action::new(move |_: &()| {
        set_pathao_location(oid.clone(), city.get_untracked(), zone.get_untracked(), area.get_untracked(), city_name.get_untracked(), zone_name.get_untracked(), area_name.get_untracked())
    });
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            error.set(String::new());
            saved.set(true);
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let saved_location = [order.courier.pathao_city_name.as_str(), order.courier.pathao_zone_name.as_str(), order.courier.pathao_area_name.as_str()]
        .iter()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" / ");
    view! {
        <div class="space-y-2 border-t border-gray-100 pt-3">
            <h3 class="text-sm font-semibold">{t("Pathao delivery area", "Pathao ডেলিভারি এলাকা")}</h3>
            {(!saved_location.is_empty()).then(|| view! {
                <p class="text-xs text-gray-600">{t("Saved: ", "সেভ করা: ")}{saved_location}</p>
            })}
            <ErrorLine msg=error/>
            <Transition fallback=Loading>
                {move || cities.get().map(|r| match r {
                    Err(e) => view! {
                        <p class="bg-amber-50 px-3 py-2 text-xs text-amber-900">
                            {t("Pathao areas cannot be loaded yet: ", "Pathao এলাকা এখনো লোড করা যাচ্ছে না: ")}{err_text(&e)}
                        </p>
                    }.into_any(),
                    Ok(list) => view! {
                        <div class="space-y-2">
                            <div>
                                <label class=LABEL>{t("City", "শহর")}</label>
                                <select class=INPUT on:change=move |ev| {
                                    let id: i64 = event_target_value(&ev).parse().unwrap_or(0);
                                    city.set(id);
                                    zone.set(0);
                                    area.set(0);
                                    zone_name.set(String::new());
                                    area_name.set(String::new());
                                    city_name.set(list.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default());
                                }>
                                    <option value="0">{t("Choose city", "শহর বেছে নিন")}</option>
                                    {list.clone().into_iter().map(|p| view! {
                                        <option value=p.id.to_string() selected=move || city.get() == p.id>{p.name.clone()}</option>
                                    }).collect_view()}
                                </select>
                            </div>
                            <Transition fallback=|| ()>
                                {move || zones.get().map(|r| match r {
                                    Err(e) => view! { <p class="text-xs text-red-600">{err_text(&e)}</p> }.into_any(),
                                    Ok(list) if !list.is_empty() => view! {
                                        <div>
                                            <label class=LABEL>{t("Zone", "জোন")}</label>
                                            <select class=INPUT on:change=move |ev| {
                                                let id: i64 = event_target_value(&ev).parse().unwrap_or(0);
                                                zone.set(id);
                                                area.set(0);
                                                area_name.set(String::new());
                                                zone_name.set(list.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default());
                                            }>
                                                <option value="0">{t("Choose zone", "জোন বেছে নিন")}</option>
                                                {list.clone().into_iter().map(|p| view! {
                                                    <option value=p.id.to_string() selected=move || zone.get() == p.id>{p.name.clone()}</option>
                                                }).collect_view()}
                                            </select>
                                        </div>
                                    }.into_any(),
                                    Ok(_) => view! { <span></span> }.into_any(),
                                })}
                            </Transition>
                            <Transition fallback=|| ()>
                                {move || areas.get().map(|r| match r {
                                    Err(e) => view! { <p class="text-xs text-red-600">{err_text(&e)}</p> }.into_any(),
                                    Ok(list) if !list.is_empty() => view! {
                                        <div>
                                            <label class=LABEL>{t("Area (optional)", "এলাকা (ঐচ্ছিক)")}</label>
                                            <select class=INPUT on:change=move |ev| {
                                                let id: i64 = event_target_value(&ev).parse().unwrap_or(0);
                                                area.set(id);
                                                area_name.set(list.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default());
                                            }>
                                                <option value="0">{t("Choose area", "এলাকা বেছে নিন")}</option>
                                                {list.clone().into_iter().map(|p| view! {
                                                    <option value=p.id.to_string() selected=move || area.get() == p.id>{p.name.clone()}</option>
                                                }).collect_view()}
                                            </select>
                                        </div>
                                    }.into_any(),
                                    Ok(_) => view! { <span></span> }.into_any(),
                                })}
                            </Transition>
                            <div class="flex items-center gap-3">
                                <button class=BTN_SM disabled=move || save.pending().get() || city.get() <= 0 || zone.get() <= 0
                                    on:click=move |_| { error.set(String::new()); saved.set(false); save.dispatch(()); }>
                                    {t("Save Pathao area", "Pathao এলাকা সেভ করুন")}
                                </button>
                                <Show when=move || saved.get()><span class="text-sm text-green-700">{t("Saved", "সেভ হয়েছে")}</span></Show>
                            </div>
                        </div>
                    }.into_any(),
                })}
            </Transition>
        </div>
    }
}

/// Fraud verdict for an order's phone (or a bare phone on the customer page).
/// Runs once when shown — the server caches per phone per day — and can be re-checked.
#[component]
pub fn FraudPanel(#[prop(into)] order_id: String, #[prop(into)] phone: String) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let result = RwSignal::new(None::<FraudCheck>);
    let error = RwSignal::new(String::new());
    let has_target = !order_id.is_empty() || !phone.trim().is_empty();
    let check = Action::new(move |refresh: &bool| {
        let (oid, ph, refresh) = (order_id.clone(), phone.clone(), *refresh);
        async move {
            if oid.is_empty() {
                fraud_check_phone(ph, refresh).await
            } else {
                fraud_check(oid, refresh).await
            }
        }
    });
    Effect::new(move |_| match check.value().get() {
        Some(Ok(r)) => {
            error.set(String::new());
            result.set(Some(r));
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let started = RwSignal::new(false);
    Effect::new(move |_| {
        if has_target && !started.get_untracked() {
            started.set(true);
            check.dispatch(false);
        }
    });
    view! {
        <div class=format!("{CARD} space-y-3")>
            <div class="flex items-center gap-3">
                <h2 class="font-semibold">{t("Fraud check", "ফ্রড চেক")}</h2>
                <button class=format!("{BTN_GHOST} ml-auto") disabled=move || check.pending().get()
                    on:click=move |_| { error.set(String::new()); check.dispatch(true); }>
                    {move || if check.pending().get() { "…" } else if l.get() { "আবার চেক করুন" } else { "Check again" }}
                </button>
            </div>
            <ErrorLine msg=error/>
            {move || result.get().map(|r| {
                let (cls, en, bn) = match r.verdict.as_str() {
                    "Safe" => ("bg-green-100 text-green-800", "Safe to ship", "পাঠানো নিরাপদ"),
                    "High risk" => ("bg-red-100 text-red-700", "High risk — confirm or take advance", "উচ্চ ঝুঁকি — নিশ্চিত করুন বা অগ্রিম নিন"),
                    _ => ("bg-amber-100 text-amber-800", "Call before shipping", "পাঠানোর আগে কল করুন"),
                };
                view! {
                    <div class="space-y-2">
                        <span class=format!("inline-block px-2 py-1 text-sm font-bold {cls}")>{if l.get() { bn } else { en }}</span>
                        <div class="grid grid-cols-3 gap-2 text-center text-xs">
                            <div class="bg-gray-50 p-2"><p class="text-lg font-bold">{r.own_total}</p>{t("orders here", "এখানে অর্ডার")}</div>
                            <div class="bg-green-50 p-2"><p class="text-lg font-bold text-green-700">{r.own_delivered}</p>{t("delivered", "ডেলিভারড")}</div>
                            <div class="bg-red-50 p-2"><p class="text-lg font-bold text-red-600">{r.own_cancelled}</p>{t("cancelled", "বাতিল")}</div>
                        </div>
                        {(r.success_pct >= 0).then(|| view! {
                            <p class="text-sm">{t("Delivery success here: ", "এখানে ডেলিভারি সফলতা: ")}<b>{r.success_pct}"%"</b></p>
                        })}
                        <ul class="list-disc space-y-1 pl-5 text-sm text-gray-700">
                            {r.reasons.iter().map(|x| view! { <li>{x.clone()}</li> }).collect_view()}
                        </ul>
                        {(!r.courier_detail.is_empty()).then(|| view! {
                            <p class="bg-gray-50 p-2 text-xs text-gray-600">{r.courier_detail.clone()}</p>
                        })}
                        <p class="text-xs text-gray-500">
                            {t("Sources: ", "উৎস: ")}{r.sources.join(", ")}" · "{t("checked ", "চেক করা হয়েছে ")}{date_time(r.checked_at)}
                        </p>
                    </div>
                }
            })}
            <Show when=move || result.read().is_none() && error.read().is_empty()>
                <p class="text-sm text-gray-500">
                    {if has_target { t("Checking this number…", "এই নম্বর চেক করা হচ্ছে…")() } else { t("No phone number to check.", "চেক করার মতো ফোন নম্বর নেই।")() }}
                </p>
            </Show>
        </div>
    }
}
