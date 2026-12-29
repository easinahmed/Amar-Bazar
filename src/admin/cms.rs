use super::*;
use crate::api::cms::*;
use crate::content::{section_schema, SectionContent, SLIDE_BGS};
use crate::model::{HeroSlide, SitePage};
use std::collections::BTreeMap;

type PagesResource = Resource<Result<Vec<SitePage>, ServerFnError>>;

/// CMS: schema pages (global/home/shop) with EN/BN section editors, hero slide
/// editor, and the info-pages editor. Defaults live in code; saving writes an
/// override document, resetting deletes it.
#[component]
pub fn Cms() -> impl IntoView {
    let list = Resource::new(|| (), |_| cms_list());
    let pages: PagesResource = Resource::new(|| (), |_| site_pages_list());
    let query = RwSignal::new(String::new());
    let sel_page = RwSignal::new(None::<String>);
    let sel_section = RwSignal::new(None::<String>);
    let back_to_pages = Callback::new(move |_| {
        sel_page.set(None);
        sel_section.set(None);
        list.refetch();
        pages.refetch();
    });

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("CMS", "সিএমএস")}</h1>
                <p class="text-sm text-gray-500">
                    {t("Storefront text, hero slides and info pages. The shop shows the Bangla value (English when Bangla is blank).",
                       "স্টোরের লেখা, হিরো স্লাইড ও তথ্য পেজ। শপে বাংলা মান দেখায় (বাংলা খালি থাকলে ইংরেজি)।")}
                </p>
            </div>
            {move || match (sel_page.get(), sel_section.get()) {
                (Some(page), Some(section)) => view! {
                    <SectionEditor
                        page=page
                        section=section
                        back=Callback::new(move |_| sel_section.set(None))
                        on_saved=Callback::new(move |_| list.refetch())
                    />
                }.into_any(),
                (Some(page), None) if page == "info" => view! {
                    <InfoPages pages=pages back=back_to_pages/>
                }.into_any(),
                (Some(page), None) => view! {
                    <SectionCards
                        list=list
                        page=page
                        back=back_to_pages
                        open=Callback::new(move |section: String| sel_section.set(Some(section)))
                    />
                }.into_any(),
                _ => view! {
                    <div class="space-y-4">
                        <input
                            class=format!("{INPUT} max-w-sm")
                            type="search"
                            placeholder=t("Search pages and sections…", "পেজ ও সেকশন খুঁজুন…")
                            bind:value=query
                        />
                        <Transition fallback=Loading>
                            {move || list.get().map(|r| match r {
                                Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                                Ok(infos) => {
                                    let q = query.get().trim().to_lowercase();
                                    let matches = |text: &str| q.is_empty() || text.to_lowercase().contains(&q);
                                    let cards: Vec<_> = infos.into_iter()
                                        .filter(|p| matches(&p.title_en) || matches(&p.title_bn)
                                            || p.sections.iter().any(|s| matches(&s.title_en) || matches(&s.title_bn)))
                                        .collect();
                                    let info_count = pages.get().and_then(Result::ok).map(|v| v.len()).unwrap_or(0);
                                    let show_info = matches("info pages") || matches("তথ্য পেজ");
                                    view! {
                                        <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                                            {cards.into_iter().map(|p| {
                                                let key = p.key.clone();
                                                view! {
                                                    <button class=format!("{CARD} text-left hover:ring-brand") on:click=move |_| sel_page.set(Some(key.clone()))>
                                                        <span class="block text-lg font-bold">{move || if is_bn() { p.title_bn.clone() } else { p.title_en.clone() }}</span>
                                                        <span class="mt-1 block text-sm text-gray-500">
                                                            {p.section_count}" "{t("sections", "সেকশন")}
                                                            {(p.customized_count > 0).then(|| view! {
                                                                <span class="ml-2 bg-brand/10 px-1.5 py-0.5 text-xs font-semibold text-brand">
                                                                    {p.customized_count}" "{t("edited", "সম্পাদিত")}
                                                                </span>
                                                            })}
                                                        </span>
                                                    </button>
                                                }
                                            }).collect_view()}
                                            {show_info.then(|| view! {
                                                <button class=format!("{CARD} text-left hover:ring-brand") on:click=move |_| sel_page.set(Some("info".into()))>
                                                    <span class="block text-lg font-bold">{t("Info Pages", "তথ্য পেজ")}</span>
                                                    <span class="mt-1 block text-sm text-gray-500">
                                                        {info_count}" "{t("pages (about, faq, privacy…)", "পেজ (about, faq, privacy…)")}
                                                    </span>
                                                </button>
                                            })}
                                        </div>
                                    }.into_any()
                                }
                            })}
                        </Transition>
                    </div>
                }.into_any(),
            }}
        </div>
    }
}

