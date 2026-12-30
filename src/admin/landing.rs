//! Landing pages admin (Marketing): list, new-page template picker, and the
//! editor with Content / Facebook / Stats tabs and the section builder.

use super::*;
use crate::api::catalog::admin_products;
use crate::api::landing::*;
use crate::landing::{section_fields, section_label, template, TEMPLATES, SECTION_TYPES};
use crate::model::{tk, LandingPage, LandingProduct, LandingSection, Product};
use leptos_router::hooks::{use_navigate, use_params_map};

fn status_text(s: &str, bn: bool) -> &'static str {
    match (s, bn) {
        ("live", false) => "Live",
        ("live", true) => "লাইভ",
        ("archived", false) => "Archived",
        ("archived", true) => "আর্কাইভ",
        (_, true) => "ড্রাফট",
        _ => "Draft",
    }
}

#[component]
fn LpStatus(status: String) -> impl IntoView {
    let color = match status.as_str() {
        "live" => "bg-green-100 text-green-800",
        "archived" => "bg-gray-200 text-gray-600",
        _ => "bg-amber-100 text-amber-800",
    };
    let l = expect_context::<Lang>().0;
    view! {
        <span class=format!("inline-block px-2 py-0.5 text-xs font-semibold {color}")>
            {move || status_text(&status, l.get())}
        </span>
    }
}

/// Copy an absolute link for `path` (slug-safe paths only).
fn copy_path(path: &str) {
    crate::landing::run_js(&format!(
        "navigator.clipboard&&navigator.clipboard.writeText(location.origin+'{path}')"
    ));
}

