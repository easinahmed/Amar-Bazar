use super::*;
use crate::api::catalog::admin_products;
use crate::api::combos::*;
use crate::model::{tk, Combo, ComboItem, Product};

#[component]
pub fn ComboDeals() -> impl IntoView {
    let list = Resource::new(|| (), |_| admin_combos());
    let editing = RwSignal::new(None::<Combo>);
    let error = RwSignal::new(String::new());
    let save = Action::new(|c: &Combo| save_combo(c.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            editing.set(None);
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| delete_combo(id.clone()));
    let toggle = Action::new(|(id, on): &(String, bool)| set_combo_active(id.clone(), *on));
    Effect::new(move |_| match del.value().get().or_else(|| toggle.value().get()) {
        Some(Ok(_)) => list.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Combo Deals", "কম্বো ডিল")}</h1>
                <button class=format!("{BTN_SM} ml-auto") on:click=move |_| { error.set(String::new()); editing.set(Some(Combo::default())) }>
                    {t("+ Add combo", "+ নতুন কম্বো")}
                </button>
            </div>
            <ErrorLine msg=error/>
            <For each={move || editing.get().into_iter().collect::<Vec<_>>()} key={|c| if c.id.is_empty() { "new".to_string() } else { c.id.clone() }} let:c>
                <ComboForm c
                    save=Callback::new(move |c| { error.set(String::new()); save.dispatch(c); })
                    cancel=Callback::new(move |_| editing.set(None))/>
            </For>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) => {
                        let total = items.len();
                        let active = items.iter().filter(|c| c.is_active).count();
                        let units: i64 = items.iter().map(|c| c.stock.max(0)).sum();
                        let avg_save = if items.is_empty() { 0 } else { items.iter().map(|c| c.save_pct()).sum::<i64>() / items.len() as i64 };
                        view! {
                            <div class="space-y-4">
                                <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                    <Tile label=Signal::derive(t("Combos", "কম্বো")) value=Signal::derive(move || total.to_string())/>
                                    <Tile label=Signal::derive(t("Active", "চালু")) value=Signal::derive(move || active.to_string())/>
                                    <Tile label=Signal::derive(t("Units in stock", "মোট ইউনিট")) value=Signal::derive(move || units.to_string())/>
                                    <Tile label=Signal::derive(t("Average saving", "গড় সাশ্রয়")) value=Signal::derive(move || format!("{avg_save}%"))/>
                                </div>
                                <div class=format!("{CARD} overflow-x-auto p-0")>
                                    <table class="min-w-full text-sm">
                                        <thead class="bg-gray-50"><tr>
                                            <th class=TH>{t("Combo", "কম্বো")}</th>
                                            <th class=TH>{t("Items", "আইটেম")}</th>
                                            <th class=TH>{t("Price", "দাম")}</th>
                                            <th class=TH>{t("Separately", "আলাদা কিনলে")}</th>
                                            <th class=TH>{t("Saving", "সাশ্রয়")}</th>
                                            <th class=TH>{t("Stock", "স্টক")}</th>
                                            <th class=TH>{t("Active", "চালু")}</th>
                                            <th class=TH></th>
                                        </tr></thead>
                                        <tbody class="divide-y divide-gray-100">
                                            {items.is_empty().then(|| view! { <tr><td colspan="8" class="py-10 text-center text-gray-500">{t("No combos yet", "এখনো কোনো কম্বো নেই")}</td></tr> })}
                                            {items.into_iter().map(|c| {
                                                let edit = c.clone();
                                                let (id, id2) = (c.id.clone(), c.id.clone());
                                                view! {
                                                    <tr class="hover:bg-gray-50">
                                                        <td class=TD>
                                                            <span class="flex items-center gap-3">
                                                                <span class="grid h-10 w-10 shrink-0 place-items-center overflow-hidden bg-cream">
                                                                    {match c.image() { Some(u) => view! { <img src=u.to_string() class="h-full w-full object-cover" alt=""/> }.into_any(), None => view! { <span class="font-bold text-brand/60">"C"</span> }.into_any() }}
                                                                </span>
                                                                <span>
                                                                    <span class="block font-medium">{c.name.clone()}</span>
                                                                    <span class="block text-xs text-gray-500">"/combo/"{c.slug.clone()}</span>
                                                                </span>
                                                            </span>
                                                        </td>
                                                        <td class=TD>{c.items.len()}</td>
                                                        <td class=format!("{TD} font-semibold")>{tk(c.price)}</td>
                                                        <td class=TD>{tk(c.separately_price)}</td>
                                                        <td class=TD>
                                                            {(c.save() > 0).then(|| view! { <span class="bg-green-100 px-1.5 py-0.5 text-xs font-semibold text-green-800">{tk(c.save())}" ("{c.save_pct()}"%)"</span> })}
                                                        </td>
                                                        <td class=TD><span class=if c.stock <= 0 { "font-semibold text-red-600" } else { "font-semibold" }>{c.stock}</span></td>
                                                        <td class=TD>
                                                            <input type="checkbox" aria-label="Active" prop:checked=c.is_active
                                                                on:change=move |ev| { toggle.dispatch((id.clone(), event_target_checked(&ev))); }/>
                                                        </td>
                                                        <td class=format!("{TD} whitespace-nowrap")>
                                                            <a class="mr-2 text-xs font-semibold text-gray-600 hover:text-brand" target="_blank" href=format!("/combo/{}", c.slug)>{t("View ↗", "দেখুন ↗")}</a>
                                                            <button class="mr-2 text-xs font-semibold text-brand" on:click=move |_| { error.set(String::new()); editing.set(Some(edit.clone())) }>{t("Edit", "এডিট")}</button>
                                                            <ConfirmButton label=Signal::derive(t("Delete", "মুছুন")) on_confirm=Callback::new(move |_| { del.dispatch(id2.clone()); })/>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

fn num(s: &str) -> i64 {
    s.trim().parse().unwrap_or(0)
}

/// Unit price of a picker choice, for the live price summary.
fn unit_price(products: &[Product], item: &ComboItem) -> i64 {
    let Some(p) = products.iter().find(|p| p.id == item.product_id) else { return item.price };
    if item.variant_id.is_empty() {
        p.price
    } else {
        p.variants.iter().find(|v| v.id == item.variant_id).map(|v| v.price).unwrap_or(item.price)
    }
}

#[component]
fn ComboForm(c: Combo, save: Callback<Combo>, cancel: Callback<()>) -> impl IntoView {
    let combo = RwSignal::new(c);
    let products = Resource::new(|| (), |_| admin_products(false));
    let pick_product = RwSignal::new(String::new());
    let pick_variant = RwSignal::new(String::new());
    let pick_qty = RwSignal::new("1".to_string());
    let form_error = RwSignal::new(String::new());
    let catalog = move || products.get().and_then(Result::ok).unwrap_or_default();
    let separately = move || {
        let all = catalog();
        combo.read().items.iter().map(|i| unit_price(&all, i) * i.qty).sum::<i64>()
    };
    let add_item = move |_| {
        let pid = pick_product.get_untracked();
        if pid.is_empty() {
            form_error.set(if is_bn() { "প্রথমে পণ্য বাছুন".into() } else { "Pick a product first".into() });
            return;
        }
        let all = catalog();
        let Some(p) = all.iter().find(|p| p.id == pid) else { return };
        let vid = pick_variant.get_untracked();
        if !p.variants.is_empty() && vid.is_empty() {
            form_error.set(if is_bn() { format!("{}-এর অপশন বাছুন", p.name) } else { format!("Choose the options for {}", p.name) });
            return;
        }
        form_error.set(String::new());
        let qty = num(&pick_qty.get_untracked()).max(1);
        let item = ComboItem {
            product_id: pid,
            variant_id: vid,
            qty,
            name: p.name.clone(),
            variant_label: p.variants.iter().find(|v| v.id == pick_variant.get_untracked()).map(|v| v.label.clone()).unwrap_or_default(),
            price: 0,
        };
        combo.update(|c| match c.items.iter_mut().find(|i| i.product_id == item.product_id && i.variant_id == item.variant_id) {
            Some(existing) => existing.qty += qty,
            None => c.items.push(item),
        });
    };
    let text = move |label: &'static str, get: fn(&Combo) -> String, set: fn(&mut Combo, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <input class=INPUT prop:value=move || get(&combo.read()) on:input=move |ev| combo.update(|c| set(c, event_target_value(&ev)))/>
        </div>
    };
    let area = move |label: &'static str, get: fn(&Combo) -> String, set: fn(&mut Combo, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <textarea class=INPUT rows="3" prop:value=move || get(&combo.read()) on:input=move |ev| combo.update(|c| set(c, event_target_value(&ev)))></textarea>
        </div>
    };
    view! {
        <form class=format!("{CARD} space-y-4 border-2 border-brand") on:submit=move |ev| { ev.prevent_default(); save.run(combo.get()); }>
            <div class="grid gap-3 sm:grid-cols-2">
                {text("Name / নাম", |c| c.name.clone(), |c, v| c.name = v)}
                <div>
                    {text("Slug (auto if empty)", |c| c.slug.clone(), |c, v| c.slug = v)}
                    <p class="mt-1 text-xs text-gray-500">{t("Renaming keeps the slug unless you edit it.", "নাম বদলালে স্লাগ একই থাকবে, নিজে না বদলালে।")}</p>
                </div>
                <div>
                    <label class=LABEL>{t("Combo price (৳)", "কম্বোর দাম (৳)")}</label>
                    <input class=INPUT inputmode="numeric" prop:value=move || combo.read().price.to_string()
                        on:input=move |ev| combo.update(|c| c.price = num(&event_target_value(&ev)))/>
                </div>
                <div>
                    <label class=LABEL>{t("Stock", "স্টক")}</label>
                    <input class=INPUT inputmode="numeric" prop:value=move || combo.read().stock.to_string()
                        on:input=move |ev| combo.update(|c| c.stock = num(&event_target_value(&ev)))/>
                </div>
            </div>

            <div class="space-y-2">
                <h3 class="font-semibold">{t("Products in this combo", "এই কম্বোতে যা আছে")}</h3>
                <ErrorLine msg=form_error/>
                <div class="grid gap-2 sm:grid-cols-[2fr_1fr_auto_auto]">
                    <select class=INPUT aria-label="Product" on:change=move |ev| { pick_product.set(event_target_value(&ev)); pick_variant.set(String::new()); }>
                        <option value="">{t("Pick a product", "পণ্য বাছুন")}</option>
                        {move || catalog().into_iter().map(|p| view! {
                            <option value=p.id.clone() selected=move || pick_product.get() == p.id>{p.name.clone()}" — "{tk(p.price)}</option>
                        }).collect_view()}
                    </select>
                    <select class=INPUT aria-label="Combination" on:change=move |ev| pick_variant.set(event_target_value(&ev))>
                        <option value="">{t("Combination", "কম্বিনেশন")}</option>
                        {move || {
                            let pid = pick_product.get();
                            catalog().into_iter().find(|p| p.id == pid).map(|p| p.variants).unwrap_or_default().into_iter()
                                .filter(|v| v.is_active)
                                .map(|v| view! { <option value=v.id.clone() selected=move || pick_variant.get() == v.id>{v.label.clone()}" — "{tk(v.price)}</option> })
                                .collect_view()
                        }}
                    </select>
                    <input class=format!("{INPUT} w-20") inputmode="numeric" aria-label="Quantity" bind:value=pick_qty/>
                    <button type="button" class=BTN_GHOST on:click=add_item>{t("+ Add", "+ যোগ করুন")}</button>
                </div>
                <ul class="divide-y divide-gray-100">
                    {move || combo.get().items.into_iter().enumerate().map(|(i, item)| {
                        let all = catalog();
                        let unit = unit_price(&all, &item);
                        view! {
                            <li class="flex flex-wrap items-center gap-3 py-2 text-sm">
                                <span class="min-w-40 flex-1 font-medium">
                                    {item.name.clone()}
                                    {(!item.variant_label.is_empty()).then(|| format!(" — {}", item.variant_label))}
                                </span>
                                <span class="text-gray-500">{tk(unit)}</span>
                                <span class="flex items-center gap-1">
                                    <button type="button" class="h-6 w-6 border border-gray-300 hover:border-brand" aria-label="-1"
                                        on:click=move |_| combo.update(|c| if let Some(it) = c.items.get_mut(i) { it.qty = (it.qty - 1).max(1) })>"−"</button>
                                    <input class="w-14 border border-gray-300 px-1 py-0.5 text-center text-sm" inputmode="numeric" aria-label="Quantity"
                                        prop:value=move || combo.read().items.get(i).map(|it| it.qty.to_string()).unwrap_or_default()
                                        on:input=move |ev| {
                                            let v = num(&event_target_value(&ev));
                                            combo.update(|c| if let Some(it) = c.items.get_mut(i) { it.qty = v.max(1) });
                                        }/>
                                    <button type="button" class="h-6 w-6 border border-gray-300 hover:border-brand" aria-label="+1"
                                        on:click=move |_| combo.update(|c| if let Some(it) = c.items.get_mut(i) { it.qty += 1 })>"+"</button>
                                </span>
                                <span class="w-24 text-right font-semibold">{move || tk(unit * combo.read().items.get(i).map(|it| it.qty).unwrap_or(0))}</span>
                                <button type="button" class="text-red-600" aria-label="Remove"
                                    on:click=move |_| combo.update(|c| { if i < c.items.len() { c.items.remove(i); } })>
                                    <Icon d=ic::X cls="w-4 h-4"/>
                                </button>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <div class="space-y-1 bg-gray-50 p-3 text-sm">
                    <p class="flex justify-between"><span>{t("Bought separately", "আলাদা কিনলে")}</span><b>{move || tk(separately())}</b></p>
                    <p class="flex justify-between"><span>{t("Combo price", "কম্বোর দাম")}</span><b>{move || tk(combo.read().price)}</b></p>
                    <p class="flex justify-between text-green-700">
                        <span>{t("Customer saves", "কাস্টমারের সাশ্রয়")}</span>
                        <b>{move || {
                            let sep = separately();
                            let save = (sep - combo.read().price).max(0);
                            let pct = if sep > 0 { save * 100 / sep } else { 0 };
                            format!("{} ({}%)", tk(save), pct)
                        }}</b>
                    </p>
                </div>
            </div>

            <div>
                <label class=LABEL>{t("Photos", "ছবি")}</label>
                <ImagesField folder="combos"
                    images=Signal::derive(move || combo.read().images.clone())
                    set=Callback::new(move |v| combo.update(|c| c.images = v))/>
            </div>
            <div class="grid gap-3 sm:grid-cols-2">
                {area("Short description (English)", |c| c.description_en.clone(), |c, v| c.description_en = v)}
                {area("সংক্ষিপ্ত বিবরণ (বাংলা)", |c| c.description_bn.clone(), |c, v| c.description_bn = v)}
                {area("Full description (English)", |c| c.full_description_en.clone(), |c, v| c.full_description_en = v)}
                {area("বিস্তারিত বিবরণ (বাংলা)", |c| c.full_description_bn.clone(), |c, v| c.full_description_bn = v)}
            </div>
            <label class="flex items-center gap-2 text-sm">
                <input type="checkbox" prop:checked=move || combo.read().is_active
                    on:change=move |ev| combo.update(|c| c.is_active = event_target_checked(&ev))/>
                {t("Active (visible in store)", "চালু (স্টোরে দেখা যাবে)")}
            </label>
            <div class="flex gap-2">
                <button type="submit" class=BTN_SM>{t("Save combo", "কম্বো সেভ")}</button>
                <button type="button" class=BTN_GHOST on:click=move |_| cancel.run(())>{t("Cancel", "বাতিল")}</button>
            </div>
        </form>
    }
}