#[component]
fn SectionCards(
    list: Resource<Result<Vec<crate::content::CmsPageInfo>, ServerFnError>>,
    page: String,
    back: Callback<()>,
    open: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="space-y-4">
            <button class=BTN_GHOST on:click=move |_| back.run(())>{t("← All pages", "← সব পেজ")}</button>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(infos) => {
                        let Some(info) = infos.into_iter().find(|p| p.key == page) else {
                            return view! { <p class="text-gray-500">"—"</p> }.into_any();
                        };
                        view! {
                            <div class="space-y-3">
                                <h2 class="text-xl font-bold">{move || if is_bn() { info.title_bn.clone() } else { info.title_en.clone() }}</h2>
                                <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                                    {info.sections.into_iter().map(|s| {
                                        let key = s.key.clone();
                                        view! {
                                            <button class=format!("{CARD} text-left hover:ring-brand") on:click=move |_| open.run(key.clone())>
                                                <span class="block font-bold">{move || if is_bn() { s.title_bn.clone() } else { s.title_en.clone() }}</span>
                                                <span class="mt-1 block text-xs text-gray-500">
                                                    {if s.customized {
                                                        format!("{} {} · {}", if is_bn() { "সম্পাদিত" } else { "Edited" }, s.updated_by, date_time(s.updated_at))
                                                    } else if is_bn() {
                                                        "ডিফল্ট লেখা চলছে".to_string()
                                                    } else {
                                                        "Showing defaults".to_string()
                                                    }}
                                                </span>
                                            </button>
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

#[component]
fn SectionEditor(page: String, section: String, back: Callback<()>, on_saved: Callback<()>) -> impl IntoView {
    let version = RwSignal::new(0u32);
    let (page_src, section_src) = (page.clone(), section.clone());
    let res = Resource::new(
        move || (page_src.clone(), section_src.clone(), version.get()),
        |(p, s, _)| cms_get_section(p, s),
    );
    let page_stored = StoredValue::new(page);
    let section_stored = StoredValue::new(section);
    view! {
        <Transition fallback=Loading>
            {move || res.get().map(|r| match r {
                Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                Ok(initial) => view! {
                    <SectionForm
                        page=page_stored.get_value()
                        section=section_stored.get_value()
                        initial=initial
                        back=back
                        on_saved=on_saved
                        reload=Callback::new(move |_| version.update(|v| *v += 1))
                    />
                }.into_any(),
            })}
        </Transition>
    }
}

#[component]
fn SectionForm(
    page: String,
    section: String,
    initial: SectionContent,
    back: Callback<()>,
    on_saved: Callback<()>,
    reload: Callback<()>,
) -> impl IntoView {
    let schema = section_schema(&page, &section).expect("schema section");
    let fields = RwSignal::new(initial.fields.clone());
    // Each slide gets its own signal so typing never rebuilds the list (focus).
    let next_id = RwSignal::new(initial.slides.len() as u64);
    let slides = RwSignal::new(
        initial.slides.iter().cloned().enumerate().map(|(i, s)| (i as u64, RwSignal::new(s))).collect::<Vec<_>>(),
    );
    let initial_fields = StoredValue::new(initial.fields.clone());
    let initial_slides = StoredValue::new(initial.slides.clone());
    let customized = initial.customized;
    let error = RwSignal::new(String::new());
    let saved = RwSignal::new(false);

    let collect_slides = move || slides.read().iter().map(|(_, s)| s.get()).collect::<Vec<HeroSlide>>();
    let dirty = move || fields.get() != initial_fields.get_value() || collect_slides() != initial_slides.get_value();

    let page_save = StoredValue::new(page.clone());
    let section_save = StoredValue::new(section.clone());
    let save = Action::new(|(p, s, f, sl): &(String, String, BTreeMap<String, String>, Vec<HeroSlide>)| {
        cms_save_section(p.clone(), s.clone(), f.clone(), sl.clone())
    });
    Effect::new(move |_| match save.value().get() {
        Some(Ok(())) => {
            saved.set(true);
            error.set(String::new());
            initial_fields.set_value(fields.get_untracked());
            initial_slides.set_value(collect_slides());
            on_saved.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let reset = Action::new(|(p, s): &(String, String)| cms_reset_section(p.clone(), s.clone()));
    Effect::new(move |_| match reset.value().get() {
        Some(Ok(())) => {
            on_saved.run(());
            reload.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let set_field = move |key: String, value: String| {
        saved.set(false);
        fields.update(|f| {
            f.insert(key, value);
        });
    };

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                {move || if dirty() {
                    view! {
                        <ConfirmButton
                            label=Signal::derive(t("← Back (unsaved changes)", "← ফিরুন (সেভ হয়নি)"))
                            cls="border border-gray-300 bg-white px-3 py-1.5 text-xs font-semibold text-red-600 hover:border-red-400"
                            on_confirm=back
                        />
                    }.into_any()
                } else {
                    view! {
                        <button class=BTN_GHOST on:click=move |_| back.run(())>{t("← Sections", "← সেকশন")}</button>
                    }.into_any()
                }}
                <h2 class="text-xl font-bold">{move || if is_bn() { schema.title_bn } else { schema.title_en }}</h2>
                <Show when=move || dirty()>
                    <span class="bg-amber-100 px-2 py-0.5 text-xs font-semibold text-amber-800">{t("Unsaved changes", "সেভ হয়নি")}</span>
                </Show>
                <Show when=move || saved.get() && !dirty()>
                    <span class="bg-green-100 px-2 py-0.5 text-xs font-semibold text-green-800">{t("Saved", "সেভ হয়েছে")}</span>
                </Show>
                <div class="ml-auto flex items-center gap-2">
                    {customized.then(|| view! {
                        <ConfirmButton
                            label=Signal::derive(t("Reset to defaults", "ডিফল্টে ফেরত"))
                            on_confirm=Callback::new(move |_| {
                                reset.dispatch((page_save.get_value(), section_save.get_value()));
                            })
                        />
                    })}
                    <button
                        class=BTN_SM
                        disabled=move || save.pending().get()
                        on:click=move |_| {
                            error.set(String::new());
                            save.dispatch((page_save.get_value(), section_save.get_value(), fields.get(), collect_slides()));
                        }
                    >
                        {t("Save", "সেভ করুন")}
                    </button>
                </div>
            </div>
            <ErrorLine msg=error/>

            {schema.hero.then(|| view! {
                <div class=format!("{CARD} space-y-3")>
                    <div class="flex items-center gap-3">
                        <h3 class="font-bold">{t("Hero slides", "হিরো স্লাইড")}</h3>
                        <button
                            class=format!("{BTN_GHOST} ml-auto")
                            on:click=move |_| {
                                saved.set(false);
                                let id = next_id.get_untracked();
                                next_id.set(id + 1);
                                slides.update(|v| v.push((id, RwSignal::new(HeroSlide {
                                    link: "/category/all".into(),
                                    bg: SLIDE_BGS[0].into(),
                                    ..Default::default()
                                }))));
                            }
                        >
                            {t("+ Add slide", "+ স্লাইড যোগ করুন")}
                        </button>
                    </div>
                    <For each={move || slides.get()} key=|(id, _)| *id let:item>
                        <SlideEditor
                            slide=item.1
                            id=item.0
                            slides=slides
                            touched=Callback::new(move |_| saved.set(false))
                        />
                    </For>
                    <Show when=move || slides.read().is_empty()>
                        <p class="text-sm text-gray-500">{t("No slides — the default slides will show.", "কোনো স্লাইড নেই — ডিফল্ট স্লাইড দেখাবে।")}</p>
                    </Show>
                </div>
            })}

            <div class=format!("{CARD} space-y-4")>
                {schema.fields.iter().map(|field| {
                    let label_en = field.label_en;
                    let label_bn = field.label_bn;
                    if field.kind == "image" {
                        let key = format!("{}_en", field.key);
                        let key_bn = format!("{}_bn", field.key);
                        let key_read = key.clone();
                        let key_set = key.clone();
                        let key_bn_set = key_bn.clone();
                        return view! {
                            <div>
                                <label class=LABEL>{move || if is_bn() { label_bn } else { label_en }}</label>
                                <ImagesField
                                    images=Signal::derive(move || {
                                        let v = fields.read().get(&key_read).cloned().unwrap_or_default();
                                        if v.is_empty() { vec![] } else { vec![v] }
                                    })
                                    set=Callback::new(move |v: Vec<String>| {
                                        let url = v.into_iter().next().unwrap_or_default();
                                        set_field(key_set.clone(), url.clone());
                                        set_field(key_bn_set.clone(), url);
                                    })
                                    folder="cms"
                                    max=1
                                />
                            </div>
                        }.into_any();
                    }
                    let inputs = ["_en", "_bn"].map(|suffix| {
                        let key = format!("{}{suffix}", field.key);
                        let key_read = key.clone();
                        let lang_label = if suffix == "_en" { "EN" } else { "বাংলা" };
                        view! {
                            <div>
                                <label class=LABEL>{lang_label}</label>
                                {if field.kind == "textarea" {
                                    view! {
                                        <textarea
                                            class=INPUT
                                            rows="3"
                                            prop:value=move || fields.read().get(&key_read).cloned().unwrap_or_default()
                                            on:input=move |ev| set_field(key.clone(), event_target_value(&ev))
                                        ></textarea>
                                    }.into_any()
                                } else {
                                    view! {
                                        <input
                                            class=INPUT
                                            prop:value=move || fields.read().get(&key_read).cloned().unwrap_or_default()
                                            on:input=move |ev| set_field(key.clone(), event_target_value(&ev))
                                        />
                                    }.into_any()
                                }}
                            </div>
                        }
                    });
                    view! {
                        <div>
                            <p class="mb-1 text-sm font-semibold">{move || if is_bn() { label_bn } else { label_en }}</p>
                            <div class="grid gap-3 sm:grid-cols-2">{inputs}</div>
                        </div>
                    }.into_any()
                }).collect_view()}
            </div>
        </div>
    }
}

#[component]
fn SlideEditor(
    slide: RwSignal<HeroSlide>,
    id: u64,
    slides: RwSignal<Vec<(u64, RwSignal<HeroSlide>)>>,
    touched: Callback<()>,
) -> impl IntoView {
    let text = move |label: &'static str, get: fn(&HeroSlide) -> String, set: fn(&mut HeroSlide, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <input
                class=INPUT
                prop:value=move || get(&slide.read())
                on:input=move |ev| {
                    touched.run(());
                    slide.update(|s| set(s, event_target_value(&ev)));
                }
            />
        </div>
    };
    let move_by = move |delta: isize| {
        touched.run(());
        slides.update(|v| {
            if let Some(i) = v.iter().position(|(x, _)| *x == id) {
                let j = i as isize + delta;
                if j >= 0 && (j as usize) < v.len() {
                    v.swap(i, j as usize);
                }
            }
        });
    };
    view! {
        <div class="space-y-3 border border-gray-200 p-3">
            <div class="flex items-center gap-2">
                <span class="text-sm font-semibold">{move || {
                    let title = slide.read().title().to_string();
                    if title.is_empty() { "—".to_string() } else { title }
                }}</span>
                <div class="ml-auto flex gap-1">
                    <button class=BTN_GHOST aria-label="Move up" on:click=move |_| move_by(-1)>"↑"</button>
                    <button class=BTN_GHOST aria-label="Move down" on:click=move |_| move_by(1)>"↓"</button>
                    <ConfirmButton
                        label=Signal::derive(t("Remove", "বাদ দিন"))
                        on_confirm=Callback::new(move |_| {
                            touched.run(());
                            slides.update(|v| v.retain(|(x, _)| *x != id));
                        })
                    />
                </div>
            </div>
            <div class="grid gap-3 sm:grid-cols-2">
                {text("Title (EN)", |s| s.title_en.clone(), |s, v| s.title_en = v)}
                {text("শিরোনাম (বাংলা)", |s| s.title_bn.clone(), |s, v| s.title_bn = v)}
                {text("Subtitle (EN)", |s| s.subtitle_en.clone(), |s, v| s.subtitle_en = v)}
                {text("উপশিরোনাম (বাংলা)", |s| s.subtitle_bn.clone(), |s, v| s.subtitle_bn = v)}
                {text("Link", |s| s.link.clone(), |s, v| s.link = v)}
                {text("Big word", |s| s.word.clone(), |s, v| s.word = v)}
                <div>
                    <label class=LABEL>{t("Background", "পটভূমি")}</label>
                    <select
                        class=INPUT
                        prop:value=move || slide.read().bg.clone()
                        on:change=move |ev| {
                            touched.run(());
                            slide.update(|s| s.bg = event_target_value(&ev));
                        }
                    >
                        {SLIDE_BGS.iter().map(|bg| view! { <option value=*bg>{*bg}</option> }).collect_view()}
                    </select>
                </div>
                <div>
                    <label class=LABEL>{t("Image (optional, covers background)", "ছবি (ঐচ্ছিক)")}</label>
                    <ImagesField
                        images=Signal::derive(move || {
                            let v = slide.read().image.clone();
                            if v.is_empty() { vec![] } else { vec![v] }
                        })
                        set=Callback::new(move |v: Vec<String>| {
                            touched.run(());
                            slide.update(|s| s.image = v.into_iter().next().unwrap_or_default());
                        })
                        folder="heroes"
                        max=1
                    />
                </div>
            </div>
        </div>
    }
}

// ---------- info pages ----------

#[component]
fn InfoPages(pages: PagesResource, back: Callback<()>) -> impl IntoView {
    let editing = RwSignal::new(None::<SitePage>);
    let error = RwSignal::new(String::new());
    let save = Action::new(|p: &SitePage| site_page_save(p.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            editing.set(None);
            pages.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let del = Action::new(|id: &String| site_page_delete(id.clone()));
    let toggle = Action::new(|(id, on): &(String, bool)| site_page_set_published(id.clone(), *on));
    Effect::new(move |_| match del.value().get().or_else(|| toggle.value().get()) {
        Some(Ok(_)) => pages.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <button class=BTN_GHOST on:click=move |_| back.run(())>{t("← All pages", "← সব পেজ")}</button>
                <h2 class="text-xl font-bold">{t("Info Pages", "তথ্য পেজ")}</h2>
                <a class="text-sm font-semibold text-brand hover:underline" href="/contact" target="_blank">
                    {t("Contact page ↗ (separate)", "যোগাযোগ পেজ ↗ (আলাদা)")}
                </a>
                <button
                    class=format!("{BTN_SM} ml-auto")
                    on:click=move |_| {
                        error.set(String::new());
                        editing.set(Some(SitePage::default()));
                    }
                >
                    {t("+ Add page", "+ নতুন পেজ")}
                </button>
            </div>
            <ErrorLine msg=error/>
            <For
                each={move || editing.get().into_iter().collect::<Vec<_>>()}
                key=|p| if p.id.is_empty() { "new".to_string() } else { p.id.clone() }
                let:p
            >
                <InfoPageForm
                    p=p
                    save=Callback::new(move |p| {
                        error.set(String::new());
                        save.dispatch(p);
                    })
                    cancel=Callback::new(move |_| editing.set(None))
                />
            </For>
            <Transition fallback=Loading>
                {move || pages.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) => view! {
                        <div class=format!("{CARD} overflow-x-auto p-0")>
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("Page", "পেজ")}</th>
                                    <th class=TH>{t("Address", "ঠিকানা")}</th>
                                    <th class=TH>{t("Published", "প্রকাশিত")}</th>
                                    <th class=TH>{t("Updated", "হালনাগাদ")}</th>
                                    <th class=TH></th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {items.is_empty().then(|| view! {
                                        <tr><td colspan="5" class="py-10 text-center text-gray-500">{t("No pages yet", "এখনো কোনো পেজ নেই")}</td></tr>
                                    })}
                                    {items.into_iter().map(|p| {
                                        let edit = p.clone();
                                        let (id, id2) = (p.id.clone(), p.id.clone());
                                        view! {
                                            <tr class="hover:bg-gray-50">
                                                <td class=format!("{TD} font-medium")>{p.title().to_string()}</td>
                                                <td class=TD>"/"{p.slug.clone()}</td>
                                                <td class=TD>
                                                    <input
                                                        type="checkbox"
                                                        aria-label="Published"
                                                        prop:checked=p.published
                                                        on:change=move |ev| { toggle.dispatch((id.clone(), event_target_checked(&ev))); }
                                                    />
                                                </td>
                                                <td class=TD>{date_time(p.updated_at)}</td>
                                                <td class=format!("{TD} whitespace-nowrap")>
                                                    <a class="mr-2 text-xs font-semibold text-gray-600 hover:text-brand" target="_blank" href=format!("/{}", p.slug)>
                                                        {t("View ↗", "দেখুন ↗")}
                                                    </a>
                                                    <button class="mr-2 text-xs font-semibold text-brand" on:click=move |_| {
                                                        error.set(String::new());
                                                        editing.set(Some(edit.clone()));
                                                    }>
                                                        {t("Edit", "এডিট")}
                                                    </button>
                                                    <ConfirmButton
                                                        label=Signal::derive(t("Delete", "মুছুন"))
                                                        on_confirm=Callback::new(move |_| { del.dispatch(id2.clone()); })
                                                    />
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
fn InfoPageForm(p: SitePage, save: Callback<SitePage>, cancel: Callback<()>) -> impl IntoView {
    let is_new = p.id.is_empty();
    let page = RwSignal::new(p);
    let text = move |label: &'static str, get: fn(&SitePage) -> String, set: fn(&mut SitePage, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <input class=INPUT prop:value=move || get(&page.read()) on:input=move |ev| page.update(|p| set(p, event_target_value(&ev)))/>
        </div>
    };
    let area = move |label: &'static str, get: fn(&SitePage) -> String, set: fn(&mut SitePage, String)| view! {
        <div>
            <label class=LABEL>{label}</label>
            <textarea class=INPUT rows="10" prop:value=move || get(&page.read()) on:input=move |ev| page.update(|p| set(p, event_target_value(&ev)))></textarea>
        </div>
    };
    view! {
        <form
            class=format!("{CARD} space-y-4 border-2 border-brand")
            on:submit=move |ev| {
                ev.prevent_default();
                save.run(page.get());
            }
        >
            <div class="grid gap-3 sm:grid-cols-2">
                <div>
                    <label class=LABEL>{t("Address (slug)", "ঠিকানা (স্লাগ)")}</label>
                    <input
                        class=INPUT
                        disabled=!is_new
                        placeholder="about"
                        prop:value=move || page.read().slug.clone()
                        on:input=move |ev| page.update(|p| p.slug = event_target_value(&ev))
                    />
                    {(!is_new).then(|| view! {
                        <p class="mt-1 text-xs text-gray-500">{t("Address is fixed so footer links keep working.", "ফুটারের লিংক ঠিক রাখতে ঠিকানা বদলানো যায় না।")}</p>
                    })}
                </div>
                <label class="flex items-end gap-2 pb-2 text-sm font-semibold">
                    <input
                        type="checkbox"
                        prop:checked=move || page.read().published
                        on:change=move |ev| page.update(|p| p.published = event_target_checked(&ev))
                    />
                    {t("Published", "প্রকাশিত")}
                </label>
                {text("Title (EN)", |p| p.title_en.clone(), |p, v| p.title_en = v)}
                {text("শিরোনাম (বাংলা)", |p| p.title_bn.clone(), |p, v| p.title_bn = v)}
            </div>
            <div class="grid gap-3 lg:grid-cols-2">
                {area("Body (EN)", |p| p.body_en.clone(), |p, v| p.body_en = v)}
                {area("বিবরণ (বাংলা)", |p| p.body_bn.clone(), |p, v| p.body_bn = v)}
            </div>
            <p class="text-xs text-gray-500">
                {t("Formatting: ## heading, - bullet, **bold**, [text](/faq). The shop shows the Bangla body.",
                   "ফরম্যাট: ## শিরোনাম, - বুলেট, **বোল্ড**, [লেখা](/faq)। শপে বাংলা বিবরণ দেখায়।")}
            </p>
            <div class="flex gap-2">
                <button type="submit" class=BTN_SM>{t("Save page", "পেজ সেভ করুন")}</button>
                <button type="button" class=BTN_GHOST on:click=move |_| cancel.run(())>{t("Cancel", "বাতিল")}</button>
            </div>
        </form>
    }
}
