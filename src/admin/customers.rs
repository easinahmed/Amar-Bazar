use super::*;
use crate::api::customers::*;
use crate::model::tk;
use leptos_router::hooks::use_params_map;

#[component]
pub fn Customers() -> impl IntoView {
    let search = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let list = Resource::new(move || q.get(), admin_customers);
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Customers", "কাস্টমার")}</h1>
            <input class=format!("{INPUT} max-w-sm") placeholder=t("Search name, email, phone — Enter", "নাম, ইমেইল, ফোন — Enter চাপুন") bind:value=search
                on:keydown=move |ev| if ev.key() == "Enter" { q.set(search.get_untracked()) }/>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(rows) => view! {
                        <div class=format!("{CARD} overflow-x-auto p-0")>
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("Customer", "কাস্টমার")}</th>
                                    <th class=TH>{t("Type", "ধরন")}</th>
                                    <th class=TH>{t("Orders", "অর্ডার")}</th>
                                    <th class=TH>{t("Delivered", "ডেলিভারড")}</th>
                                    <th class=TH>{t("Cancelled", "বাতিল")}</th>
                                    <th class=TH>{t("Spent", "খরচ")}</th>
                                    <th class=TH>{t("Last order", "শেষ অর্ডার")}</th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {rows.is_empty().then(|| view! { <tr><td colspan="7" class="py-10 text-center text-gray-500">"—"</td></tr> })}
                                    {rows.into_iter().map(|c| view! {
                                        <tr class="hover:bg-gray-50">
                                            <td class=TD>
                                                <a class="font-medium hover:text-brand" href=format!("/admin/customers/{}", crate::ui::encode(&c.id))>{c.name.clone()}</a>
                                                <span class="block text-xs text-gray-500">{c.phone.clone()}" "{c.email.clone()}</span>
                                            </td>
                                            <td class=TD>
                                                {if c.guest { "Guest".to_string() } else { c.role.clone() }}
                                                {(!c.is_active).then(|| view! { <span class="ml-1 bg-red-100 px-1 text-xs text-red-700">"blocked"</span> })}
                                            </td>
                                            <td class=TD>{c.stats.total_orders}</td>
                                            <td class=format!("{TD} text-green-700")>{c.stats.delivered}</td>
                                            <td class=format!("{TD} text-red-600")>{c.stats.cancelled}</td>
                                            <td class=TD>{tk(c.stats.total_spent)}</td>
                                            <td class=format!("{TD} text-xs text-gray-500")>{date_time(c.stats.last_order_at)}</td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
pub fn CustomerDetailPage() -> impl IntoView {
    let params = use_params_map();
    let id = move || params.read().get("id").unwrap_or_default();
    let detail = Resource::new(id, admin_customer);
    view! {
        <div class="space-y-4">
            <a href="/admin/customers" class="text-sm text-gray-500 hover:text-brand">{t("‹ All customers", "‹ সব কাস্টমার")}</a>
            <Transition fallback=Loading>
                {move || detail.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(d) => view! { <CustomerView d reload=Callback::new(move |_| detail.refetch())/> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn CustomerView(d: CustomerDetail, reload: Callback<()>) -> impl IntoView {
    let c = d.customer.clone();
    let error = RwSignal::new(String::new());
    let name = RwSignal::new(c.name.clone());
    let phone = RwSignal::new(c.phone.clone());
    let address = RwSignal::new(d.address.clone());
    let id = c.id.clone();
    let done = move |r: Option<Result<(), ServerFnError>>| match r {
        Some(Ok(_)) => reload.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    };
    let id1 = id.clone();
    let save = Action::new(move |(n, p, a): &(String, String, String)| update_customer(id1.clone(), n.clone(), p.clone(), a.clone()));
    Effect::new(move |_| done(save.value().get()));
    let id2 = id.clone();
    let block = Action::new(move |on: &bool| set_customer_active(id2.clone(), *on));
    Effect::new(move |_| done(block.value().get()));
    let id3 = id.clone();
    let role = Action::new(move |r: &String| set_customer_role(id3.clone(), r.clone()));
    Effect::new(move |_| done(role.value().get()));
    let active = c.is_active;
    let cur_role = c.role.clone();
    view! {
        <div class="flex flex-wrap items-center gap-3">
            <h1 class="text-2xl font-bold">{c.name.clone()}</h1>
            <span class="text-sm text-gray-500">{if c.guest { "Guest (no account)".to_string() } else { c.role.clone() }}</span>
        </div>
        <ErrorLine msg=error/>
        <div class="grid gap-4 lg:grid-cols-3">
            <div class="space-y-4">
            <div class=format!("{CARD} space-y-3")>
                <div class="grid grid-cols-3 gap-2 text-center text-xs">
                    <div class=" bg-gray-50 p-2"><p class="text-lg font-bold">{c.stats.total_orders}</p>{t("orders", "অর্ডার")}</div>
                    <div class=" bg-green-50 p-2"><p class="text-lg font-bold text-green-700">{c.stats.delivered}</p>{t("delivered", "ডেলিভারড")}</div>
                    <div class=" bg-red-50 p-2"><p class="text-lg font-bold text-red-600">{c.stats.cancelled}</p>{t("cancelled", "বাতিল")}</div>
                </div>
                <p class="text-sm">{t("Spent: ", "মোট খরচ: ")}<b>{tk(c.stats.total_spent)}</b></p>
                <p class="text-sm text-gray-600">{c.email.clone()}</p>
                <p class="text-xs text-gray-500">{t("Since ", "শুরু ")}{date_time(c.joined_at)}</p>
                {(!c.guest).then(|| view! {
                    <div class="space-y-2 border-t border-gray-100 pt-3">
                        <div><label class=LABEL>"Name / নাম"</label><input class=INPUT bind:value=name/></div>
                        <div><label class=LABEL>"Phone / ফোন"</label><input class=INPUT bind:value=phone/></div>
                        <div><label class=LABEL>"Address / ঠিকানা"</label><textarea class=INPUT rows="2" bind:value=address></textarea></div>
                        <button class=BTN_SM on:click=move |_| { error.set(String::new()); save.dispatch((name.get(), phone.get(), address.get())); }>{t("Save", "সেভ")}</button>
                        <div class="flex flex-wrap items-center gap-2 border-t border-gray-100 pt-3">
                            <label class="text-xs font-semibold text-gray-600">{t("Role", "রোল")}</label>
                            <select class=" border border-gray-300 px-2 py-1 text-sm" on:change=move |ev| { error.set(String::new()); role.dispatch(event_target_value(&ev)); }>
                                {ROLES.map(|r| view! { <option value=r selected=cur_role == r>{r}</option> })}
                            </select>
                            <ConfirmButton
                                label=Signal::derive(move || if active { "Block" } else { "Unblock" })
                                on_confirm=Callback::new(move |_| { error.set(String::new()); block.dispatch(!active); })/>
                        </div>
                    </div>
                })}
            </div>
            <FraudPanel order_id=String::new() phone=c.phone.clone()/>
            </div>
            <div class=format!("{CARD} lg:col-span-2")>
                <h2 class="mb-3 font-semibold">{t("Orders", "অর্ডার")}</h2>
                <ul class="divide-y divide-gray-100">
                    {d.orders.iter().map(|o| view! {
                        <li class="flex items-center gap-3 py-2 text-sm">
                            <a href=format!("/admin/orders/{}", o.order_id) class="font-mono text-xs text-brand">{o.order_id.clone()}</a>
                            <span class="flex-1 text-xs text-gray-500">{date_time(o.created_at)}</span>
                            <span>{tk(o.total)}</span>
                            <StatusBadge status=o.status.clone()/>
                        </li>
                    }).collect_view()}
                </ul>
            </div>
        </div>
    }
}
