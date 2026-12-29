use super::*;
use crate::api::catalog::*;
use crate::model::{tk, OptionValue, Product, ProductOption, Variant};
use leptos_router::hooks::{use_navigate, use_params_map};
use std::collections::BTreeMap;

const FLAGS: [(&str, &str, &str); 5] = [
    ("is_active", "Visible", "দৃশ্যমান"),
    ("featured", "Featured", "ফিচার্ড"),
    ("best_seller", "Best seller", "বেস্ট সেলার"),
    ("just_landed", "New arrival", "নতুন"),
    ("combo_deal", "Combo deal", "কম্বো"),
];

fn flag(p: &Product, k: &str) -> bool {
    match k {
        "is_active" => p.is_active,
        "featured" => p.featured,
        "best_seller" => p.best_seller,
        "just_landed" => p.just_landed,
        "combo_deal" => p.combo_deal,
        "pre_order" => p.pre_order,
        _ => false,
    }
}

fn set_flag(p: &mut Product, k: &str, v: bool) {
    match k {
        "is_active" => p.is_active = v,
        "featured" => p.featured = v,
        "best_seller" => p.best_seller = v,
        "just_landed" => p.just_landed = v,
        "combo_deal" => p.combo_deal = v,
        "pre_order" => p.pre_order = v,
        _ => {}
    }
}

const TILES: [(&str, &str, &str); 9] = [
    ("all", "All", "সব"),
    ("low", "Low stock", "কম স্টক"),
    ("out", "Out of stock", "স্টক শেষ"),
    ("no_cost", "No cost", "ক্রয়মূল্য নেই"),
    ("featured", "Featured", "ফিচার্ড"),
    ("best_seller", "Best seller", "বেস্ট সেলার"),
    ("just_landed", "New arrival", "নতুন"),
    ("combo_deal", "Combo deal", "কম্বো"),
    ("hidden", "Hidden", "লুকানো"),
];

fn tile_match(p: &Product, tile: &str) -> bool {
    match tile {
        "low" => crate::rules::stock_status(p.stock, crate::api::dashboard::LOW_STOCK_AT) == "low",
        "out" => p.stock <= 0,
        "no_cost" => crate::rules::product_missing_cost(p),
        "featured" => p.featured,
        "best_seller" => p.best_seller,
        "just_landed" => p.just_landed,
        "combo_deal" => p.combo_deal,
        "hidden" => !p.is_active,
        _ => true,
    }
}