/// Template picker with mini preview swatches (bg / surface / accent / text).
/// The 6 FB-ad styles are badged and described by their layout, not colour.
#[component]
fn TemplatePicker(selected: Signal<String>, on_pick: Callback<String>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    view! {
        <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {TEMPLATES.iter().map(|tpl| {
                let key = tpl.key;
                view! {
                    <button
                        type="button"
                        class=move || if selected.get() == key {
                            "border-2 border-brand p-2 text-left"
                        } else {
                            "border border-gray-200 p-2 text-left hover:border-brand"
                        }
                        on:click=move |_| on_pick.run(key.to_string())
                    >
                        <span class="block p-2" style=format!("background:{};color:{}", tpl.bg, tpl.text)>
                            <span class="block h-2 w-3/4" style=format!("background:{}", tpl.text)></span>
                            <span class="mt-1 block h-2 w-1/2" style=format!("background:{}", tpl.muted)></span>
                            <span class="mt-2 inline-block px-2 py-0.5 text-[10px] font-bold"
                                style=format!("background:{};color:{}", tpl.accent, crate::landing::on_accent(tpl.accent))>
                                "ORDER"
                            </span>
                        </span>
                        <span class="mt-1 flex items-center gap-1 text-xs font-semibold">
                            {tpl.name}
                            {(tpl.layout != "classic").then(|| view! {
                                <span class="bg-brand px-1 py-px text-[9px] font-bold text-white">"FB"</span>
                            })}
                        </span>
                        <span class="block text-[11px] leading-tight text-gray-500">
                            {move || if l.get() { tpl.desc_bn } else { tpl.desc_en }}
                        </span>
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
pub fn LandingPages() -> impl IntoView {
    let list = Resource::new(|| (), |_| landing_list());
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let search = RwSignal::new(String::new());
    let status_filter = RwSignal::new(String::new());
    let new_open = RwSignal::new(false);
    let new_name = RwSignal::new(String::new());
    let new_template = RwSignal::new("pop".to_string());
    let navigate = use_navigate();
    let create = Action::new(|p: &LandingPage| landing_save(p.clone()));
    Effect::new(move |_| match create.value().get() {
        Some(Ok(p)) => navigate(&format!("/admin/landing-pages/{}", p.id), Default::default()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let dup = Action::new(|id: &String| landing_duplicate(id.clone()));
    let del = Action::new(|id: &String| landing_delete(id.clone()));
    Effect::new(move |_| match dup.value().get().or_else(|| del.value().get().map(|r| r.map(|_| LandingPage::default()))) {
        Some(Ok(_)) => list.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let bn = expect_context::<Lang>().0;

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Landing Pages", "ল্যান্ডিং পেজ")}</h1>
                <p class="text-sm text-gray-500">
                    {t("Facebook ad sales pages with on-page ordering.", "ফেসবুক বিজ্ঞাপনের বিক্রয় পেজ, পেজেই অর্ডার।")}
                </p>
                <button class=format!("{BTN_SM} ml-auto") on:click=move |_| new_open.update(|o| *o = !*o)>
                    {t("+ New page", "+ নতুন পেজ")}
                </button>
            </div>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            <Show when=move || new_open.get()>
                <div class=format!("{CARD} space-y-3 border-2 border-brand")>
                    <h2 class="font-bold">{t("New landing page", "নতুন ল্যান্ডিং পেজ")}</h2>
                    <div class="max-w-md">
                        <label class=LABEL>{t("Page name", "পেজের নাম")}</label>
                        <input class=INPUT bind:value=new_name
                            placeholder=move || if bn.get() { "যেমন: ঈদ অফার — জুতা" } else { "e.g. Eid offer — shoes" }/>
                    </div>
                    <div>
                        <span class=LABEL>{t("Template", "টেমপ্লেট")}</span>
                        <TemplatePicker
                            selected=Signal::derive(move || new_template.get())
                            on_pick=Callback::new(move |k: String| new_template.set(k))/>
                    </div>
                    <div class="flex gap-2">
                        <button
                            class=BTN_SM
                            disabled=move || create.pending().get()
                            on:click=move |_| {
                                if new_name.get().trim().is_empty() {
                                    error.set(if bn.get() { "পেজের নাম দিন".into() } else { "Give the page a name".into() });
                                    return;
                                }
                                error.set(String::new());
                                create.dispatch(LandingPage {
                                    name: new_name.get(),
                                    template: new_template.get(),
                                    sections: crate::landing::template_sections(&new_template.get()),
                                    ..Default::default()
                                });
                            }
                        >
                            {t("Create draft", "ড্রাফট তৈরি করুন")}
                        </button>
                        <button class=BTN_GHOST on:click=move |_| new_open.set(false)>{t("Cancel", "বাতিল")}</button>
                    </div>
                </div>
            </Show>
            <div class="flex flex-wrap gap-2">
                <input class=format!("{INPUT} max-w-xs") bind:value=search
                    placeholder=move || if bn.get() { "নাম বা স্লাগ খুঁজুন" } else { "Search name or slug" }/>
                <select class=format!("{INPUT} w-44") prop:value=move || status_filter.get()
                    on:change=move |ev| status_filter.set(event_target_value(&ev))>
                    <option value="">{t("All statuses", "সব স্ট্যাটাস")}</option>
                    <option value="draft">{t("Draft", "ড্রাফট")}</option>
                    <option value="live">{t("Live", "লাইভ")}</option>
                    <option value="archived">{t("Archived", "আর্কাইভ")}</option>
                </select>
            </div>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(pages) => {
                        let q = search.get().to_lowercase();
                        let sf = status_filter.get();
                        let pages: Vec<LandingPage> = pages
                            .into_iter()
                            .filter(|p| (sf.is_empty() || p.status == sf)
                                && (q.is_empty() || p.name.to_lowercase().contains(&q) || p.slug.contains(&q)))
                            .collect();
                        view! {
                            <div class=format!("{CARD} overflow-x-auto p-0")>
                                <table class="min-w-full text-sm">
                                    <thead class="bg-gray-50"><tr>
                                        <th class=TH>{t("Page", "পেজ")}</th>
                                        <th class=TH>{t("Template", "টেমপ্লেট")}</th>
                                        <th class=TH>{t("Status", "স্ট্যাটাস")}</th>
                                        <th class=TH>{t("Views 30d", "ভিউ ৩০ দিন")}</th>
                                        <th class=TH>{t("Orders 30d", "অর্ডার ৩০ দিন")}</th>
                                        <th class=TH>{t("Conversion", "কনভার্সন")}</th>
                                        <th class=TH>{t("Last edited", "শেষ এডিট")}</th>
                                        <th class=TH></th>
                                    </tr></thead>
                                    <tbody class="divide-y divide-gray-100">
                                        {pages.is_empty().then(|| view! {
                                            <tr><td colspan="8" class="py-10 text-center text-gray-500">
                                                {t("No landing pages yet. Create one for your next ad.", "এখনো কোনো ল্যান্ডিং পেজ নেই। পরের বিজ্ঞাপনের জন্য তৈরি করুন।")}
                                            </td></tr>
                                        })}
                                        {pages.into_iter().map(|p| {
                                            let (id, id2) = (p.id.clone(), p.id.clone());
                                            let slug = p.slug.clone();
                                            let tpl = template(&p.template);
                                            view! {
                                                <tr class="hover:bg-gray-50">
                                                    <td class=TD>
                                                        <a href=format!("/admin/landing-pages/{}", p.id) class="font-medium hover:text-brand">
                                                            {p.name.clone()}
                                                        </a>
                                                        <span class="block text-xs text-gray-500">"/lp/"{p.slug.clone()}</span>
                                                    </td>
                                                    <td class=TD>
                                                        <span class="inline-flex items-center gap-1.5">
                                                            <span class="inline-block h-3.5 w-3.5 border border-gray-300"
                                                                style=format!("background:{}", tpl.accent)></span>
                                                            {tpl.name}
                                                        </span>
                                                    </td>
                                                    <td class=TD><LpStatus status=p.status.clone()/></td>
                                                    <td class=TD>{p.views_30d}</td>
                                                    <td class=TD>{p.orders_30d}</td>
                                                    <td class=TD>{format!("{:.1}%", p.conversion_pct())}</td>
                                                    <td class=format!("{TD} whitespace-nowrap text-gray-500")>{date_time(p.updated_at)}</td>
                                                    <td class=format!("{TD} whitespace-nowrap")>
                                                        <a class="mr-2 text-xs font-semibold text-brand"
                                                            href=format!("/admin/landing-pages/{id}")>{t("Edit", "এডিট")}</a>
                                                        <a class="mr-2 text-xs font-semibold text-gray-600 hover:text-brand" target="_blank"
                                                            href=format!("/lp/{}?preview={}", p.slug, p.preview_token)>{t("Preview ↗", "প্রিভিউ ↗")}</a>
                                                        <button class="mr-2 text-xs font-semibold text-gray-600 hover:text-brand"
                                                            on:click=move |_| {
                                                                copy_path(&format!("/lp/{slug}"));
                                                                notice.set(if bn.get() { "লিংক কপি হয়েছে".into() } else { "Link copied".into() });
                                                            }>
                                                            {t("Copy link", "লিংক কপি")}
                                                        </button>
                                                        <button class="mr-2 text-xs font-semibold text-gray-600 hover:text-brand"
                                                            on:click=move |_| { dup.dispatch(id2.clone()); }>
                                                            {t("Duplicate", "কপি করুন")}
                                                        </button>
                                                        <ConfirmButton label=Signal::derive(t("Delete", "মুছুন"))
                                                            on_confirm=Callback::new(move |_| { del.dispatch(id.clone()); })/>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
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
pub fn LandingEditor() -> impl IntoView {
    let params = use_params_map();
    let id = move || params.read().get("id").unwrap_or_default();
    let loaded = Resource::new(id, |id| landing_get_admin(id));
    view! {
        <div class="space-y-4">
            <a href="/admin/landing-pages" class="text-sm text-gray-500 hover:text-brand">
                {t("‹ All landing pages", "‹ সব ল্যান্ডিং পেজ")}
            </a>
            <Transition fallback=Loading>
                {move || match loaded.get() {
                    Some(Ok(p)) => view! { <EditorForm p/> }.into_any(),
                    Some(Err(e)) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    None => view! { <Loading/> }.into_any(),
                }}
            </Transition>
        </div>
    }
}

fn ms_to_input(ms: i64) -> String {
    if ms <= 0 {
        String::new()
    } else {
        crate::rules::dhaka_datetime(ms).replace(' ', "T")
    }
}

fn input_to_ms(s: &str) -> i64 {
    let Some((date, time)) = s.split_once('T') else { return 0 };
    let Some(day) = crate::rules::dhaka_day_start(date) else { return 0 };
    let mut parts = time.split(':');
    let h: i64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let m: i64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    day + (h * 60 + m) * 60 * 1000
}

#[component]
fn EditorForm(p: LandingPage) -> impl IntoView {
    let page = RwSignal::new(p);
    let tab = RwSignal::new("content".to_string());
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let bn = expect_context::<Lang>().0;
    let navigate = use_navigate();
    let catalog = Resource::new(|| (), |_| admin_products(false));

    let save = Action::new(|p: &LandingPage| landing_save(p.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(saved)) => {
            page.set(saved);
            notice.set(if bn.get() { "সেভ হয়েছে".into() } else { "Saved".into() });
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let set_status = Action::new(|(id, s): &(String, String)| landing_set_status(id.clone(), s.clone()));
    Effect::new(move |_| match set_status.value().get() {
        Some(Ok(saved)) => {
            page.update(|p| {
                p.status = saved.status.clone();
                p.updated_at = saved.updated_at;
            });
            notice.set(if bn.get() { "স্ট্যাটাস বদলেছে".into() } else { "Status changed".into() });
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let dup = Action::new(|id: &String| landing_duplicate(id.clone()));
    let nav2 = navigate.clone();
    Effect::new(move |_| match dup.value().get() {
        Some(Ok(copy)) => nav2(&format!("/admin/landing-pages/{}", copy.id), Default::default()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| landing_delete(id.clone()));
    Effect::new(move |_| match del.value().get() {
        Some(Ok(())) => navigate("/admin/landing-pages", Default::default()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let text = move |en: &'static str, b: &'static str, get: fn(&LandingPage) -> String, set: fn(&mut LandingPage, String)| view! {
        <div>
            <label class=LABEL>{t(en, b)}</label>
            <input class=INPUT prop:value=move || get(&page.read())
                on:input=move |ev| page.update(|p| set(p, event_target_value(&ev)))/>
        </div>
    };

    let checklist = move || {
        let p = page.read();
        vec![
            (t("Page address (slug) is set", "পেজের ঠিকানা (স্লাগ) আছে"), !p.slug.trim().is_empty()),
            (t("Headline is written", "হেডলাইন লেখা আছে"), !p.headline().trim().is_empty()),
            (t("At least one product is added", "অন্তত একটি পণ্য যোগ করা আছে"), !p.products.is_empty()),
            (
                t("A photo or video is added", "ছবি বা ভিডিও যোগ করা আছে"),
                !p.photos.is_empty() || !p.video_url.trim().is_empty() || p.products.iter().any(|x| !x.image.is_empty()),
            ),
            (
                t("A phone / WhatsApp number is set", "ফোন / WhatsApp নম্বর আছে"),
                !p.contact.call.trim().is_empty() || !p.contact.whatsapp.trim().is_empty(),
            ),
        ]
    };

    let preview_open = RwSignal::new(false);
    let preview_phone = RwSignal::new(true);

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-2">
                <h1 class="text-2xl font-bold">{move || page.read().name.clone()}</h1>
                {move || view! { <LpStatus status=page.read().status.clone()/> }}
                <span class="text-sm text-gray-500">{move || format!("/lp/{}", page.read().slug)}</span>
                <span class="ml-auto flex flex-wrap gap-2">
                    <a class=BTN_GHOST target="_blank"
                        href=move || format!("/lp/{}?preview={}", page.read().slug, page.read().preview_token)>
                        {t("Preview ↗", "প্রিভিউ ↗")}
                    </a>
                    <button class=BTN_GHOST on:click=move |_| {
                        copy_path(&format!("/lp/{}", page.read().slug));
                        notice.set(if bn.get() { "লিংক কপি হয়েছে".into() } else { "Link copied".into() });
                    }>{t("Copy link", "লিংক কপি")}</button>
                    <button class=BTN_GHOST on:click=move |_| { dup.dispatch(page.read().id.clone()); }>
                        {t("Duplicate", "কপি করুন")}
                    </button>
                    <ConfirmButton
                        label=Signal::derive(t("Delete", "মুছুন"))
                        cls="inline-flex items-center gap-1 border border-red-200 bg-white px-3 py-1.5 text-xs font-semibold text-red-600 hover:border-red-400"
                        on_confirm=Callback::new(move |_| { del.dispatch(page.read().id.clone()); })/>
                    <button class=BTN_SM disabled=move || save.pending().get()
                        on:click=move |_| { error.set(String::new()); notice.set(String::new()); save.dispatch(page.get()); }>
                        {move || if save.pending().get() { "…" } else if bn.get() { "সেভ করুন" } else { "Save" }}
                    </button>
                </span>
            </div>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>

            <div class="flex flex-wrap items-center gap-2">
                {["content", "facebook", "stats"].map(|key| {
                    let (en, b) = match key {
                        "facebook" => ("Facebook", "ফেসবুক"),
                        "stats" => ("Stats", "পরিসংখ্যান"),
                        _ => ("Content", "কনটেন্ট"),
                    };
                    view! {
                        <button
                            class=move || if tab.get() == key {
                                "bg-brand px-4 py-2 text-sm font-semibold text-white"
                            } else {
                                "border border-gray-300 bg-white px-4 py-2 text-sm font-semibold hover:border-brand"
                            }
                            on:click=move |_| tab.set(key.to_string())
                        >
                            {t(en, b)}
                        </button>
                    }
                })}
                <span class="ml-auto flex items-center gap-2 text-sm">
                    <span class="font-semibold text-gray-600">{t("Status:", "স্ট্যাটাস:")}</span>
                    {["draft", "live", "archived"].map(|s| view! {
                        <button
                            class=move || if page.read().status == s {
                                "bg-forest px-3 py-1.5 text-xs font-semibold text-white"
                            } else {
                                "border border-gray-300 bg-white px-3 py-1.5 text-xs font-semibold hover:border-brand"
                            }
                            on:click=move |_| {
                                error.set(String::new());
                                set_status.dispatch((page.read().id.clone(), s.to_string()));
                            }
                        >
                            {move || status_text(s, bn.get())}
                        </button>
                    })}
                </span>
            </div>

            <Show when=move || tab.get() == "content">
                <div class="space-y-4">
                    <div class=format!("{CARD} space-y-3")>
                        <h2 class="font-bold">{t("Publish checklist", "প্রকাশের চেকলিস্ট")}</h2>
                        <ul class="grid gap-1 text-sm sm:grid-cols-2">
                            {move || checklist().into_iter().map(|(label, ok)| view! {
                                <li class=if ok { "text-green-700" } else { "text-red-600" }>
                                    {if ok { "✓ " } else { "✗ " }}{label()}
                                </li>
                            }).collect_view()}
                        </ul>
                        <p class="text-xs text-gray-500">
                            {t("Save first, then switch to Live. Drafts open only with the preview link in a staff session.",
                               "আগে সেভ করুন, তারপর লাইভ করুন। ড্রাফট শুধু প্রিভিউ লিংকে স্টাফ সেশনে খুলবে।")}
                        </p>
                        <div class="flex flex-wrap items-center gap-2">
                            <button class=BTN_GHOST on:click=move |_| preview_open.update(|o| *o = !*o)>
                                {t("Toggle preview", "প্রিভিউ দেখুন/লুকান")}
                            </button>
                            <Show when=move || preview_open.get()>
                                <button class=BTN_GHOST on:click=move |_| preview_phone.set(true)>{t("Phone", "ফোন")}</button>
                                <button class=BTN_GHOST on:click=move |_| preview_phone.set(false)>{t("Desktop", "ডেস্কটপ")}</button>
                            </Show>
                        </div>
                        <Show when=move || preview_open.get()>
                            <div class="overflow-auto border border-gray-200 bg-gray-50 p-2">
                                <iframe
                                    title="Landing preview"
                                    class="mx-auto block h-[640px] bg-white"
                                    style=move || format!("width:{}", if preview_phone.get() { "390px" } else { "100%" })
                                    src=move || format!("/lp/{}?preview={}", page.read().slug, page.read().preview_token)
                                ></iframe>
                            </div>
                        </Show>
                    </div>

                    <div class=format!("{CARD} space-y-3")>
                        <h2 class="font-bold">{t("Page basics", "পেজের মূল তথ্য")}</h2>
                        <div class="grid gap-3 sm:grid-cols-2">
                            {text("Page name", "পেজের নাম", |p| p.name.clone(), |p, v| p.name = v)}
                            {text("Slug (page address)", "স্লাগ (পেজের ঠিকানা)", |p| p.slug.clone(), |p, v| p.slug = v)}
                            {text("Headline (Bangla)", "হেডলাইন (বাংলা)", |p| p.headline_bn.clone(), |p, v| p.headline_bn = v)}
                            {text("Headline (English)", "হেডলাইন (English)", |p| p.headline_en.clone(), |p, v| p.headline_en = v)}
                            {text("Sub-headline (Bangla)", "উপ-হেডলাইন (বাংলা)", |p| p.subheadline_bn.clone(), |p, v| p.subheadline_bn = v)}
                            {text("Sub-headline (English)", "উপ-হেডলাইন (English)", |p| p.subheadline_en.clone(), |p, v| p.subheadline_en = v)}
                            {text("Badge (Bangla)", "ব্যাজ (বাংলা)", |p| p.badge_bn.clone(), |p, v| p.badge_bn = v)}
                            {text("Badge (English)", "ব্যাজ (English)", |p| p.badge_en.clone(), |p, v| p.badge_en = v)}
                            {text("Button text (Bangla)", "বোতামের লেখা (বাংলা)", |p| p.button_text_bn.clone(), |p, v| p.button_text_bn = v)}
                            {text("Button text (English)", "বোতামের লেখা (English)", |p| p.button_text_en.clone(), |p, v| p.button_text_en = v)}
                            {text("Video link (YouTube/Facebook)", "ভিডিও লিংক (YouTube/Facebook)", |p| p.video_url.clone(), |p, v| p.video_url = v)}
                            <div>
                                <label class=LABEL>{t("Offer ends (countdown)", "অফার শেষ (কাউন্টডাউন)")}</label>
                                <input type="datetime-local" class=INPUT
                                    prop:value=move || ms_to_input(page.read().countdown_ends_at)
                                    on:change=move |ev| page.update(|p| p.countdown_ends_at = input_to_ms(&event_target_value(&ev)))/>
                            </div>
                            <div>
                                <label class=LABEL>{t("Accent colour (empty = template)", "অ্যাকসেন্ট রঙ (খালি = টেমপ্লেটের)")}</label>
                                <span class="flex items-center gap-2">
                                    <input type="color" class="h-9 w-12 border border-gray-300 bg-white p-0.5"
                                        prop:value=move || {
                                            let a = page.read().accent_colour.clone();
                                            if crate::landing::valid_hex(&a) { a } else { template(&page.read().template).accent.to_string() }
                                        }
                                        on:input=move |ev| page.update(|p| p.accent_colour = event_target_value(&ev))/>
                                    <input class=INPUT placeholder="#e63946"
                                        prop:value=move || page.read().accent_colour.clone()
                                        on:input=move |ev| page.update(|p| p.accent_colour = event_target_value(&ev))/>
                                </span>
                            </div>
                            <label class="flex items-center gap-2 self-end pb-2 text-sm font-semibold">
                                <input type="checkbox" prop:checked=move || page.read().demo_content
                                    on:change=move |ev| page.update(|p| p.demo_content = event_target_checked(&ev))/>
                                {t("Demo content for empty sections", "খালি সেকশনে ডেমো কনটেন্ট")}
                            </label>
                        </div>
                        <div>
                            <span class=LABEL>{t("Template (switching keeps content; FB styles also reorder sections on the live page)", "টেমপ্লেট (বদলালে কনটেন্ট থাকবে; FB স্টাইলে লাইভ পেজে সেকশনের ক্রমও বদলাবে)")}</span>
                            <TemplatePicker
                                selected=Signal::derive(move || page.read().template.clone())
                                on_pick=Callback::new(move |k: String| page.update(|p| p.template = k))/>
                        </div>
                        <div>
                            <span class=LABEL>{t("Photos (max 8)", "ছবি (সর্বোচ্চ ৮)")}</span>
                            <ImagesField
                                images=Signal::derive(move || page.read().photos.clone())
                                set=Callback::new(move |v: Vec<String>| page.update(|p| p.photos = v))
                                folder="landing"
                                max=8/>
                        </div>
                    </div>

                    <ProductsEditor page=page catalog=catalog/>

                    <div class=format!("{CARD} space-y-3")>
                        <h2 class="font-bold">{t("Contact & payment", "যোগাযোগ ও পেমেন্ট")}</h2>
                        <div class="grid gap-3 sm:grid-cols-2">
                            {text("WhatsApp number", "WhatsApp নম্বর", |p| p.contact.whatsapp.clone(), |p, v| p.contact.whatsapp = v)}
                            {text("Call number", "কলের নম্বর", |p| p.contact.call.clone(), |p, v| p.contact.call = v)}
                            {text("Messenger link or username", "Messenger লিংক বা ইউজারনেম", |p| p.contact.messenger.clone(), |p, v| p.contact.messenger = v)}
                            <span></span>
                            {text("Manual bKash number (empty = shop setting)", "ম্যানুয়াল bKash নম্বর (খালি = শপ সেটিং)", |p| p.payment.bkash_number.clone(), |p, v| p.payment.bkash_number = v)}
                            {text("Manual Nagad number (empty = shop setting)", "ম্যানুয়াল Nagad নম্বর (খালি = শপ সেটিং)", |p| p.payment.nagad_number.clone(), |p, v| p.payment.nagad_number = v)}
                            <label class="flex items-center gap-2 text-sm font-semibold">
                                <input type="checkbox" prop:checked=move || page.read().payment.cod_enabled
                                    on:change=move |ev| page.update(|p| p.payment.cod_enabled = event_target_checked(&ev))/>
                                {t("Cash on delivery", "ক্যাশ অন ডেলিভারি")}
                            </label>
                            <label class="flex items-center gap-2 text-sm font-semibold">
                                <input type="checkbox" prop:checked=move || page.read().payment.online_enabled
                                    on:change=move |ev| page.update(|p| p.payment.online_enabled = event_target_checked(&ev))/>
                                {t("Online gateways (flow comes in Phase 9)", "অনলাইন গেটওয়ে (ফ্লো Phase 9-এ আসবে)")}
                            </label>
                        </div>
                    </div>

                    <SectionBuilder page=page/>
                </div>
            </Show>

            <Show when=move || tab.get() == "facebook">
                <div class=format!("{CARD} space-y-3")>
                    <h2 class="font-bold">{t("Meta Pixel & Conversions API", "Meta Pixel ও Conversions API")}</h2>
                    <div class="grid gap-3 sm:grid-cols-2">
                        {text("Meta Pixel ID", "Meta Pixel ID", |p| p.meta_pixel_id.clone(), |p, v| p.meta_pixel_id = v)}
                        {text("Test event code (optional)", "টেস্ট ইভেন্ট কোড (ঐচ্ছিক)", |p| p.capi_test_code.clone(), |p, v| p.capi_test_code = v)}
                        <div class="sm:col-span-2">
                            <label class=LABEL>{t("Conversions API token (masked; empty keeps saved)", "Conversions API টোকেন (মাস্ক করা; খালি রাখলে আগেরটাই থাকবে)")}</label>
                            <input type="password" class=INPUT autocomplete="off"
                                prop:value=move || page.read().capi_token.clone()
                                on:input=move |ev| page.update(|p| p.capi_token = event_target_value(&ev))/>
                            <p class="mt-1 text-xs text-gray-500">
                                {t("Stored server-side only; never shown again in full.",
                                   "শুধু সার্ভারে থাকে; পুরোটা আর দেখানো হয় না।")}
                            </p>
                        </div>
                    </div>
                    <p class="text-sm text-gray-600">
                        {t("Browser Pixel fires PageView and Purchase; the server sends a matching CAPI Purchase (same event ID) with the hashed phone number.",
                           "ব্রাউজার Pixel PageView ও Purchase পাঠায়; সার্ভার একই event ID দিয়ে হ্যাশ করা ফোন নম্বরসহ CAPI Purchase পাঠায়।")}
                    </p>
                    <p class="text-sm">
                        <span class="font-semibold">{t("Last server event: ", "শেষ সার্ভার ইভেন্ট: ")}</span>
                        {move || {
                            let p = page.read();
                            if p.last_capi_status.is_empty() {
                                if bn.get() { "এখনো পাঠানো হয়নি".to_string() } else { "Nothing sent yet".to_string() }
                            } else {
                                format!("{} · {}", p.last_capi_status, date_time(p.last_capi_at))
                            }
                        }}
                    </p>
                    <div class="bg-gray-50 p-3 text-sm">
                        <p class="font-semibold">{t("Ads Manager URL parameters", "Ads Manager URL প্যারামিটার")}</p>
                        <p class="mt-1 break-all font-mono text-xs">
                            {move || format!("/lp/{}?utm_campaign={{{{campaign.name}}}}&utm_content={{{{ad.name}}}}", page.read().slug)}
                        </p>
                        <p class="mt-1 text-xs text-gray-500">
                            {t("Paste this as the ad destination URL so campaign/ad stats fill in automatically.",
                               "বিজ্ঞাপনের গন্তব্য URL হিসেবে এটি দিন, ক্যাম্পেইন/অ্যাড পরিসংখ্যান নিজে থেকেই ভরবে।")}
                        </p>
                    </div>
                    <a class="text-sm font-semibold text-brand hover:underline" target="_blank" rel="noopener"
                        href="https://business.facebook.com/events_manager">
                        {t("Open Events Manager ↗", "Events Manager খুলুন ↗")}
                    </a>
                </div>
            </Show>

            <Show when=move || tab.get() == "stats">
                {move || view! { <StatsTab id=page.read().id.clone()/> }}
            </Show>
        </div>
    }
}

#[component]
fn ProductsEditor(
    page: RwSignal<LandingPage>,
    catalog: Resource<Result<Vec<Product>, ServerFnError>>,
) -> impl IntoView {
    let pick_product = RwSignal::new(String::new());
    let pick_variant = RwSignal::new(String::new());
    let pick_type = RwSignal::new("percent".to_string());
    let pick_value = RwSignal::new("0".to_string());
    let form_error = RwSignal::new(String::new());
    let bn = expect_context::<Lang>().0;
    let products = move || catalog.get().and_then(Result::ok).unwrap_or_default();

    let add = move |_| {
        let all = products();
        let Some(p) = all.iter().find(|p| p.id == pick_product.get_untracked()) else {
            form_error.set(if bn.get() { "প্রথমে পণ্য বাছুন".into() } else { "Pick a product first".into() });
            return;
        };
        if page.read().products.len() >= 4 {
            form_error.set(if bn.get() { "সর্বোচ্চ ৪টি পণ্য".into() } else { "At most 4 products".into() });
            return;
        }
        let vid = pick_variant.get_untracked();
        if !p.variants.is_empty() && vid.is_empty() {
            form_error.set(if bn.get() { "পণ্যের অপশন বাছুন".into() } else { "Choose the product options".into() });
            return;
        }
        let variant = p.variants.iter().find(|v| v.id == vid);
        let item = LandingProduct {
            product_id: p.id.clone(),
            variant_id: vid,
            discount_type: pick_type.get_untracked(),
            discount_value: pick_value.get_untracked().trim().parse().unwrap_or(0),
            name: p.name.clone(),
            variant_label: variant.map(|v| v.label.clone()).unwrap_or_default(),
            image: variant
                .and_then(|v| v.images.first().cloned())
                .or_else(|| p.images.first().cloned())
                .unwrap_or_default(),
            price: variant.map(|v| v.price).unwrap_or(p.price),
            original_price: variant.map(|v| v.original_price).unwrap_or(p.original_price),
            stock: variant.map(|v| v.stock).unwrap_or(p.stock),
        };
        if page.read().products.iter().any(|x| x.product_id == item.product_id && x.variant_id == item.variant_id) {
            form_error.set(if bn.get() { "এই পণ্য আগেই যোগ করা আছে".into() } else { "That product is already added".into() });
            return;
        }
        form_error.set(String::new());
        page.update(|pg| pg.products.push(item));
    };

    view! {
        <div class=format!("{CARD} space-y-3")>
            <h2 class="font-bold">{t("Products & offer discount (max 4)", "পণ্য ও অফার ছাড় (সর্বোচ্চ ৪)")}</h2>
            <ErrorLine msg=form_error/>
            <div class="space-y-2">
                {move || page.read().products.iter().cloned().enumerate().map(|(i, item)| {
                    let name = if item.variant_label.is_empty() {
                        item.name.clone()
                    } else {
                        format!("{} — {}", item.name, item.variant_label)
                    };
                    view! {
                        <div class="flex flex-wrap items-center gap-3 border border-gray-200 p-3">
                            {(!item.image.is_empty()).then(|| view! {
                                <img src=item.image.clone() alt="" class="h-12 w-12 object-cover"/>
                            })}
                            <span class="min-w-40 flex-1">
                                <span class="block font-semibold">{name}</span>
                                <span class="block text-xs text-gray-500">
                                    {format!("{} · {} {}", tk(item.price), item.stock, if bn.get() { "স্টকে" } else { "in stock" })}
                                </span>
                            </span>
                            <select class=format!("{INPUT} w-32")
                                prop:value=item.discount_type.clone()
                                on:change=move |ev| page.update(|p| {
                                    if let Some(x) = p.products.get_mut(i) {
                                        x.discount_type = event_target_value(&ev);
                                    }
                                })>
                                <option value="none">{t("No discount", "ছাড় নেই")}</option>
                                <option value="percent">{t("% off", "% ছাড়")}</option>
                                <option value="amount">{t("Taka off", "টাকা ছাড়")}</option>
                            </select>
                            <input class=format!("{INPUT} w-24") inputmode="numeric"
                                prop:value=item.discount_value.to_string()
                                on:input=move |ev| page.update(|p| {
                                    if let Some(x) = p.products.get_mut(i) {
                                        x.discount_value = event_target_value(&ev).trim().parse().unwrap_or(0);
                                    }
                                })/>
                            <span class="text-sm">
                                {t("Offer price: ", "অফার প্রাইস: ")}
                                <b class="text-brand">{move || page.read().products.get(i).map(|x| tk(x.discounted_price())).unwrap_or_default()}</b>
                            </span>
                            <button type="button" class="text-xs font-semibold text-red-600"
                                on:click=move |_| page.update(|p| { p.products.remove(i); })>
                                {t("Remove", "সরান")}
                            </button>
                        </div>
                    }
                }).collect_view()}
            </div>
            <div class="grid gap-2 sm:grid-cols-[2fr_1fr_1fr_1fr_auto]">
                <select class=INPUT prop:value=move || pick_product.get()
                    on:change=move |ev| {
                        pick_product.set(event_target_value(&ev));
                        pick_variant.set(String::new());
                    }>
                    <option value="">{t("Choose a product…", "পণ্য বাছুন…")}</option>
                    {move || products().into_iter().map(|p| view! {
                        <option value=p.id.clone()>{format!("{} — {}", p.name, tk(p.price))}</option>
                    }).collect_view()}
                </select>
                <select class=INPUT prop:value=move || pick_variant.get()
                    on:change=move |ev| pick_variant.set(event_target_value(&ev))>
                    <option value="">{t("Options…", "অপশন…")}</option>
                    {move || {
                        let all = products();
                        all.iter()
                            .find(|p| p.id == pick_product.get())
                            .map(|p| p.variants.iter().filter(|v| v.is_active).map(|v| view! {
                                <option value=v.id.clone()>{format!("{} — {}", v.label, tk(v.price))}</option>
                            }).collect_view())
                            .unwrap_or_default()
                    }}
                </select>
                <select class=INPUT prop:value=move || pick_type.get()
                    on:change=move |ev| pick_type.set(event_target_value(&ev))>
                    <option value="none">{t("No discount", "ছাড় নেই")}</option>
                    <option value="percent">{t("% off", "% ছাড়")}</option>
                    <option value="amount">{t("Taka off", "টাকা ছাড়")}</option>
                </select>
                <input class=INPUT inputmode="numeric" bind:value=pick_value
                    placeholder=move || if bn.get() { "ছাড়ের পরিমাণ" } else { "Discount" }/>
                <button type="button" class=BTN_SM on:click=add>{t("+ Add", "+ যোগ করুন")}</button>
            </div>
        </div>
    }
}

#[component]
fn SectionBuilder(page: RwSignal<LandingPage>) -> impl IntoView {
    let add_kind = RwSignal::new("features".to_string());
    let bn = expect_context::<Lang>().0;
    view! {
        <div class=format!("{CARD} space-y-3")>
            <h2 class="font-bold">{t("Section builder", "সেকশন বিল্ডার")}</h2>
            <p class="text-xs text-gray-500">
                {t("Order, hide or remove sections. Empty fields show demo content (when on) so the page never looks broken.",
                   "সেকশনের ক্রম বদলান, লুকান বা সরান। খালি ফিল্ডে ডেমো কনটেন্ট দেখাবে (চালু থাকলে)।")}
            </p>
            <div class="space-y-2">
                {move || page.read().sections.iter().cloned().enumerate().map(|(i, section)| {
                    let kind = section.kind.clone();
                    let fields = section_fields(&kind);
                    view! {
                        <div class=if section.visible {
                            "border border-gray-200 p-3"
                        } else {
                            "border border-gray-200 bg-gray-50 p-3 opacity-70"
                        }>
                            <div class="flex flex-wrap items-center gap-2">
                                <b class="text-sm">{format!("{}. {}", i + 1, section_label(&kind, bn.get()))}</b>
                                <span class="text-xs text-gray-400">{kind.clone()}</span>
                                <span class="ml-auto flex items-center gap-1">
                                    <label class="mr-2 flex items-center gap-1 text-xs font-semibold">
                                        <input type="checkbox" prop:checked=section.visible
                                            on:change=move |ev| page.update(|p| {
                                                if let Some(s) = p.sections.get_mut(i) {
                                                    s.visible = event_target_checked(&ev);
                                                }
                                            }) />
                                        {t("Show", "দেখান")}
                                    </label>
                                    <label class="mr-2 flex items-center gap-1 text-xs font-semibold">
                                        <input type="checkbox" prop:checked=section.get("demo") != "0"
                                            on:change=move |ev| page.update(|p| {
                                                if let Some(s) = p.sections.get_mut(i) {
                                                    if event_target_checked(&ev) {
                                                        s.data.remove("demo");
                                                    } else {
                                                        s.data.insert("demo".into(), "0".into());
                                                    }
                                                }
                                            }) />
                                        {t("Demo", "ডেমো")}
                                    </label>
                                    <button type="button" class=BTN_GHOST aria-label="Move up"
                                        on:click=move |_| page.update(|p| {
                                            if i > 0 && i < p.sections.len() {
                                                p.sections.swap(i, i - 1);
                                            }
                                        })>"↑"</button>
                                    <button type="button" class=BTN_GHOST aria-label="Move down"
                                        on:click=move |_| page.update(|p| {
                                            if i + 1 < p.sections.len() {
                                                p.sections.swap(i, i + 1);
                                            }
                                        })>"↓"</button>
                                    <ConfirmButton label=Signal::derive(t("Remove", "সরান"))
                                        on_confirm=Callback::new(move |_| page.update(|p| {
                                            if i < p.sections.len() {
                                                p.sections.remove(i);
                                            }
                                        }))/>
                                </span>
                            </div>
                            <div class="mt-3 grid gap-3 sm:grid-cols-2">
                                {fields.iter().map(|field| {
                                    let key = field.key;
                                    if key == "image" {
                                        view! {
                                            <div class="sm:col-span-2">
                                                <span class=LABEL>{move || if bn.get() { field.bn } else { field.en }}</span>
                                                <ImagesField
                                                    images=Signal::derive(move || {
                                                        page.read().sections.get(i)
                                                            .map(|s| s.get("image").to_string())
                                                            .filter(|v| !v.is_empty())
                                                            .into_iter().collect::<Vec<_>>()
                                                    })
                                                    set=Callback::new(move |v: Vec<String>| page.update(|p| {
                                                        if let Some(s) = p.sections.get_mut(i) {
                                                            match v.first() {
                                                                Some(url) => { s.data.insert("image".into(), url.clone()); }
                                                                None => { s.data.remove("image"); }
                                                            }
                                                        }
                                                    }))
                                                    folder="landing"
                                                    max=1/>
                                            </div>
                                        }.into_any()
                                    } else if field.area {
                                        view! {
                                            <div class="sm:col-span-2">
                                                <label class=LABEL>{move || if bn.get() { field.bn } else { field.en }}</label>
                                                <textarea class=INPUT rows="4"
                                                    prop:value=move || page.read().sections.get(i).map(|s| s.get(key).to_string()).unwrap_or_default()
                                                    on:input=move |ev| page.update(|p| {
                                                        if let Some(s) = p.sections.get_mut(i) {
                                                            s.data.insert(key.to_string(), event_target_value(&ev));
                                                        }
                                                    })></textarea>
                                            </div>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <div>
                                                <label class=LABEL>{move || if bn.get() { field.bn } else { field.en }}</label>
                                                <input class=INPUT
                                                    prop:value=move || page.read().sections.get(i).map(|s| s.get(key).to_string()).unwrap_or_default()
                                                    on:input=move |ev| page.update(|p| {
                                                        if let Some(s) = p.sections.get_mut(i) {
                                                            s.data.insert(key.to_string(), event_target_value(&ev));
                                                        }
                                                    })/>
                                            </div>
                                        }.into_any()
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    }
                }).collect_view()}
            </div>
            <div class="flex flex-wrap gap-2">
                <select class=format!("{INPUT} w-64") prop:value=move || add_kind.get()
                    on:change=move |ev| add_kind.set(event_target_value(&ev))>
                    {SECTION_TYPES.iter().map(|(kind, en, b)| view! {
                        <option value=*kind>{move || if bn.get() { *b } else { *en }}</option>
                    }).collect_view()}
                </select>
                <button type="button" class=BTN_SM
                    on:click=move |_| page.update(|p| p.sections.push(LandingSection::new(&add_kind.get_untracked())))>
                    {t("+ Add section", "+ সেকশন যোগ করুন")}
                </button>
            </div>
        </div>
    }
}

#[component]
fn StatsTab(id: String) -> impl IntoView {
    let days = RwSignal::new(30i64);
    let stats = Resource::new(move || (id.clone(), days.get()), |(id, d)| landing_stats(id, d));
    let bn = expect_context::<Lang>().0;
    view! {
        <div class="space-y-4">
            <div class="flex gap-2">
                {[7i64, 30].map(|d| view! {
                    <button
                        class=move || if days.get() == d {
                            "bg-brand px-4 py-2 text-sm font-semibold text-white"
                        } else {
                            "border border-gray-300 bg-white px-4 py-2 text-sm font-semibold hover:border-brand"
                        }
                        on:click=move |_| days.set(d)
                    >
                        {move || if bn.get() { format!("শেষ {d} দিন") } else { format!("Last {d} days") }}
                    </button>
                })}
            </div>
            <Transition fallback=Loading>
                {move || stats.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(s) => {
                        let (views, orders, revenue) = (s.views, s.orders, s.revenue);
                        let conv = s.conversion_pct();
                        let table = |title_en: &'static str, title_bn: &'static str, rows: Vec<crate::model::LandingBreakdown>| view! {
                            <div class=format!("{CARD} overflow-x-auto p-0")>
                                <h3 class="px-4 pt-3 font-bold">{t(title_en, title_bn)}</h3>
                                <table class="min-w-full text-sm">
                                    <thead class="bg-gray-50"><tr>
                                        <th class=TH>{t("Name", "নাম")}</th>
                                        <th class=TH>{t("Views", "ভিউ")}</th>
                                        <th class=TH>{t("Orders", "অর্ডার")}</th>
                                        <th class=TH>{t("Revenue", "আয়")}</th>
                                        <th class=TH>{t("Conversion", "কনভার্সন")}</th>
                                    </tr></thead>
                                    <tbody class="divide-y divide-gray-100">
                                        {rows.is_empty().then(|| view! {
                                            <tr><td colspan="5" class="py-6 text-center text-gray-500">
                                                {t("No data yet", "এখনো তথ্য নেই")}
                                            </td></tr>
                                        })}
                                        {rows.into_iter().map(|b| view! {
                                            <tr class="hover:bg-gray-50">
                                                <td class=TD>
                                                    {if b.key.is_empty() {
                                                        if bn.get() { "(সরাসরি / ক্যাম্পেইন নেই)".to_string() } else { "(direct / no campaign)".to_string() }
                                                    } else {
                                                        b.key.clone()
                                                    }}
                                                </td>
                                                <td class=TD>{b.views}</td>
                                                <td class=TD>{b.orders}</td>
                                                <td class=TD>{tk(b.revenue)}</td>
                                                <td class=TD>{format!("{:.1}%", b.conversion_pct())}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        };
                        view! {
                            <div class="space-y-4">
                                <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                                    <Tile label=Signal::derive(t("Views", "ভিউ")) value=Signal::derive(move || views.to_string())/>
                                    <Tile label=Signal::derive(t("Orders", "অর্ডার")) value=Signal::derive(move || orders.to_string())/>
                                    <Tile label=Signal::derive(t("Revenue", "আয়")) value=Signal::derive(move || tk(revenue))/>
                                    <Tile label=Signal::derive(t("Conversion", "কনভার্সন"))
                                        value=Signal::derive(move || format!("{conv:.1}%"))/>
                                </div>
                                {table("By campaign", "ক্যাম্পেইন অনুযায়ী", s.by_campaign.clone())}
                                {table("By ad", "বিজ্ঞাপন অনুযায়ী", s.by_ad.clone())}
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}
