use super::*;
use crate::api::cms::*;
use crate::data::use_catalog;
use crate::model::{tk, HomepageSection};

/// Homepage sections: order, on/off, titles, what each row shows (automatic by
/// kind + reference, or a hand-picked product list).
#[component]
pub fn HomepageSections() -> impl IntoView {
    let list = Resource::new(|| (), |_| admin_homepage_sections());
    let editing = RwSignal::new(None::<HomepageSection>);
    let error = RwSignal::new(String::new());
    let save = Action::new(|s: &HomepageSection| homepage_section_save(s.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            editing.set(None);
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| homepage_section_delete(id.clone()));
    let reorder = Action::new(|ids: &Vec<String>| homepage_sections_reorder(ids.clone()));
    Effect::new(move |_| match del.value().get().or_else(|| reorder.value().get()) {
        Some(Ok(_)) => list.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Homepage Sections", "হোমপেজ সেকশন")}</h1>
                <p class="text-sm text-gray-500">
                    {t("Rows of the home page, top to bottom. Switch off, reorder, or pick products by hand.",
                       "হোমপেজের সারি, উপর থেকে নিচে। বন্ধ করুন, ক্রম বদলান, বা নিজে পণ্য বাছুন।")}
                </p>
                <button
                    class=format!("{BTN_SM} ml-auto")
                    on:click=move |_| {
                        error.set(String::new());
                        editing.set(Some(HomepageSection::default()));
                    }
                >
                    {t("+ Add section", "+ নতুন সেকশন")}
                </button>
            </div>
            <ErrorLine msg=error/>
            <For
                each={move || editing.get().into_iter().collect::<Vec<_>>()}
                key=|s| if s.id.is_empty() { "new".to_string() } else { s.id.clone() }
                let:s
            >
                <SectionForm
                    s=s
                    save=Callback::new(move |s| {
                        error.set(String::new());
                        save.dispatch(s);
                    })
                    cancel=Callback::new(move |_| editing.set(None))
                />
            </For>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) => {
                        let total = items.len();
                        let enabled = items.iter().filter(|s| s.enabled).count();
                        let custom = items.iter().filter(|s| !s.builtin).count();
                        let curated = items.iter().filter(|s| !s.product_ids.is_empty()).count();
                        let ids: Vec<String> = items.iter().map(|s| s.id.clone()).collect();
                        view! {
                            <div class="space-y-4">
                                <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                    <Tile label=Signal::derive(t("Sections", "সেকশন")) value=Signal::derive(move || total.to_string())/>
                                    <Tile label=Signal::derive(t("Showing on home", "হোমে দেখাচ্ছে")) value=Signal::derive(move || enabled.to_string())/>
                                    <Tile label=Signal::derive(t("Custom", "কাস্টম")) value=Signal::derive(move || custom.to_string())/>
                                    <Tile label=Signal::derive(t("Hand-picked", "নিজে বাছাই")) value=Signal::derive(move || curated.to_string())/>
                                </div>
                                <div class="space-y-2">
                                    {items.into_iter().enumerate().map(|(i, s)| {
                                        let edit = s.clone();
                                        let toggle_section = s.clone();
                                        let del_id = s.id.clone();
                                        let (ids_up, ids_down) = (ids.clone(), ids.clone());
                                        let kind_label = kind_label(&s.kind, is_bn());
                                        view! {
                                            <div class=format!("{CARD} flex flex-wrap items-center gap-3 {}", if s.enabled { "" } else { "opacity-60" })>
                                                <div class="flex flex-col gap-1">
                                                    <button
                                                        class=BTN_GHOST
                                                        aria-label="Move up"
                                                        disabled=i == 0
                                                        on:click=move |_| {
                                                            let mut v = ids_up.clone();
                                                            v.swap(i, i - 1);
                                                            reorder.dispatch(v);
                                                        }
                                                    >"↑"</button>
                                                    <button
                                                        class=BTN_GHOST
                                                        aria-label="Move down"
                                                        disabled=i + 1 == total
                                                        on:click=move |_| {
                                                            let mut v = ids_down.clone();
                                                            v.swap(i, i + 1);
                                                            reorder.dispatch(v);
                                                        }
                                                    >"↓"</button>
                                                </div>
                                                <div class="min-w-0 flex-1">
                                                    <p class="font-bold">{s.title().to_string()}</p>
                                                    <p class="text-xs text-gray-500">
                                                        {kind_label}
                                                        {(!s.ref_slug.is_empty()).then(|| format!(" · {}", s.ref_slug))}
                                                        {" · "}{s.layout.clone()}
                                                        {if s.product_ids.is_empty() {
                                                            if is_bn() { " · অটোমেটিক".to_string() } else { " · automatic".to_string() }
                                                        } else {
                                                            format!(" · {} {}", s.product_ids.len(), if is_bn() { "টি বাছাই করা পণ্য" } else { "picked products" })
                                                        }}
                                                        {s.builtin.then(|| if is_bn() { " · বিল্ট-ইন" } else { " · built-in" })}
                                                    </p>
                                                </div>
                                                <label class="flex items-center gap-2 text-sm font-semibold">
                                                    <input
                                                        type="checkbox"
                                                        aria-label="Enabled"
                                                        class="h-5 w-5 accent-brand"
                                                        prop:checked=s.enabled
                                                        on:change=move |ev| {
                                                            let mut next = toggle_section.clone();
                                                            next.enabled = event_target_checked(&ev);
                                                            save.dispatch(next);
                                                        }
                                                    />
                                                    {t("On", "চালু")}
                                                </label>
                                                <button class="text-xs font-semibold text-brand" on:click=move |_| {
                                                    error.set(String::new());
                                                    editing.set(Some(edit.clone()));
                                                }>
                                                    {t("Edit", "এডিট")}
                                                </button>
                                                {(!s.builtin).then(|| view! {
                                                    <ConfirmButton
                                                        label=Signal::derive(t("Delete", "মুছুন"))
                                                        on_confirm=Callback::new(move |_| { del.dispatch(del_id.clone()); })
                                                    />
                                                })}
                                            </div>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

fn kind_label(kind: &str, bn: bool) -> &'static str {
    match (kind, bn) {
        ("collection", false) => "Collection",
        ("collection", true) => "কালেকশন",
        ("category", false) => "Category",
        ("category", true) => "ক্যাটাগরি",
        ("brand", false) => "Brand",
        ("brand", true) => "ব্র্যান্ড",
        ("categories", false) => "Category tiles",
        ("categories", true) => "ক্যাটাগরি টাইল",
        ("brands", false) => "Brand tiles",
        ("brands", true) => "ব্র্যান্ড টাইল",
        ("combos", false) => "Combo deals",
        ("combos", true) => "কম্বো ডিল",
        _ => "—",
    }
}

#[component]
fn SectionForm(s: HomepageSection, save: Callback<HomepageSection>, cancel: Callback<()>) -> impl IntoView {
    let catalog = use_catalog();
    let section = RwSignal::new(s);
    let query = RwSignal::new(String::new());
    let text = move |label: &'static str, get: fn(&HomepageSection) -> String, set: fn(&mut HomepageSection, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <input class=INPUT prop:value=move || get(&section.read()) on:input=move |ev| section.update(|s| set(s, event_target_value(&ev)))/>
        </div>
    };
    // Reference suggestions depend on the kind; free text stays possible
    // (e.g. category "oil,spices").
    let ref_options = move || {
        let kind = section.read().kind.clone();
        match kind.as_str() {
            "collection" => ["featured", "best_seller", "just_landed", "combo_deal", "all"].map(String::from).to_vec(),
            "category" => {
                let mut v: Vec<String> = catalog.cats().into_iter().map(|c| c.slug).collect();
                v.extend(["offer", "certified", "combo", "all"].map(String::from));
                v
            }
            "brand" => catalog.brands().into_iter().map(|b| b.slug).collect(),
            _ => vec![],
        }
    };
    let automatic_count = move || {
        let mut probe = section.get();
        probe.product_ids.clear();
        crate::content::resolve_section_ids(&probe, &catalog.products()).len()
    };

    view! {
        <form
            class=format!("{CARD} space-y-4 border-2 border-brand")
            on:submit=move |ev| {
                ev.prevent_default();
                save.run(section.get());
            }
        >
            <div class="grid gap-3 sm:grid-cols-2">
                {text("Title (EN)", |s| s.title_en.clone(), |s, v| s.title_en = v)}
                {text("শিরোনাম (বাংলা)", |s| s.title_bn.clone(), |s, v| s.title_bn = v)}
                <div>
                    <label class=LABEL>{t("Kind", "ধরন")}</label>
                    <select
                        class=INPUT
                        prop:value=move || section.read().kind.clone()
                        on:change=move |ev| section.update(|s| s.kind = event_target_value(&ev))
                    >
                        {["collection", "category", "brand", "categories", "brands", "combos"].map(|k| view! {
                            <option value=k>{move || kind_label(k, is_bn())}</option>
                        })}
                    </select>
                </div>
                <div>
                    <label class=LABEL>{t("Reference (slug)", "রেফারেন্স (স্লাগ)")}</label>
                    <input
                        class=INPUT
                        list="section-refs"
                        placeholder="honey"
                        prop:value=move || section.read().ref_slug.clone()
                        on:input=move |ev| section.update(|s| s.ref_slug = event_target_value(&ev))
                    />
                    <datalist id="section-refs">
                        {move || ref_options().into_iter().map(|r| view! { <option value=r></option> }).collect_view()}
                    </datalist>
                    <p class="mt-1 text-xs text-gray-500">
                        {t("Category takes a comma list too, e.g. oil,spices.", "ক্যাটাগরিতে কমা দিয়ে একাধিক দেওয়া যায়, যেমন oil,spices।")}
                    </p>
                </div>
                <div>
                    <label class=LABEL>{t("Layout", "লেআউট")}</label>
                    <select
                        class=INPUT
                        prop:value=move || section.read().layout.clone()
                        on:change=move |ev| section.update(|s| s.layout = event_target_value(&ev))
                    >
                        <option value="row">{t("Row (carousel)", "সারি (ক্যারোসেল)")}</option>
                        <option value="big">{t("Big cards", "বড় কার্ড")}</option>
                        <option value="grid">{t("Grid", "গ্রিড")}</option>
                    </select>
                </div>
                <label class="flex items-end gap-2 pb-2 text-sm font-semibold">
                    <input
                        type="checkbox"
                        prop:checked=move || section.read().enabled
                        on:change=move |ev| section.update(|s| s.enabled = event_target_checked(&ev))
                    />
                    {t("Showing on home", "হোমে দেখাচ্ছে")}
                </label>
            </div>

            <div class="space-y-2 border-t border-gray-100 pt-3">
                <p class="text-sm font-semibold">{t("Products", "পণ্য")}</p>
                <p class="text-xs text-gray-500">
                    {move || if section.read().product_ids.is_empty() {
                        format!(
                            "{} ({} {})",
                            if is_bn() { "অটোমেটিক: ধরন ও রেফারেন্স অনুযায়ী" } else { "Automatic from kind + reference" },
                            automatic_count(),
                            if is_bn() { "টি পণ্য মিলছে" } else { "products match" },
                        )
                    } else if is_bn() {
                        "নিজে বাছাই করা পণ্য দেখাবে, এই ক্রমেই। সব বাদ দিলে অটোমেটিক হবে।".to_string()
                    } else {
                        "Hand-picked products show in this order. Remove all to go back to automatic.".to_string()
                    }}
                </p>
                <div class="flex flex-wrap gap-2">
                    {move || {
                        let all = catalog.products();
                        section.read().product_ids.iter().enumerate().map(|(i, id)| {
                            let name = all.iter().find(|p| &p.id == id).map(|p| p.name.clone()).unwrap_or_else(|| id.clone());
                            let remove_id = id.clone();
                            view! {
                                <span class="inline-flex items-center gap-1 bg-brand/10 px-2 py-1 text-xs font-semibold text-brand">
                                    {i + 1}". "{name}
                                    <button
                                        type="button"
                                        aria-label="Remove"
                                        class="font-bold"
                                        on:click=move |_| section.update(|s| s.product_ids.retain(|x| x != &remove_id))
                                    >"×"</button>
                                </span>
                            }
                        }).collect_view()
                    }}
                </div>
                <input
                    class=format!("{INPUT} max-w-sm")
                    type="search"
                    placeholder=t("Search products to add…", "যোগ করতে পণ্য খুঁজুন…")
                    bind:value=query
                />
                <div class="max-h-64 divide-y divide-gray-100 overflow-y-auto border border-gray-200">
                    {move || {
                        let q = query.get().trim().to_lowercase();
                        let picked = section.read().product_ids.clone();
                        catalog.products().into_iter()
                            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.category.contains(&q))
                            .take(30)
                            .map(|p| {
                                let id = p.id.clone();
                                let checked = picked.contains(&p.id);
                                view! {
                                    <label class="flex cursor-pointer items-center gap-3 px-3 py-2 text-sm hover:bg-orange-50">
                                        <input
                                            type="checkbox"
                                            prop:checked=checked
                                            on:change=move |ev| {
                                                let on = event_target_checked(&ev);
                                                section.update(|s| {
                                                    if on {
                                                        if !s.product_ids.contains(&id) {
                                                            s.product_ids.push(id.clone());
                                                        }
                                                    } else {
                                                        s.product_ids.retain(|x| x != &id);
                                                    }
                                                });
                                            }
                                        />
                                        <span class="min-w-0 flex-1 truncate font-medium">{p.name.clone()}</span>
                                        <span class="text-xs text-gray-500">{p.category.clone()}</span>
                                        <span class="font-semibold text-brand">{tk(p.price)}</span>
                                    </label>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>

            <div class="flex gap-2">
                <button type="submit" class=BTN_SM>{t("Save section", "সেকশন সেভ করুন")}</button>
                <button type="button" class=BTN_GHOST on:click=move |_| cancel.run(())>{t("Cancel", "বাতিল")}</button>
            </div>
        </form>
    }
}