#[component]
pub fn Products() -> impl IntoView {
    let hidden = RwSignal::new(true);
    let list = Resource::new(move || hidden.get(), admin_products);
    let search = RwSignal::new(String::new());
    let tile = RwSignal::new("all".to_string());
    let error = RwSignal::new(String::new());
    let l = expect_context::<Lang>().0;
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Products", "পণ্য")}</h1>
                <a href="/admin/products/new" class=format!("{BTN_SM} ml-auto")>{t("+ Add product", "+ নতুন পণ্য")}</a>
            </div>
            <Transition fallback=|| ()>
                <div class="grid grid-cols-3 gap-3 sm:grid-cols-5 lg:grid-cols-9">
                    {TILES.iter().map(|(k, en, bn)| {
                        let (k, en, bn) = (*k, *en, *bn);
                        view! {
                            <Tile label=Signal::derive(move || if l.get() { bn } else { en })
                                value=Signal::derive(move || list.get().and_then(Result::ok)
                                    .map(|items| items.iter().filter(|p| tile_match(p, k)).count().to_string())
                                    .unwrap_or_else(|| "—".into()))
                                active=Signal::derive(move || tile.get() == k)
                                on_click=Callback::new(move |_| tile.set(k.to_string()))/>
                        }
                    }).collect_view()}
                </div>
            </Transition>
            <div class="flex flex-wrap items-center gap-3">
                <input class=format!("{INPUT} max-w-sm") placeholder=t("Search name, brand, category", "নাম, ব্র্যান্ড, ক্যাটাগরি খুঁজুন") bind:value=search/>
                <label class="flex items-center gap-2 text-sm"><input type="checkbox" bind:checked=hidden/>{t("Show hidden", "লুকানোগুলোও দেখান")}</label>
            </div>
            <ErrorLine msg=error/>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) => {
                        let q = search.get().to_lowercase();
                        let rows: Vec<Product> = items.into_iter()
                            .filter(|p| tile_match(p, &tile.get()))
                            .filter(|p| q.is_empty() || format!("{} {} {}", p.name, p.brand, p.category).to_lowercase().contains(&q))
                            .collect();
                        view! {
                            <div class=format!("{CARD} overflow-x-auto p-0")>
                                <table class="min-w-full text-sm">
                                    <thead class="bg-gray-50">
                                        <tr>
                                            <th class=TH>{t("Product", "পণ্য")}</th>
                                            <th class=TH>{t("Price", "দাম")}</th>
                                            <th class=TH>{t("Stock", "স্টক")}</th>
                                            {FLAGS.iter().map(|(_, en, bn)| { let (en, bn) = (*en, *bn); view! { <th class=TH>{move || if l.get() { bn } else { en }}</th> } }).collect_view()}
                                            <th class=TH></th>
                                        </tr>
                                    </thead>
                                    <tbody class="divide-y divide-gray-100">
                                        {rows.into_iter().map(|p| view! { <ProductRow p error reload=Callback::new(move |_| list.refetch())/> }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

#[component]
fn ProductRow(p: Product, error: RwSignal<String>, reload: Callback<()>) -> impl IntoView {
    let row = RwSignal::new(p);
    let id = row.get_untracked().id.clone();
    let has_variants = !row.get_untracked().variants.is_empty();
    let stock = Action::new(move |(id, d): &(String, i64)| adjust_stock(id.clone(), String::new(), *d));
    Effect::new(move |_| match stock.value().get() {
        Some(Ok(p)) => row.update(|r| r.stock = p.stock),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let flag_act = Action::new(|(id, k, v): &(String, String, bool)| set_product_flag(id.clone(), k.clone(), *v));
    Effect::new(move |_| {
        if let Some(Err(e)) = flag_act.value().get() {
            error.set(err_text(&e));
            reload.run(());
        }
    });
    let navigate = use_navigate();
    let dup = Action::new(|id: &String| duplicate_product(id.clone()));
    Effect::new(move |_| match dup.value().get() {
        Some(Ok(p)) => navigate(&format!("/admin/products/{}", p.id), Default::default()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| delete_product(id.clone()));
    Effect::new(move |_| match del.value().get() {
        Some(Ok(_)) => reload.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let (id1, id2, id3, id4, id5) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
    let p = row.get_untracked();
    view! {
        <tr class="hover:bg-gray-50">
            <td class=TD>
                <a href=format!("/admin/products/{id}") class="flex items-center gap-3 hover:text-brand">
                    <span class="grid h-10 w-10 shrink-0 place-items-center overflow-hidden bg-cream text-lg">
                        {match p.image() { Some(u) => view! { <img src=u.to_string() class="h-full w-full object-cover" alt=""/> }.into_any(), None => view! { <span class="font-bold text-brand/60">"P"</span> }.into_any() }}
                    </span>
                    <span>
                        <span class="block font-medium">{p.name.clone()}</span>
                        <span class="block text-xs text-gray-500">{p.category.clone()}" · "{p.brand.clone()}</span>
                    </span>
                </a>
            </td>
            <td class=format!("{TD} whitespace-nowrap")>
                {tk(p.price)}
                {(p.original_price > p.price).then(|| view! { <del class="ml-1 text-xs text-gray-400">{tk(p.original_price)}</del> })}
                {(p.cost_price > 0).then(|| view! { <span class="block text-xs text-gray-500">"cost "{tk(p.cost_price)}</span> })}
            </td>
            <td class=TD>
                <div class="flex items-center gap-1">
                    {(!has_variants).then(|| view! { <button class="h-6 w-6 border border-gray-300 hover:border-brand" aria-label="-1" on:click=move |_| { stock.dispatch((id1.clone(), -1)); }>"−"</button> })}
                    <span class=move || if row.read().stock <= crate::api::dashboard::LOW_STOCK_AT { "w-10 text-center font-semibold text-red-600" } else { "w-10 text-center font-semibold" }>{move || row.read().stock}</span>
                    {(!has_variants).then(|| view! { <button class="h-6 w-6 border border-gray-300 hover:border-brand" aria-label="+1" on:click=move |_| { stock.dispatch((id2.clone(), 1)); }>"+"</button> })}
                </div>
            </td>
            {FLAGS.iter().map(|(k, _, _)| {
                let k = *k;
                let id = id3.clone();
                view! {
                    <td class=TD>
                        <input type="checkbox" aria-label=k prop:checked=move || flag(&row.read(), k)
                            on:change=move |ev| {
                                let v = event_target_checked(&ev);
                                row.update(|r| set_flag(r, k, v));
                                flag_act.dispatch((id.clone(), k.to_string(), v));
                            }/>
                    </td>
                }
            }).collect_view()}
            <td class=format!("{TD} whitespace-nowrap")>
                <button class="mr-2 text-xs font-semibold text-brand disabled:opacity-50" disabled=move || dup.pending().get()
                    on:click=move |_| { dup.dispatch(id5.clone()); }>{t("Duplicate", "কপি করুন")}</button>
                <ConfirmButton label=Signal::derive(t("Delete", "মুছুন")) on_confirm=Callback::new(move |_| { del.dispatch(id4.clone()); })/>
            </td>
        </tr>
    }
}

/// Every combination of the options' values, keeping rows that already exist.
fn combinations(options: &[ProductOption], old: &[Variant], base: &Product) -> Vec<Variant> {
    let mut combos: Vec<BTreeMap<String, String>> = vec![BTreeMap::new()];
    for o in options.iter().filter(|o| !o.name.trim().is_empty() && !o.values.is_empty()) {
        combos = combos
            .into_iter()
            .flat_map(|c| o.values.iter().map(move |v| {
                let mut c = c.clone();
                c.insert(o.name.trim().to_string(), v.label.trim().to_string());
                c
            }))
            .collect();
    }
    if combos.len() == 1 && combos[0].is_empty() {
        return vec![];
    }
    combos
        .into_iter()
        .take(crate::rules::MAX_VARIANTS)
        .map(|attrs| {
            old.iter().find(|v| v.attrs == attrs).cloned().unwrap_or_else(|| Variant {
                label: crate::rules::variant_label(options, &attrs),
                attrs,
                price: base.price,
                original_price: base.original_price,
                cost_price: base.cost_price,
                ..Default::default()
            })
        })
        .collect()
}

#[component]
pub fn ProductEdit() -> impl IntoView {
    let params = use_params_map();
    let id = move || params.read().get("id").unwrap_or_default();
    let loaded = Resource::new(id, |id| async move { if id == "new" { Ok(Product::default()) } else { admin_product(id).await } });
    let cats = Resource::new(|| (), |_| admin_categories());
    let brands = Resource::new(|| (), |_| admin_brands());
    view! {
        <div class="space-y-4">
            <a href="/admin/products" class="text-sm text-gray-500 hover:text-brand">{t("‹ All products", "‹ সব পণ্য")}</a>
            <Transition fallback=Loading>
                {move || match (loaded.get(), cats.get(), brands.get()) {
                    (Some(Ok(p)), Some(Ok(c)), Some(Ok(b))) => view! { <ProductForm p cats=c brands=b/> }.into_any(),
                    (Some(Err(e)), _, _) | (_, Some(Err(e)), _) | (_, _, Some(Err(e))) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    _ => view! { <Loading/> }.into_any(),
                }}
            </Transition>
        </div>
    }
}

fn num(s: &str) -> i64 {
    s.trim().parse().unwrap_or(0)
}

#[component]
fn ProductForm(p: Product, cats: Vec<crate::model::Category>, brands: Vec<crate::model::Brand>) -> impl IntoView {
    let is_new = p.id.is_empty();
    let stock_base = RwSignal::new(p.stock);
    let variant_base = RwSignal::new(p.variants.iter().map(|v| (v.id.clone(), v.stock)).collect::<BTreeMap<_, _>>());
    let prod = RwSignal::new(p);
    let error = RwSignal::new(String::new());
    let saved = RwSignal::new(false);
    let navigate = use_navigate();
    let save = Action::new(|i: &ProductInput| save_product(i.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(p)) => {
            if is_new {
                navigate(&format!("/admin/products/{}", p.id), Default::default());
            }
            stock_base.set(p.stock);
            variant_base.set(p.variants.iter().map(|v| (v.id.clone(), v.stock)).collect());
            prod.set(p);
            saved.set(true);
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(String::new());
        saved.set(false);
        save.dispatch(ProductInput { product: prod.get(), stock_base: stock_base.get(), variant_stock_base: variant_base.get() });
    };

    let text = move |label: fn() -> &'static str, get: fn(&Product) -> String, set: fn(&mut Product, String)| {
        view! {
            <div>
                <label class=LABEL>{label}</label>
                <input class=INPUT prop:value=move || get(&prod.read()) on:input=move |ev| prod.update(|p| set(p, event_target_value(&ev)))/>
            </div>
        }
    };
    let area = move |label: fn() -> &'static str, get: fn(&Product) -> String, set: fn(&mut Product, String)| {
        view! {
            <div>
                <label class=LABEL>{label}</label>
                <textarea class=INPUT rows="3" prop:value=move || get(&prod.read()) on:input=move |ev| prod.update(|p| set(p, event_target_value(&ev)))></textarea>
            </div>
        }
    };
    let money = move |label: fn() -> &'static str, get: fn(&Product) -> i64, set: fn(&mut Product, i64), off: bool| {
        view! {
            <div>
                <label class=LABEL>{label}</label>
                <input class=INPUT inputmode="numeric" disabled=move || off && !prod.read().variants.is_empty()
                    prop:value=move || get(&prod.read()).to_string() on:input=move |ev| prod.update(|p| set(p, num(&event_target_value(&ev))))/>
            </div>
        }
    };

    let cat_list = cats.clone();
    let subs = move || cat_list.iter().find(|c| c.slug == prod.read().category).map(|c| c.subcategories.clone()).unwrap_or_default();
    let l = expect_context::<Lang>().0;

    view! {
        <form on:submit=submit class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{move || if is_new { "New product / নতুন পণ্য".to_string() } else { prod.read().name.clone() }}</h1>
                <div class="ml-auto flex items-center gap-3">
                    <Show when=move || saved.get()><span class="text-sm text-green-700">{t("Saved", "সেভ হয়েছে")}</span></Show>
                    {(!is_new).then(|| view! { <a class=BTN_GHOST target="_blank" href=move || format!("/products/{}", prod.read().slug)>{t("View ↗", "দেখুন ↗")}</a> })}
                    <button type="submit" class=BTN_SM disabled=move || save.pending().get()>{t("Save product", "পণ্য সেভ")}</button>
                </div>
            </div>
            <ErrorLine msg=error/>

            <div class="grid gap-4 lg:grid-cols-3">
                <div class="space-y-4 lg:col-span-2">
                    <div class=format!("{CARD} grid gap-3 sm:grid-cols-2")>
                        <div class="sm:col-span-2">{text(|| "Name / নাম", |p| p.name.clone(), |p, v| p.name = v)}</div>
                        {text(|| "URL slug (auto if empty)", |p| p.slug.clone(), |p, v| p.slug = v)}
                        <div>
                            <label class=LABEL>{t("Brand", "ব্র্যান্ড")}</label>
                            <select class=INPUT on:change=move |ev| prod.update(|p| p.brand = event_target_value(&ev))>
                                <option value="">"—"</option>
                                {brands.iter().map(|b| { let n = b.name.clone(); let n2 = n.clone(); let n3 = n.clone(); view! { <option value=n3 selected=move || prod.read().brand == n2>{n}</option> } }).collect_view()}
                            </select>
                        </div>
                        <div>
                            <label class=LABEL>{t("Category", "ক্যাটাগরি")}</label>
                            <select class=INPUT required on:change=move |ev| prod.update(|p| { p.category = event_target_value(&ev); p.subcategory.clear(); })>
                                <option value="">"—"</option>
                                {cats.iter().map(|c| { let s = c.slug.clone(); let s2 = s.clone(); view! { <option value=s selected=move || prod.read().category == s2>{c.name.clone()}</option> } }).collect_view()}
                            </select>
                        </div>
                        <div>
                            <label class=LABEL>{t("Subcategory", "সাব-ক্যাটাগরি")}</label>
                            <select class=INPUT on:change=move |ev| prod.update(|p| p.subcategory = event_target_value(&ev))>
                                <option value="">"—"</option>
                                {move || subs().into_iter().map(|s| { let s2 = s.clone(); let s3 = s.clone(); view! { <option value=s3 selected=move || prod.read().subcategory == s2>{s}</option> } }).collect_view()}
                            </select>
                        </div>
                    </div>

                    <div class=format!("{CARD} space-y-3")>
                        {area(|| "Short description (English)", |p| p.description_en.clone(), |p, v| p.description_en = v)}
                        {area(|| "সংক্ষিপ্ত বিবরণ (বাংলা)", |p| p.description_bn.clone(), |p, v| p.description_bn = v)}
                        {area(|| "Full description (English)", |p| p.full_description_en.clone(), |p, v| p.full_description_en = v)}
                        {area(|| "বিস্তারিত বিবরণ (বাংলা)", |p| p.full_description_bn.clone(), |p, v| p.full_description_bn = v)}
                    </div>

                    <div class=CARD>
                        <h2 class="mb-2 font-semibold">{t("Photos", "ছবি")}</h2>
                        <ImagesField images=Signal::derive(move || prod.read().images.clone()) set=Callback::new(move |v| prod.update(|p| p.images = v)) folder="products"/>
                    </div>

                    <Variants prod/>
                </div>

                <div class="space-y-4">
                    <div class=format!("{CARD} space-y-3")>
                        {money(|| "Price / দাম (৳)", |p| p.price, |p, v| p.price = v, true)}
                        {money(|| "Old price / আগের দাম (৳)", |p| p.original_price, |p, v| p.original_price = v, true)}
                        {money(|| "Cost / ক্রয়মূল্য (৳, hidden)", |p| p.cost_price, |p, v| p.cost_price = v, false)}
                        {money(|| "Stock / স্টক", |p| p.stock, |p, v| p.stock = v, true)}
                        <Show when=move || !prod.read().variants.is_empty()>
                            <p class="text-xs text-gray-500">{t("Price and stock come from the combinations.", "দাম ও স্টক কম্বিনেশন থেকে আসে।")}</p>
                        </Show>
                    </div>
                    <div class=format!("{CARD} space-y-2")>
                        {FLAGS.iter().chain([("pre_order", "Pre-order", "প্রি-অর্ডার")].iter()).map(|(k, en, bn)| {
                            let (k, en, bn) = (*k, *en, *bn);
                            view! {
                                <label class="flex items-center gap-2 text-sm">
                                    <input type="checkbox" prop:checked=move || flag(&prod.read(), k) on:change=move |ev| prod.update(|p| set_flag(p, k, event_target_checked(&ev)))/>
                                    {move || if l.get() { bn } else { en }}
                                </label>
                            }
                        }).collect_view()}
                    </div>
                    {(!is_new).then(|| view! {
                        <p class="text-xs text-gray-500">"★ "{move || format!("{:.1}", prod.read().rating)}" · "{move || prod.read().reviews}" reviews"</p>
                    })}
                </div>
            </div>
        </form>
    }
}

#[component]
fn Variants(prod: RwSignal<Product>) -> impl IntoView {
    let add_option = move |_| prod.update(|p| {
        if p.options.len() < crate::rules::MAX_OPTIONS {
            p.options.push(ProductOption { kind: "text".into(), ..Default::default() })
        }
    });
    let generate = move |_| prod.update(|p| {
        let v = combinations(&p.options, &p.variants, p);
        p.variants = v;
    });
    let vnum = move |i: usize, get: fn(&Variant) -> i64, set: fn(&mut Variant, i64)| {
        view! {
            <input class="w-20 border border-gray-300 px-2 py-1 text-sm" inputmode="numeric"
                prop:value=move || prod.read().variants.get(i).map(get).unwrap_or(0).to_string()
                on:input=move |ev| prod.update(|p| if let Some(v) = p.variants.get_mut(i) { set(v, num(&event_target_value(&ev))) })/>
        }
    };
    view! {
        <div class=format!("{CARD} space-y-3")>
            <div class="flex items-center gap-2">
                <h2 class="font-semibold">{t("Options & combinations", "অপশন ও কম্বিনেশন")}</h2>
                <button type="button" class=format!("{BTN_GHOST} ml-auto") on:click=add_option>{t("+ Option", "+ অপশন")}</button>
            </div>
            <p class="text-xs text-gray-500">{t("E.g. Size: 500g, 1kg. Values separated by commas.", "যেমন সাইজ: 500g, 1kg। মানগুলো কমা দিয়ে আলাদা করুন।")}</p>
            {move || (0..prod.read().options.len()).map(|i| view! {
                <div class="grid gap-2 sm:grid-cols-[1fr_auto_2fr_auto]">
                    <input class=INPUT placeholder="Size" prop:value=move || prod.read().options.get(i).map(|o| o.name.clone()).unwrap_or_default()
                        on:change=move |ev| prod.update(|p| if let Some(o) = p.options.get_mut(i) { o.name = event_target_value(&ev) })/>
                    <select class=INPUT on:change=move |ev| prod.update(|p| if let Some(o) = p.options.get_mut(i) { o.kind = event_target_value(&ev) })>
                        {["text", "size", "color"].map(|k| view! { <option value=k selected=move || prod.read().options.get(i).map(|o| o.kind == k).unwrap_or(false)>{k}</option> })}
                    </select>
                    <input class=INPUT placeholder="500g, 1kg"
                        prop:value=move || prod.read().options.get(i).map(|o| o.values.iter().map(|v| v.label.clone()).collect::<Vec<_>>().join(", ")).unwrap_or_default()
                        on:change=move |ev| prod.update(|p| if let Some(o) = p.options.get_mut(i) {
                            o.values = event_target_value(&ev).split(',').map(str::trim).filter(|s| !s.is_empty())
                                .map(|s| o.values.iter().find(|v| v.label == s).cloned().unwrap_or(OptionValue { label: s.into(), ..Default::default() }))
                                .collect();
                        })/>
                    <button type="button" class="px-2 text-red-600" aria-label="Remove option" on:click=move |_| prod.update(|p| { if i < p.options.len() { p.options.remove(i); } })>
                        <Icon d=ic::X cls="w-4 h-4"/>
                    </button>
                </div>
            }).collect_view()}
            <Show when=move || !prod.read().options.is_empty()>
                <button type="button" class=BTN_GHOST on:click=generate>{t("Build combinations", "কম্বিনেশন তৈরি")}</button>
            </Show>
            <Show when=move || !prod.read().variants.is_empty()>
                <div class="overflow-x-auto">
                    <table class="min-w-full text-sm">
                        <thead><tr>
                            <th class=TH>{t("Combination", "কম্বিনেশন")}</th><th class=TH>"SKU"</th><th class=TH>{t("Price", "দাম")}</th>
                            <th class=TH>{t("Old", "আগের")}</th><th class=TH>{t("Cost", "ক্রয়")}</th><th class=TH>{t("Stock", "স্টক")}</th><th class=TH>{t("On", "চালু")}</th><th></th>
                        </tr></thead>
                        <tbody>
                            {move || (0..prod.read().variants.len()).map(|i| view! {
                                <tr>
                                    <td class=TD>{move || prod.read().variants.get(i).map(|v| if v.label.is_empty() { crate::rules::variant_label(&prod.read().options, &v.attrs) } else { v.label.clone() }).unwrap_or_default()}</td>
                                    <td class=TD><input class="w-24 border border-gray-300 px-2 py-1 text-sm"
                                        prop:value=move || prod.read().variants.get(i).map(|v| v.sku.clone()).unwrap_or_default()
                                        on:input=move |ev| prod.update(|p| if let Some(v) = p.variants.get_mut(i) { v.sku = event_target_value(&ev) })/></td>
                                    <td class=TD>{vnum(i, |v| v.price, |v, n| v.price = n)}</td>
                                    <td class=TD>{vnum(i, |v| v.original_price, |v, n| v.original_price = n)}</td>
                                    <td class=TD>{vnum(i, |v| v.cost_price, |v, n| v.cost_price = n)}</td>
                                    <td class=TD>{vnum(i, |v| v.stock, |v, n| v.stock = n)}</td>
                                    <td class=TD><input type="checkbox" prop:checked=move || prod.read().variants.get(i).map(|v| v.is_active).unwrap_or(false)
                                        on:change=move |ev| prod.update(|p| if let Some(v) = p.variants.get_mut(i) { v.is_active = event_target_checked(&ev) })/></td>
                                    <td class=TD><button type="button" class="text-red-600" aria-label="Remove" on:click=move |_| prod.update(|p| { if i < p.variants.len() { p.variants.remove(i); } })><Icon d=ic::X cls="w-4 h-4"/></button></td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_keep_existing_rows() {
        let opt = |n: &str, vals: &[&str]| ProductOption { name: n.into(), kind: "text".into(), values: vals.iter().map(|v| OptionValue { label: v.to_string(), ..Default::default() }).collect() };
        let opts = vec![opt("Size", &["S", "M"]), opt("Color", &["Red", "Blue"])];
        let base = Product { price: 100, ..Default::default() };
        let first = combinations(&opts, &[], &base);
        assert_eq!(first.len(), 4);
        assert_eq!(first[0].price, 100);
        let mut kept = first.clone();
        kept[0].stock = 7;
        kept[0].id = "keep".into();
        let again = combinations(&opts, &kept, &base);
        assert_eq!(again.iter().find(|v| v.id == "keep").unwrap().stock, 7);
        assert!(combinations(&[], &[], &base).is_empty());
    }
}
