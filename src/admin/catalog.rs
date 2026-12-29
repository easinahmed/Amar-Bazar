use super::*;
use crate::api::catalog::*;
use crate::model::{Brand, Category};

#[component]
pub fn Categories() -> impl IntoView {
    let list = Resource::new(|| (), |_| admin_categories());
    let editing = RwSignal::new(None::<Category>);
    let error = RwSignal::new(String::new());
    let save = Action::new(|c: &Category| save_category(c.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            editing.set(None);
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| delete_category(id.clone()));
    Effect::new(move |_| match del.value().get() {
        Some(Ok(_)) => list.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <div class="flex items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Categories", "ক্যাটাগরি")}</h1>
                <button class=format!("{BTN_SM} ml-auto") on:click=move |_| { error.set(String::new()); editing.set(Some(Category::default())) }>{t("+ Add category", "+ নতুন ক্যাটাগরি")}</button>
            </div>
            <ErrorLine msg=error/>
            {move || editing.get().map(|c| view! { <CategoryForm c save=Callback::new(move |c| { error.set(String::new()); save.dispatch(c); }) cancel=Callback::new(move |_| editing.set(None))/> })}
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) => view! {
                        <div class=format!("{CARD} overflow-x-auto p-0")>
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("Category", "ক্যাটাগরি")}</th>
                                    <th class=TH>{t("Subcategories", "সাব-ক্যাটাগরি")}</th>
                                    <th class=TH>{t("Products", "পণ্য")}</th>
                                    <th class=TH>{t("In menu", "মেনুতে")}</th>
                                    <th class=TH>{t("Visible", "দৃশ্যমান")}</th>
                                    <th class=TH></th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {items.into_iter().map(|c| {
                                        let edit = c.clone();
                                        let id = c.id.clone();
                                        view! {
                                            <tr>
                                                <td class=TD>
                                                    <span class="mr-2">{c.emoji.clone()}</span><b>{c.name.clone()}</b>
                                                    <span class="block text-xs text-gray-500">"/category/"{c.slug.clone()}</span>
                                                </td>
                                                <td class=format!("{TD} text-xs text-gray-600")>{c.subcategories.join(", ")}</td>
                                                <td class=TD>{c.product_count}</td>
                                                <td class=TD>{if c.show_in_nav { "✓" } else { "—" }}</td>
                                                <td class=TD>{if c.is_active { "✓" } else { "—" }}</td>
                                                <td class=format!("{TD} whitespace-nowrap")>
                                                    <button class="mr-2 text-xs font-semibold text-brand" on:click=move |_| { error.set(String::new()); editing.set(Some(edit.clone())) }>{t("Edit", "এডিট")}</button>
                                                    <ConfirmButton label=Signal::derive(t("Delete", "মুছুন")) on_confirm=Callback::new(move |_| { del.dispatch(id.clone()); })/>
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
        </div>
    }
}

#[component]
fn CategoryForm(c: Category, save: Callback<Category>, cancel: Callback<()>) -> impl IntoView {
    let cat = RwSignal::new(c);
    let subs = RwSignal::new(cat.get_untracked().subcategories.join("\n"));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let mut c = cat.get();
        c.subcategories = subs.get().lines().map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
        save.run(c);
    };
    let text = move |label: &'static str, get: fn(&Category) -> String, set: fn(&mut Category, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <input class=INPUT prop:value=move || get(&cat.read()) on:input=move |ev| cat.update(|c| set(c, event_target_value(&ev)))/>
        </div>
    };
    view! {
        <form on:submit=submit class=format!("{CARD} grid gap-3 sm:grid-cols-2")>
            {text("Name / নাম", |c| c.name.clone(), |c, v| c.name = v)}
            {text("Slug (auto if empty)", |c| c.slug.clone(), |c, v| c.slug = v)}
            {text("Emoji (no photo)", |c| c.emoji.clone(), |c, v| c.emoji = v)}
            <div>
                <label class=LABEL>{t("Sort order", "ক্রম")}</label>
                <input class=INPUT inputmode="numeric" prop:value=move || cat.read().sort.to_string() on:input=move |ev| cat.update(|c| c.sort = event_target_value(&ev).trim().parse().unwrap_or(0))/>
            </div>
            <div class="sm:col-span-2">{text("Description / বিবরণ", |c| c.description.clone(), |c, v| c.description = v)}</div>
            <div>
                <label class=LABEL>{t("Subcategories (one per line)", "সাব-ক্যাটাগরি (প্রতি লাইনে একটি)")}</label>
                <textarea class=INPUT rows="4" bind:value=subs></textarea>
                <p class="mt-1 text-xs text-gray-500">{t("Renaming one moves its products along.", "নাম বদলালে পণ্যগুলোও সাথে যাবে।")}</p>
            </div>
            <div>
                <label class=LABEL>{t("Image", "ছবি")}</label>
                <ImagesField max=1 folder="categories"
                    images=Signal::derive(move || { let i = cat.read().image.clone(); if i.is_empty() { vec![] } else { vec![i] } })
                    set=Callback::new(move |v: Vec<String>| cat.update(|c| c.image = v.into_iter().next().unwrap_or_default()))/>
            </div>
            <label class="flex items-center gap-2 text-sm"><input type="checkbox" prop:checked=move || cat.read().show_in_nav on:change=move |ev| cat.update(|c| c.show_in_nav = event_target_checked(&ev))/>{t("Show in menu", "মেনুতে দেখান")}</label>
            <label class="flex items-center gap-2 text-sm"><input type="checkbox" prop:checked=move || cat.read().is_active on:change=move |ev| cat.update(|c| c.is_active = event_target_checked(&ev))/>{t("Visible", "দৃশ্যমান")}</label>
            <div class="flex gap-2 sm:col-span-2">
                <button type="submit" class=BTN_SM>{t("Save", "সেভ")}</button>
                <button type="button" class=BTN_GHOST on:click=move |_| cancel.run(())>{t("Cancel", "বাতিল")}</button>
            </div>
        </form>
    }
}

#[component]
pub fn Brands() -> impl IntoView {
    let list = Resource::new(|| (), |_| admin_brands());
    let editing = RwSignal::new(None::<Brand>);
    let error = RwSignal::new(String::new());
    let save = Action::new(|b: &Brand| save_brand(b.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            editing.set(None);
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| delete_brand(id.clone()));
    Effect::new(move |_| match del.value().get() {
        Some(Ok(_)) => list.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <div class="flex items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Brands", "ব্র্যান্ড")}</h1>
                <button class=format!("{BTN_SM} ml-auto") on:click=move |_| { error.set(String::new()); editing.set(Some(Brand::default())) }>{t("+ Add brand", "+ নতুন ব্র্যান্ড")}</button>
            </div>
            <ErrorLine msg=error/>
            {move || editing.get().map(|b| {
                let brand = RwSignal::new(b);
                view! {
                    <form class=format!("{CARD} grid gap-3 sm:grid-cols-2") on:submit=move |ev| { ev.prevent_default(); error.set(String::new()); save.dispatch(brand.get()); }>
                        <div>
                            <label class=LABEL>"Name / নাম"</label>
                            <input class=INPUT required prop:value=move || brand.read().name.clone() on:input=move |ev| brand.update(|b| b.name = event_target_value(&ev))/>
                            <label class="mt-3 flex items-center gap-2 text-sm"><input type="checkbox" prop:checked=move || brand.read().is_active on:change=move |ev| brand.update(|b| b.is_active = event_target_checked(&ev))/>{t("Visible", "দৃশ্যমান")}</label>
                        </div>
                        <div>
                            <label class=LABEL>{t("Logo", "লোগো")}</label>
                            <ImagesField max=1 folder="brands"
                                images=Signal::derive(move || { let i = brand.read().image.clone(); if i.is_empty() { vec![] } else { vec![i] } })
                                set=Callback::new(move |v: Vec<String>| brand.update(|b| b.image = v.into_iter().next().unwrap_or_default()))/>
                        </div>
                        <div class="flex gap-2 sm:col-span-2">
                            <button type="submit" class=BTN_SM>{t("Save", "সেভ")}</button>
                            <button type="button" class=BTN_GHOST on:click=move |_| editing.set(None)>{t("Cancel", "বাতিল")}</button>
                        </div>
                    </form>
                }
            })}
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) => view! {
                        <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                            {items.into_iter().map(|b| {
                                let edit = b.clone();
                                let id = b.id.clone();
                                view! {
                                    <div class=format!("{CARD} flex items-center gap-3")>
                                        <span class="grid h-12 w-12 shrink-0 place-items-center overflow-hidden rounded bg-cream font-bold text-brand">
                                            {if b.image.is_empty() { b.name.chars().next().unwrap_or('?').to_string().into_any() } else { view! { <img src=b.image.clone() class="h-full w-full object-contain" alt=""/> }.into_any() }}
                                        </span>
                                        <div class="min-w-0 flex-1">
                                            <p class="truncate font-semibold">{b.name.clone()}{(!b.is_active).then_some(" (hidden)")}</p>
                                            <p class="text-xs text-gray-500">{b.product_count}" "{t("products", "পণ্য")}</p>
                                        </div>
                                        <button class="text-xs font-semibold text-brand" on:click=move |_| { error.set(String::new()); editing.set(Some(edit.clone())) }>{t("Edit", "এডিট")}</button>
                                        <ConfirmButton label=Signal::derive(t("Delete", "মুছুন")) on_confirm=Callback::new(move |_| { del.dispatch(id.clone()); })/>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any(),
                })}
            </Transition>
        </div>
    }
}
