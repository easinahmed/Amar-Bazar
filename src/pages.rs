use crate::app::use_cart;
use crate::content::use_content;
use crate::data::*;
use crate::ui::*;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use std::time::Duration;

#[component]
fn Hero() -> impl IntoView {
    let content = use_content();
    let idx = RwSignal::new(0usize);
    // Effects run only in the browser, so the timer never starts during SSR.
    Effect::new(move |_| {
        set_interval(
            move || {
                let n = content.slides().len().max(1);
                idx.update(|i| *i = (*i + 1) % n);
            },
            Duration::from_secs(5),
        );
    });
    view! {
        <section class="mx-auto grid max-w-7xl gap-5 px-4 pt-5 md:grid-cols-[2fr_1fr]">
            <div class="relative aspect-[5/2] overflow-hidden">
                {move || {
                    let slides = content.slides();
                    let shop_now = content.get("home.hero.shop_now");
                    slides.iter().enumerate().map(|(i, slide)| {
                        let slide = slide.clone();
                        let shop_now = shop_now.clone();
                        view! {
                            <a
                                href=slide.link.clone()
                                class=move || format!(
                                    "absolute inset-0 flex items-center justify-between gap-4 px-6 md:px-14 transition-opacity duration-700 {} {}",
                                    slide.bg,
                                    if idx.get() == i { "opacity-100" } else { "opacity-0 pointer-events-none" }
                                )
                            >
                                {(!slide.image.is_empty()).then(|| view! {
                                    <img src=slide.image.clone() alt="" class="absolute inset-0 h-full w-full object-cover"/>
                                })}
                                <div class="relative">
                                    <p class="text-2xl font-bold text-amber-900 md:text-5xl">{slide.title().to_string()}</p>
                                    <p class="mt-2 text-lg font-semibold text-red-700 md:mt-4 md:text-3xl">{slide.subtitle().to_string()}</p>
                                    <span class=format!("{BTN} mt-4 md:mt-6")>{shop_now}</span>
                                </div>
                                <span class="relative hidden text-6xl font-bold text-brand/40 md:block md:text-8xl">{slide.word.clone()}</span>
                            </a>
                        }
                    }).collect_view()
                }}
                <div class="absolute bottom-4 left-6 flex gap-2">
                    {move || (0..content.slides().len()).map(|i| view! {
                        <button
                            aria-label=format!("Slide {}", i + 1)
                            on:click=move |_| idx.set(i)
                            class=move || if idx.get() == i { "h-2.5 w-2.5 bg-brand" } else { "h-2.5 w-2.5 bg-white" }
                        ></button>
                    }).collect_view()}
                </div>
            </div>
            <a href=move || content.get("home.hero.side_link") class="flex flex-col items-center justify-center bg-forest p-6 text-center text-white">
                <p class="text-2xl font-bold md:text-3xl">{move || content.get("home.hero.side_title")}</p>
                <p class="mt-1 text-lg">{move || content.get("home.hero.side_sub")}</p>
                <span class="mt-3 bg-emerald-500 px-4 py-1.5 font-semibold">{move || content.get("home.hero.side_cta")}</span>
            </a>
        </section>
    }
}

#[component]
fn FeaturedCategories(title: String) -> impl IntoView {
    let catalog = use_catalog();
    view! {
        <section class="mx-auto max-w-7xl px-4 py-8">
            <h2 class="mb-6 text-center text-2xl font-semibold">{title}</h2>
            <Carousel>
                {catalog.cats().into_iter().map(|c| view! {
                    <a href=format!("/category/{}", c.slug) class="group w-28 shrink-0 snap-start text-center md:w-36">
                        <div class="grid aspect-square place-items-center overflow-hidden bg-white text-5xl shadow-sm transition group-hover:-translate-y-1 group-hover:shadow-md md:text-6xl">
                            {if c.image.is_empty() {
                                view! { <span class="font-bold text-brand/60">{placeholder_letter(&c.name)}</span> }.into_any()
                            } else {
                                view! { <img src=c.image.clone() alt="" class="h-full w-full object-cover"/> }.into_any()
                            }}
                        </div>
                        <p class="mt-3 font-medium group-hover:text-brand">{c.name.clone()}</p>
                    </a>
                }).collect_view()}
            </Carousel>
        </section>
    }
}

/// Home combo row: real combos from the combos collection; while none exist yet it
/// falls back to products flagged combo_deal (the old behaviour).
#[component]
fn ComboDeals(title: String, combos: Vec<Combo>, fallback: Vec<Product>) -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    view! {
        <section class="mx-auto max-w-7xl px-4 py-6">
            <div class=" bg-orange-50 p-5 md:p-10">
                <div class="mb-6 flex items-center justify-between">
                    <h2 class="flex items-center gap-3 text-xl font-bold md:text-2xl">
                        <span class="grid w-9 h-9 place-items-center bg-brand text-white"><Icon d=ic::GIFT cls="w-5 h-5"/></span>
                        {title}
                    </h2>
                    <a href="/category/combo" class=BTN>{content.get("shop.labels.view_all_combos")}</a>
                </div>
                <div class="grid grid-cols-2 gap-4 md:grid-cols-4">
                    {if combos.is_empty() {
                        fallback.into_iter().take(4).map(|p| {
                            let pct = format!("Save {}%", p.save_pct());
                            let (id, slug) = (p.id.clone(), p.slug.clone());
                            let (out, has_variants) = (p.stock <= 0, !p.variants.is_empty());
                            view! {
                                <div class="group relative bg-white p-2">
                                    {(p.save_pct() > 0).then(|| view! { <span class="absolute left-2 top-2 z-10 bg-green-600 px-1.5 py-0.5 text-[11px] font-semibold text-white">{pct}</span> })}
                                    <span class="absolute right-2 top-2 z-10 bg-brand px-1.5 py-0.5 text-[11px] font-semibold text-white">{content.get("shop.labels.combo_offer")}</span>
                                    <a href=format!("/products/{}", p.slug)><ProductImg p=p.clone() badge=false/></a>
                                    <p class="mt-2 px-1 font-medium">{p.name.clone()}</p>
                                    <div class="px-1"><Price p=p.clone()/></div>
                                    <button class=format!("{BTN} mt-3 w-full disabled:opacity-50") disabled=out
                                        on:click=move |_| if has_variants { let _ = window().location().set_href(&format!("/products/{slug}")); } else { cart.add(&id, 1) }>
                                        {if out { content.get("shop.labels.out_of_stock") } else { content.get("shop.labels.add_to_cart") }}
                                    </button>
                                </div>
                            }.into_any()
                        }).collect_view().into_any()
                    } else {
                        combos.into_iter().take(4).map(|c| {
                            let pct = format!("Save {}%", c.save_pct());
                            let key = format!("combo:{}", c.id);
                            let out = c.stock <= 0;
                            view! {
                                <div class="group relative bg-white p-2">
                                    {(c.save_pct() > 0).then(|| view! { <span class="absolute left-2 top-2 z-10 bg-green-600 px-1.5 py-0.5 text-[11px] font-semibold text-white">{pct}</span> })}
                                    <span class="absolute right-2 top-2 z-10 bg-brand px-1.5 py-0.5 text-[11px] font-semibold text-white">{content.get("shop.labels.combo_offer")}</span>
                                    <a href=format!("/combo/{}", c.slug)>
                                        <div class="relative grid aspect-square w-full place-items-center overflow-hidden bg-rose-50">
                                            {match c.image() {
                                                Some(u) => view! { <img src=u.to_string() alt=c.name.clone() loading="lazy" class="h-full w-full object-cover"/> }.into_any(),
                                                None => view! { <span class="text-7xl font-bold text-brand/60">{placeholder_letter(&c.name)}</span> }.into_any(),
                                            }}
                                        </div>
                                    </a>
                                    <a href=format!("/combo/{}", c.slug) class="mt-2 block px-1 font-medium hover:text-brand">{c.name.clone()}</a>
                                    <p class="px-1 text-xs text-gray-500">{c.items.len()}" items together"</p>
                                    <div class="flex items-baseline gap-2 px-1 font-bold">
                                        <span class="text-brand">{tk(c.price)}</span>
                                        {(c.separately_price > c.price).then(|| view! { <del class="text-sm text-gray-400">{tk(c.separately_price)}</del> })}
                                    </div>
                                    <button class=format!("{BTN} mt-3 w-full disabled:opacity-50") disabled=out on:click=move |_| cart.add(&key, 1)>
                                        {if out { content.get("shop.labels.out_of_stock") } else { content.get("shop.labels.add_to_cart") }}
                                    </button>
                                </div>
                            }.into_any()
                        }).collect_view().into_any()
                    }}
                </div>
            </div>
        </section>
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let catalog = use_catalog();
    let content = use_content();
    view! {
        <leptos_meta::Title text=move || content.get("global.seo.title")/>
        <leptos_meta::Meta name="description" content=move || content.get("global.seo.description")/>
        <Hero/>
        {move || {
            let all = catalog.products();
            // Server-resolved sections; if that call fails, rebuild the original
            // layout from the code defaults so the home page never goes blank.
            let resolved = match catalog.sections() {
                Some(Ok(list)) => list,
                Some(Err(_)) => crate::content::default_homepage_sections()
                    .into_iter()
                    .filter(|s| s.enabled)
                    .map(|s| crate::model::ResolvedSection {
                        key: s.key.clone(),
                        title: s.title().to_string(),
                        kind: s.kind.clone(),
                        layout: s.layout.clone(),
                        href: s.href(),
                        product_ids: crate::content::resolve_section_ids(&s, &all),
                        curated: false,
                    })
                    .collect(),
                None => vec![],
            };
            resolved.into_iter().map(|sec| {
                let items: Vec<Product> = sec
                    .product_ids
                    .iter()
                    .filter_map(|id| all.iter().find(|p| &p.id == id).cloned())
                    .collect();
                match sec.kind.as_str() {
                    "categories" => view! { <FeaturedCategories title=sec.title.clone()/> }.into_any(),
                    "brands" => view! {
                        <section class="mx-auto max-w-7xl px-4 py-6">
                            <SectionHead title=sec.title.clone()/>
                            <div class="grid grid-cols-2 gap-4 md:grid-cols-4">
                                {catalog.brands().into_iter().take(8).map(|b| view! {
                                    <a href=format!("/search?q={}", encode(&b.name)) class="flex h-28 items-center justify-center gap-3 border border-gray-200 bg-white text-xl font-bold text-forest hover:border-brand">
                                        {if b.image.is_empty() { b.name.clone().into_any() } else { view! { <img src=b.image.clone() alt=b.name.clone() class="max-h-20 object-contain"/> }.into_any() }}
                                    </a>
                                }).collect_view()}
                            </div>
                        </section>
                    }.into_any(),
                    "combos" if !sec.curated => view! {
                        <ComboDeals title=sec.title.clone() combos=catalog.combos() fallback=by_category(&all, "combo")/>
                    }.into_any(),
                    _ if items.is_empty() => view! { <span class="hidden"></span> }.into_any(),
                    _ if sec.layout == "big" => view! {
                        <section class="mx-auto max-w-7xl px-4 py-6">
                            <SectionHead title=sec.title.clone() href=sec.href.clone()/>
                            <div class="grid gap-5 md:grid-cols-2">
                                {items.into_iter().take(4).map(|p| view! { <BigCard p/> }).collect_view()}
                            </div>
                        </section>
                    }.into_any(),
                    _ if sec.layout == "grid" => view! {
                        <section class="mx-auto max-w-7xl px-4 py-6">
                            <SectionHead title=sec.title.clone() href=sec.href.clone()/>
                            <ProductGrid items/>
                        </section>
                    }.into_any(),
                    _ => view! { <ProductRow title=sec.title.clone() href=sec.href.clone() items/> }.into_any(),
                }
            }).collect_view()
        }}
    }
}

#[component]
fn ProductGrid(items: Vec<Product>) -> impl IntoView {
    view! {
        <div class="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-5">
            {items.into_iter().map(|p| view! { <ProductCard p/> }).collect_view()}
        </div>
    }
}

#[component]
fn Breadcrumb(label: String) -> impl IntoView {
    view! {
        <nav class="mx-auto max-w-7xl px-4 py-3 text-sm text-gray-500">
            <a href="/" class="hover:text-brand">"Home"</a>" › "<span class="text-ink">{label}</span>
        </nav>
    }
}

#[component]
pub fn ProductPage() -> impl IntoView {
    let params = use_params_map();
    let catalog = use_catalog();
    move || {
        let slug = params.read().get("slug").unwrap_or_default();
        let all = catalog.products();
        match all.iter().find(|p| p.slug == slug).cloned() {
            None => view! { <NotFound/> }.into_any(),
            Some(p) => view! { <ProductDetail p related=related(&all, &all.iter().find(|x| x.slug == slug).cloned().unwrap_or_default())/> }.into_any(),
        }
    }
}

#[component]
fn ProductDetail(p: Product, related: Vec<Product>) -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    let navigate = use_navigate();
    let qty = RwSignal::new(1u32);
    let pics: Vec<String> = p.images.clone();
    let n = pics.len().max(1);
    let thumb = RwSignal::new(0usize);
    let tab = RwSignal::new(0u8);
    // Chosen value per option; a variant is picked once every option has one.
    let chosen = RwSignal::new(std::collections::BTreeMap::<String, String>::new());
    let pv = StoredValue::new(p.clone());
    let variant = Memo::new(move |_| {
        // Read the signal first: reading it while the StoredValue is borrowed deadlocks on the server.
        let c = chosen.get();
        pv.with_value(|p| p.variants.iter().find(|v| v.is_active && v.attrs == c).cloned())
    });
    let needs_choice = !p.variants.is_empty();
    let error = RwSignal::new(String::new());
    let add = move || -> bool {
        let id = pv.with_value(|p| p.id.clone());
        if needs_choice {
            match variant.get_untracked() {
                Some(v) if v.stock > 0 && qty.get_untracked() as i64 > v.stock => {
                    error.set(format!("এই অপশনে স্টকে আছে মাত্র {}টি।", v.stock));
                    return false;
                }
                Some(v) if v.stock > 0 => cart.add(&format!("{id}|{}", v.id), qty.get_untracked()),
                Some(_) => {
                    error.set("এই অপশনটি স্টকে নেই।".into());
                    return false;
                }
                None => {
                    error.set("অপশন সিলেক্ট করুন।".into());
                    return false;
                }
            }
        } else if pv.with_value(|p| p.stock) <= 0 {
            error.set("এই পণ্যটি স্টকে নেই।".into());
            return false;
        } else if qty.get_untracked() as i64 > pv.with_value(|p| p.stock) {
            error.set(format!("স্টকে আছে মাত্র {}টি।", pv.with_value(|p| p.stock)));
            return false;
        } else {
            cart.add(&id, qty.get_untracked());
        }
        error.set(String::new());
        true
    };
    let price = move || variant.get().map(|v| (v.price, v.original_price)).unwrap_or_else(|| pv.with_value(|p| (p.price, p.original_price)));
    let in_stock = move || match variant.get() {
        Some(v) => v.stock > 0,
        None => pv.with_value(|p| p.stock > 0),
    };
    let arrow = "absolute top-1/2 z-10 -translate-y-1/2 grid w-8 h-8 place-items-center bg-white/90 text-gray-600 shadow hover:text-brand";
    let tab_cls = move |i: u8| if tab.get() == i {
        " bg-brand px-5 py-2.5 text-sm font-semibold text-white"
    } else {
        " bg-gray-100 px-5 py-2.5 text-sm font-semibold text-gray-600 hover:text-brand"
    };
    let main_pic = {
        let pics = pics.clone();
        let p = p.clone();
        move || match pics.get(thumb.get()) {
            Some(u) => view! { <img src=u.clone() alt=p.name.clone() class="aspect-square w-full object-cover"/> }.into_any(),
            None => view! { <ProductImg p=p.clone() size="text-[9rem]"/> }.into_any(),
        }
    };
    let desc = description(&p);
    let bn_desc = if p.full_description_bn.is_empty() { p.description_bn.clone() } else { p.full_description_bn.clone() };
    view! {
        <Title text=format!("{} — Amar Bazar", p.name)/>
        <nav class="mx-auto max-w-7xl px-4 py-3 text-sm text-gray-500">
            <a href="/" class="hover:text-brand">"Home"</a>" › "<a href=format!("/category/{}", p.category) class="hover:text-brand">"Products"</a>
        </nav>
        <section class="mx-auto max-w-7xl px-4">
            <div class="grid gap-8 bg-white p-4 md:grid-cols-2 md:p-8">
                <div class="flex gap-4">
                    {(pics.len() > 1).then(|| view! {
                        <div class="flex w-16 flex-col gap-3 md:w-20">
                            {pics.iter().enumerate().map(|(i, u)| view! {
                                <button aria-label=format!("Image {}", i + 1) on:click=move |_| thumb.set(i)
                                    class=move || format!("aspect-square overflow-hidden border-2 {}", if thumb.get() == i { "border-brand" } else { "border-gray-200" })>
                                    <img src=u.clone() alt="" class="h-full w-full object-cover"/>
                                </button>
                            }).collect_view()}
                        </div>
                    })}
                    <div class="group relative flex-1 border">
                        {(n > 1).then(|| view! {
                            <button aria-label="Previous image" class=format!("{arrow} left-2") on:click=move |_| thumb.update(|t| *t = (*t + n - 1) % n)><Icon d=ic::LEFT cls="w-4 h-4"/></button>
                            <button aria-label="Next image" class=format!("{arrow} right-2") on:click=move |_| thumb.update(|t| *t = (*t + 1) % n)><Icon d=ic::RIGHT cls="w-4 h-4"/></button>
                        })}
                        {main_pic}
                    </div>
                </div>
                <div>
                    <h1 class="text-2xl font-semibold">{p.name.clone()}</h1>
                    {(p.reviews > 0).then(|| view! { <p class="mt-1 text-sm text-gray-500"><Stars rating=p.rating as f32/>" ("{p.reviews}")"</p> })}
                    <div class="mt-3 flex items-center gap-3 text-2xl font-bold">
                        <span class="text-brand">{move || format!("{}.00", tk(price().0))}</span>
                        {move || {
                            let (pr, old) = price();
                            (old > pr).then(|| view! {
                                <del class="text-lg text-gray-400">{format!("{}.00", tk(old))}</del>
                                {(crate::model::discount_pct(pr, old) > 0).then(|| view! {
                                    <span class=" bg-green-600 px-1.5 py-0.5 text-xs font-semibold text-white">{format!("Save {}%", crate::model::discount_pct(pr, old))}</span>
                                })}
                            })
                        }}
                    </div>
                    {move || (!in_stock()).then(|| view! { <p class="mt-2 text-sm font-semibold text-red-600">{content.get("shop.labels.out_of_stock")}</p> })}
                    <hr class="my-5"/>
                    {p.options.iter().map(|o| {
                        let name = o.name.clone();
                        view! {
                            <div class="mb-4">
                                <p class="mb-2 text-sm">{o.name.clone()}":"</p>
                                <div class="flex flex-wrap gap-2">
                                    {o.values.iter().map(|v| {
                                        let (n1, n2, l1, l2) = (name.clone(), name.clone(), v.label.clone(), v.label.clone());
                                        view! {
                                            <button
                                                class=move || if chosen.read().get(&n1) == Some(&l1) { " border-2 border-brand px-3 py-1.5 text-sm font-semibold text-brand" } else { " border border-gray-300 px-3 py-1.5 text-sm hover:border-brand" }
                                                on:click=move |_| chosen.update(|c| { c.insert(n2.clone(), l2.clone()); })
                                            >{v.label.clone()}</button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    }).collect_view()}
                    <div class="flex items-center gap-6">
                        <span class="text-sm">{content.get("shop.labels.quantity")}</span>
                        <QtyStepper value=qty.into() on_set=move |n| qty.set(n.max(1))/>
                    </div>
                    <div class="mt-5 grid gap-3 sm:grid-cols-2">
                        <button class=format!("{BTN} py-3 disabled:opacity-50") disabled=move || !in_stock() on:click=move |_| { add(); }>
                            <Icon d=ic::BAG cls="w-4 h-4"/>{content.get("shop.labels.add_to_cart").to_uppercase()}
                        </button>
                        <button
                            class=" bg-forest py-3 text-sm font-semibold text-white hover:bg-black disabled:opacity-50"
                            disabled=move || !in_stock()
                            on:click=move |_| if add() { navigate("/checkout", Default::default()) }
                        >{content.get("shop.labels.buy_now").to_uppercase()}</button>
                        {move || {
                            // Real shop number from CMS; placeholder default hides both
                            // buttons instead of sending orders to a fake number.
                            let digits: String = content.get("global.store.phone").chars().filter(|c| c.is_ascii_digit()).collect();
                            (digits.len() >= 11).then(|| view! {
                                <a href=format!("https://wa.me/{digits}") target="_blank" rel="noopener" class="flex items-center justify-center gap-2 bg-green-600 py-3 text-sm font-semibold text-white hover:bg-green-700">
                                    <Icon d=ic::CHAT cls="w-4 h-4"/>{content.get("shop.labels.whatsapp_order")}
                                </a>
                                <a href=format!("tel:+{digits}") class="flex items-center justify-center gap-2 bg-indigo-800 py-3 text-sm font-semibold text-white hover:bg-indigo-900">
                                    <Icon d=ic::PHONE cls="w-4 h-4"/>{content.get("shop.labels.call_order")}
                                </a>
                            })
                        }}
                    </div>
                    <Show when=move || !error.read().is_empty()><p class="mt-3 text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                    {(!p.brand.is_empty()).then(|| view! {
                        <div class="mt-5 inline-flex items-center gap-2 border px-3 py-2 text-sm">"Brand:" <b class="text-forest">{p.brand.clone()}</b></div>
                    })}
                </div>
            </div>

            <div class="mt-6 flex gap-3 bg-white p-3">
                <button class=move || tab_cls(0) on:click=move |_| tab.set(0)>"Description"</button>
                <button class=move || tab_cls(1) on:click=move |_| tab.set(1)>
                    "Customer Reviews (" {p.reviews} ")"
                </button>
            </div>
            <div class="mt-3 bg-white p-4 md:p-8">
                <Show when=move || tab.get() == 0 fallback=move || view! { <Reviews product_id=pv.with_value(|p| p.id.clone())/> }>
                    <h2 class="relative mb-5 inline-block pb-2 font-bold after:absolute after:bottom-0 after:left-0 after:h-0.5 after:w-full after:bg-brand">"Product Details"</h2>
                    <p class="whitespace-pre-line leading-7 text-gray-700">{desc.clone()}</p>
                    {(!bn_desc.is_empty()).then(|| view! { <p class="mt-4 whitespace-pre-line leading-7 text-gray-700">{bn_desc.clone()}</p> })}
                    <h3 class="mt-6 mb-2 font-bold">"Nutritional & Health Benefits:"</h3>
                    <ul class="list-inside list-disc space-y-1 text-gray-700">
                        {pv.with_value(|p| benefits(&p.category)).iter().map(|b| view! { <li>{*b}</li> }).collect_view()}
                    </ul>
                    <p class="mt-6 text-gray-700"><b>"Storage: "</b>{pv.with_value(|p| storage(&p.category))}</p>
                </Show>
            </div>
        </section>
        <ProductRow title=content.get("shop.labels.related_products") href="/category/all" link_text=content.get("shop.labels.more_products") items=related autoplay=true/>
    }
}

const RATINGS: [(u8, &str); 5] = [(5, "Perfect"), (4, "Good"), (3, "Average"), (2, "Not that bad"), (1, "Very poor")];

#[component]
fn Stars(rating: f32, #[prop(default = "text-sm")] size: &'static str) -> impl IntoView {
    view! {
        <span class=format!("tracking-tight {size}") aria-label=format!("{rating:.1} out of 5")>
            {(1..=5).map(|i| view! {
                <span class={ if rating >= i as f32 - 0.25 { "text-amber-400" } else { "text-gray-300" } }>"★"</span>
            }).collect_view()}
        </span>
    }
}

/// Average, recommended share (4★+) and per-star percentages.
pub fn review_stats(ratings: &[u8]) -> (f32, u32, [u32; 5]) {
    let n = ratings.len() as u32;
    if n == 0 {
        return (0.0, 0, [0; 5]);
    }
    let avg = ratings.iter().map(|&r| r as f32).sum::<f32>() / n as f32;
    let rec = ratings.iter().filter(|&&r| r >= 4).count() as u32 * 100 / n;
    let mut pct = [0; 5];
    for (i, star) in (1..=5u8).rev().enumerate() {
        pct[i] = ratings.iter().filter(|&&r| r == star).count() as u32 * 100 / n;
    }
    (avg, rec, pct)
}

#[component]
fn Reviews(product_id: String) -> impl IntoView {
    // Loaded in the browser when the tab opens; never during server rendering.
    let list = LocalResource::new({
        let id = product_id.clone();
        move || crate::api::reviews::product_reviews(id.clone())
    });
    let me = LocalResource::new(crate::api::auth::me);
    let name = RwSignal::new(String::new());
    let text = RwSignal::new(String::new());
    let rating = RwSignal::new(String::new());
    let images = RwSignal::new(Vec::<String>::new());
    let error = RwSignal::new(String::new());
    let thanks = RwSignal::new(false);
    let pid = StoredValue::new(product_id);
    let send = Action::new(|(pid, n, r, t, imgs): &(String, String, i64, String, Vec<String>)| {
        crate::api::reviews::submit_review(pid.clone(), n.clone(), *r, t.clone(), imgs.clone())
    });
    Effect::new(move |_| match send.value().get() {
        Some(Ok(())) => {
            text.set(String::new());
            rating.set(String::new());
            images.set(vec![]);
            thanks.set(true);
        }
        Some(Err(e)) => error.set(crate::admin::err_text(&e)),
        None => {}
    });
    let signed_in = move || me.get().and_then(Result::ok).flatten().is_some();

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        thanks.set(false);
        let r: i64 = rating.get().parse().unwrap_or(0);
        let t = text.get().trim().to_string();
        let err = if !signed_in() && name.get().trim().is_empty() {
            "আপনার নাম লিখুন।"
        } else if t.chars().count() < 3 {
            "আপনার মতামত লিখুন।"
        } else if !(1..=5).contains(&r) {
            "রেটিং সিলেক্ট করুন।"
        } else {
            ""
        };
        error.set(err.into());
        if err.is_empty() {
            send.dispatch((pid.get_value(), name.get(), r, t, images.get()));
        }
    };

    let input = "w-full border border-gray-300 px-3 py-2.5 text-sm outline-none focus:border-brand";
    view! {
        <div class="grid gap-8 md:grid-cols-[1fr_2fr]">
            {move || {
                let ratings: Vec<u8> = list.get().and_then(Result::ok).unwrap_or_default().iter().map(|r| r.rating as u8).collect();
                let (avg, rec, pct) = review_stats(&ratings);
                let n = ratings.len();
                let rec_n = ratings.iter().filter(|&&r| r >= 4).count();
                view! {
                    <div>
                        <div class="flex items-center gap-4">
                            <span class="text-5xl font-bold">{format!("{avg:.1}")}</span>
                            <div>
                                <p class="text-sm">"Average Rating"</p>
                                <Stars rating=avg/>
                                <span class="ml-1 text-xs text-gray-500">{format!("({n} Reviews)")}</span>
                            </div>
                        </div>
                        <p class="mt-3 text-sm"><b class="text-2xl">{format!("{rec}.00%")}</b>" Recommended "<span class="text-xs text-gray-500">{format!("({rec_n} of {n})")}</span></p>
                        <div class="mt-4 space-y-2">
                            {(0..5).map(|i| view! {
                                <div class="flex items-center gap-3 text-xs">
                                    <Stars rating=(5 - i) as f32 size="text-xs"/>
                                    <div class="h-1.5 flex-1 bg-gray-200"><div class="h-full bg-brand" style=format!("width:{}%", pct[i])></div></div>
                                    <span class="w-8 text-right">{format!("{}%", pct[i])}</span>
                                </div>
                            }).collect_view()}
                        </div>
                    </div>
                }
            }}

            <div>
                <form on:submit=submit>
                    <h2 class="relative mb-4 inline-block pb-2 font-bold after:absolute after:bottom-0 after:left-0 after:h-0.5 after:w-full after:bg-brand">"Submit Your Review"</h2>
                    <p class="mb-4 text-sm text-gray-600">"Reviews appear after our team checks them. Required fields are marked *"</p>
                    <Show when=move || !signed_in()>
                        <label class="mb-4 block text-sm">
                            <span class="mb-1 block">"Your name *"</span>
                            <input class=input bind:value=name autocomplete="name"/>
                        </label>
                    </Show>
                    <label class="block text-sm">
                        <span class="mb-1 block">"Write your opinion about the product *"</span>
                        <textarea class=input rows="4" placeholder="Write Your Review Here..." bind:value=text></textarea>
                    </label>
                    <p class="mt-4 mb-1 text-sm">"Upload Images (Optional, 3 max)"</p>
                    <Show when=signed_in fallback=|| view! { <p class="text-sm text-gray-500"><a href="/login" class="text-brand underline">"Sign in"</a>" to add photos."</p> }>
                        <crate::admin::ImagesField images=images.into() set=Callback::new(move |v| images.set(v)) folder="reviews" max=3/>
                    </Show>
                    <div class="mt-4 flex flex-wrap items-end justify-between gap-4">
                        <label class="block text-sm">
                            <span class="mb-1 block">"Your Rating: *"</span>
                            <select class=format!("{input} w-60") prop:value=move || rating.get() on:change=move |ev| rating.set(event_target_value(&ev))>
                                <option value="">"Select One"</option>
                                {RATINGS.iter().map(|(v, l)| view! { <option value=v.to_string()>{format!("{} {l}", "★".repeat(*v as usize))}</option> }).collect_view()}
                            </select>
                        </label>
                        <button type="submit" disabled=move || send.pending().get() class=" bg-ink px-6 py-3 text-sm font-semibold text-white hover:bg-black disabled:opacity-60">"SUBMIT REVIEW"</button>
                    </div>
                    <Show when=move || !error.read().is_empty()><p class="mt-3 text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                    {move || thanks.get().then(|| view! { <p class="mt-3 text-sm text-green-700">"ধন্যবাদ! যাচাইয়ের পর আপনার রিভিউ দেখা যাবে।"</p> })}
                </form>

                <div class="mt-8 space-y-5">
                    {move || list.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|r| view! {
                        <div class="border-t pt-4">
                            <div class="flex items-center gap-2"><b class="text-sm">{r.reviewer_name.clone()}</b><Stars rating=r.rating as f32/></div>
                            <p class="mt-1 whitespace-pre-line text-sm text-gray-700">{r.comment.clone()}</p>
                            <div class="mt-2 flex gap-2">
                                {r.images.into_iter().map(|u| view! { <img src=u alt="Review photo" class="w-16 h-16 object-cover"/> }).collect_view()}
                            </div>
                        </div>
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
}


#[component]
pub fn ComboPage() -> impl IntoView {
    let params = use_params_map();
    let catalog = use_catalog();
    move || {
        let slug = params.read().get("slug").unwrap_or_default();
        match catalog.combos().into_iter().find(|c| c.slug == slug) {
            None => view! { <NotFound/> }.into_any(),
            Some(c) => view! { <ComboDetail c/> }.into_any(),
        }
    }
}

/// Combo detail, following the product page layout: gallery, price vs separately-bought,
/// what is inside, quantity, add / buy now. The combo sells from its own stock.
#[component]
fn ComboDetail(c: Combo) -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    let navigate = use_navigate();
    let qty = RwSignal::new(1u32);
    let thumb = RwSignal::new(0usize);
    let pics = c.images.clone();
    let combo_name = c.name.clone();
    let n = pics.len().max(1);
    let key = format!("combo:{}", c.id);
    let out = c.stock <= 0;
    let desc = if !c.full_description_en.is_empty() {
        c.full_description_en.clone()
    } else if !c.description_en.is_empty() {
        c.description_en.clone()
    } else {
        c.description_bn.clone()
    };
    let bn_desc = if c.full_description_bn.is_empty() { c.description_bn.clone() } else { c.full_description_bn.clone() };
    let arrow = "absolute top-1/2 z-10 -translate-y-1/2 grid w-8 h-8 place-items-center bg-white/90 text-gray-600 shadow hover:text-brand";
    view! {
        <Title text=format!("{} — Amar Bazar", c.name)/>
        <nav class="mx-auto max-w-7xl px-4 py-3 text-sm text-gray-500">
            <a href="/" class="hover:text-brand">"Home"</a>" › "<a href="/category/combo" class="hover:text-brand">"Combos"</a>
        </nav>
        <section class="mx-auto max-w-7xl px-4">
            <div class="grid gap-8 bg-white p-4 md:grid-cols-2 md:p-8">
                <div class="flex gap-4">
                    {(pics.len() > 1).then(|| view! {
                        <div class="flex w-16 flex-col gap-3 md:w-20">
                            {pics.iter().enumerate().map(|(i, u)| view! {
                                <button aria-label=format!("Image {}", i + 1) on:click=move |_| thumb.set(i)
                                    class=move || format!("aspect-square overflow-hidden border-2 {}", if thumb.get() == i { "border-brand" } else { "border-gray-200" })>
                                    <img src=u.clone() alt="" class="h-full w-full object-cover"/>
                                </button>
                            }).collect_view()}
                        </div>
                    })}
                    <div class="relative flex-1 border">
                        {(n > 1).then(|| view! {
                            <button aria-label="Previous image" class=format!("{arrow} left-2") on:click=move |_| thumb.update(|t| *t = (*t + n - 1) % n)><Icon d=ic::LEFT cls="w-4 h-4"/></button>
                            <button aria-label="Next image" class=format!("{arrow} right-2") on:click=move |_| thumb.update(|t| *t = (*t + 1) % n)><Icon d=ic::RIGHT cls="w-4 h-4"/></button>
                        })}
                        {move || match pics.get(thumb.get()) {
                            Some(u) => view! { <img src=u.clone() alt=combo_name.clone() class="aspect-square w-full object-cover"/> }.into_any(),
                            None => view! {
                                <div class="grid aspect-square w-full place-items-center bg-rose-50">
                                    <span class="text-[9rem] font-bold text-brand/60">{placeholder_letter(&combo_name)}</span>
                                </div>
                            }.into_any(),
                        }}
                    </div>
                </div>
                <div>
                    <span class="inline-block bg-brand px-2 py-0.5 text-xs font-semibold text-white">{content.get("shop.labels.combo_offer")}</span>
                    <h1 class="mt-2 text-2xl font-semibold">{c.name.clone()}</h1>
                    <div class="mt-3 flex items-center gap-3 text-2xl font-bold">
                        <span class="text-brand">{format!("{}.00", tk(c.price))}</span>
                        {(c.separately_price > c.price).then(|| view! {
                            <del class="text-lg text-gray-400">{format!("{}.00", tk(c.separately_price))}</del>
                            <span class="bg-green-600 px-1.5 py-0.5 text-xs font-semibold text-white">{if c.save_pct() > 0 { format!("Save {} ({}%)", tk(c.save()), c.save_pct()) } else { format!("Save {}", tk(c.save())) }}</span>
                        })}
                    </div>
                    {out.then(|| view! { <p class="mt-2 text-sm font-semibold text-red-600">{content.get("shop.labels.out_of_stock")}</p> })}
                    <hr class="my-5"/>
                    <h2 class="mb-2 font-semibold">"What is inside"</h2>
                    <ul class="divide-y divide-gray-100">
                        {c.items.iter().map(|i| view! {
                            <li class="flex items-center justify-between gap-3 py-2 text-sm">
                                <span>{i.name.clone()}{(!i.variant_label.is_empty()).then(|| format!(" — {}", i.variant_label))}" × "{i.qty}</span>
                                <span class="text-gray-500">{tk(i.price * i.qty)}</span>
                            </li>
                        }).collect_view()}
                        <li class="flex items-center justify-between gap-3 py-2 text-sm font-semibold">
                            <span>"Bought separately"</span><span>{tk(c.separately_price)}</span>
                        </li>
                    </ul>
                    <div class="mt-4 flex items-center gap-6">
                        <span class="text-sm">{content.get("shop.labels.quantity")}</span>
                        <QtyStepper value=qty.into() on_set=move |n| qty.set(n.max(1))/>
                    </div>
                    <div class="mt-5 grid gap-3 sm:grid-cols-2">
                        <button class=format!("{BTN} py-3 disabled:opacity-50") disabled=out on:click={
                            let key = key.clone();
                            move |_| cart.add(&key, qty.get_untracked())
                        }>
                            <Icon d=ic::BAG cls="w-4 h-4"/>{content.get("shop.labels.add_to_cart").to_uppercase()}
                        </button>
                        <button class="bg-forest py-3 text-sm font-semibold text-white hover:bg-black disabled:opacity-50" disabled=out on:click=move |_| {
                            cart.add(&key, qty.get_untracked());
                            navigate("/checkout", Default::default());
                        }>{content.get("shop.labels.buy_now").to_uppercase()}</button>
                    </div>
                </div>
            </div>
            {(!desc.is_empty() || !bn_desc.is_empty()).then(|| view! {
                <div class="mt-6 bg-white p-4 md:p-8">
                    <h2 class="relative mb-5 inline-block pb-2 font-bold after:absolute after:bottom-0 after:left-0 after:h-0.5 after:w-full after:bg-brand">"Combo Details"</h2>
                    {(!desc.is_empty()).then(|| view! { <p class="whitespace-pre-line leading-7 text-gray-700">{desc.clone()}</p> })}
                    {(!bn_desc.is_empty() && bn_desc != desc).then(|| view! { <p class="mt-4 whitespace-pre-line leading-7 text-gray-700">{bn_desc.clone()}</p> })}
                </div>
            })}
        </section>
    }
}


/// Grid of combo cards (category/combo page).
#[component]
fn ComboGrid(combos: Vec<Combo>) -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    view! {
        <div class="mb-6 grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-5">
            {combos.into_iter().map(|c| {
                let key = format!("combo:{}", c.id);
                let out = c.stock <= 0;
                view! {
                    <div class="group relative flex flex-col border border-gray-200 bg-white p-2">
                        {(c.save_pct() > 0).then(|| view! {
                            <span class="absolute right-3 top-3 z-10 bg-green-600 px-1.5 py-0.5 text-[11px] font-semibold text-white">{format!("Save {}%", c.save_pct())}</span>
                        })}
                        <span class="absolute left-3 top-3 z-10 bg-brand px-1.5 py-0.5 text-[11px] font-semibold text-white">{content.get("shop.labels.combo_offer")}</span>
                        <a href=format!("/combo/{}", c.slug)>
                            <div class="grid aspect-square w-full place-items-center overflow-hidden bg-rose-50">
                                {match c.image() {
                                    Some(u) => view! { <img src=u.to_string() alt=c.name.clone() loading="lazy" class="h-full w-full object-cover"/> }.into_any(),
                                    None => view! { <span class="text-7xl font-bold text-brand/60">{placeholder_letter(&c.name)}</span> }.into_any(),
                                }}
                            </div>
                        </a>
                        <a href=format!("/combo/{}", c.slug) class="mt-3 line-clamp-2 min-h-12 px-1 font-medium leading-6 hover:text-brand">{c.name.clone()}</a>
                        <div class="mt-1 flex items-baseline gap-2 px-1 font-bold">
                            <span class="text-brand">{tk(c.price)}</span>
                            {(c.separately_price > c.price).then(|| view! { <del class="text-sm text-gray-400">{tk(c.separately_price)}</del> })}
                        </div>
                        <button class=format!("{BTN_OUT} mt-3 w-full disabled:opacity-50") disabled=out on:click=move |_| cart.add(&key, 1)>
                            {if out { content.get("shop.labels.out_of_stock") } else { content.get("shop.labels.add_to_cart") }}
                        </button>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
pub fn CategoryPage() -> impl IntoView {
    let params = use_params_map();
    let query = use_query_map();
    let catalog = use_catalog();
    move || {
        let slug = params.read().get("slug").unwrap_or_default();
        let sub = query.read().get("sub").unwrap_or_default();
        let name = if sub.is_empty() { category_name(&catalog.cats(), &slug) } else { sub.clone() };
        let mut items = by_category(&catalog.products(), &slug);
        if !sub.is_empty() {
            items.retain(|p| p.subcategory.eq_ignore_ascii_case(&sub));
        }
        let combos = if slug == "combo" { catalog.combos() } else { vec![] };
        let total = items.len() + combos.len();
        view! {
            <Title text=format!("{name} — Amar Bazar")/>
            <Breadcrumb label=name.clone()/>
            <section class="mx-auto max-w-7xl px-4 pb-6">
                <h1 class="mb-5 text-2xl font-bold">{name} <span class="text-base font-normal text-gray-500">" (" {total} " items)"</span></h1>
                {(!combos.is_empty()).then(|| view! { <ComboGrid combos=combos.clone()/> })}
                {if items.is_empty() && combos.is_empty() {
                    view! { <p class="py-20 text-center text-gray-500">"এই ক্যাটাগরিতে এখনো কোনো পণ্য নেই।"</p> }.into_any()
                } else {
                    view! { <ProductGrid items/> }.into_any()
                }}
            </section>
        }
    }
}

#[component]
pub fn SearchPage() -> impl IntoView {
    let query = use_query_map();
    let catalog = use_catalog();
    let content = use_content();
    move || {
        let q = query.read().get("q").unwrap_or_default();
        let items = search(&catalog.products(), &q);
        view! {
            <Breadcrumb label=format!("Search: {q}")/>
            <section class="mx-auto max-w-7xl px-4 pb-6">
                <h1 class="mb-5 text-2xl font-bold">{format!("\u{201c}{q}\u{201d}")} <span class="text-base font-normal text-gray-500">" (" {items.len()} " items)"</span></h1>
                {if items.is_empty() {
                    view! { <p class="py-20 text-center text-gray-500">{content.get("global.header.no_results")}</p> }.into_any()
                } else {
                    view! { <ProductGrid items/> }.into_any()
                }}
            </section>
        }
    }
}

#[component]
pub fn CheckoutPage() -> impl IntoView {
    use crate::api::orders::{place_order, CartLine, OrderInput};
    use crate::api::payments::start_payment;
    use crate::model::Shipping;
    let cart = use_cart();
    let content = use_content();
    let name = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let address = RwSignal::new(String::new());
    let district = RwSignal::new("Dhaka".to_string());
    let thana = RwSignal::new(String::new());
    let notes = RwSignal::new(String::new());
    let coupon = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let done = RwSignal::new(None::<String>);
    // Payment picker: COD / manual bKash-Nagad / online gateways per shop settings.
    let catalog = use_catalog();
    let shop = catalog.shop;
    let payment = RwSignal::new("cash-on-delivery".to_string());
    let txn = RwSignal::new(String::new());
    let sender = RwSignal::new(String::new());
    let shipping = move || crate::rules::delivery_fee(&district.get());
    let discount = move || crate::rules::coupon_discount(&coupon.get(), cart.total());
    let input = "w-full border border-gray-300 px-3 py-2.5 outline-none focus:border-brand";

    Effect::new(move |_| {
        if let Some(Ok(shop)) = shop.get() {
            let mut available: Vec<String> = vec![];
            if shop.cod_enabled {
                available.push("cash-on-delivery".into());
            }
            if !shop.manual_bkash_number.trim().is_empty() {
                available.push("bkash".into());
            }
            if !shop.manual_nagad_number.trim().is_empty() {
                available.push("nagad".into());
            }
            available.extend(shop.gateways_for("checkout").iter().map(|g| format!("online-{}", g.gateway)));
            if !available.is_empty() && !available.contains(&payment.get_untracked()) {
                payment.set(available[0].clone());
            }
        }
    });
    let place = Action::new(|i: &OrderInput| place_order(i.clone()));
    let start = Action::new(|(oid, gw, ph): &(String, String, String)| start_payment(oid.clone(), gw.clone(), ph.clone()));
    let pending_online = RwSignal::new(None::<String>);
    Effect::new(move |_| match start.value().get() {
        Some(Ok(r)) => {
            let _ = window().location().set_href(&r.redirect_url);
        }
        Some(Err(e)) => {
            error.set(format!(
                "অর্ডার হয়েছে, কিন্তু অনলাইন পেমেন্ট শুরু করা যায়নি: {} — Track order পেজ থেকে আবার চেষ্টা করুন।",
                crate::admin::err_text(&e)
            ));
            done.set(pending_online.get_untracked());
        }
        None => {}
    });
    Effect::new(move |_| match place.value().get() {
        Some(Ok(o)) => {
            cart.items.set(vec![]);
            let method = payment.get_untracked();
            if let Some(gw) = method.strip_prefix("online-") {
                pending_online.set(Some(o.order_id.clone()));
                start.dispatch((o.order_id.clone(), gw.to_string(), phone.get_untracked()));
            } else {
                done.set(Some(o.order_id));
            }
        }
        Some(Err(e)) => error.set(crate::admin::err_text(&e)),
        None => {}
    });

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let err = if cart.count() == 0 {
            "কার্টে কোনো পণ্য নেই।"
        } else if name.get().trim().is_empty() {
            "আপনার নাম লিখুন।"
        } else if !crate::rules::valid_mobile(&phone.get()) {
            "সঠিক মোবাইল নম্বর দিন (01XXXXXXXXX)।"
        } else if address.get().trim().chars().count() < 5 {
            "সম্পূর্ণ ঠিকানা লিখুন।"
        } else if district.get().trim().is_empty() {
            "জেলার নাম লিখুন।"
        } else if matches!(payment.get().as_str(), "bkash" | "nagad") && txn.get().trim().is_empty() {
            "টাকা পাঠিয়ে Transaction ID লিখুন।"
        } else if matches!(payment.get().as_str(), "bkash" | "nagad") && !crate::rules::valid_mobile(&sender.get()) {
            "যে নম্বর থেকে টাকা পাঠিয়েছেন সেটি লিখুন।"
        } else {
            ""
        };
        error.set(err.into());
        if !err.is_empty() {
            return;
        }
        // Submit exactly the lines the summary shows (stale/deleted lines are
        // already dropped from lines()/total()).
        let items = cart
            .lines()
            .into_iter()
            .map(|(k, _, q)| (k, q))
            .collect::<Vec<_>>()
            .into_iter()
            .into_iter()
            .map(|(k, q)| {
                if let Some(combo_id) = k.strip_prefix("combo:") {
                    return CartLine { product_id: combo_id.to_string(), combo_id: combo_id.to_string(), quantity: q as i64, ..Default::default() };
                }
                let (pid, vid) = k.split_once('|').unwrap_or((&k, ""));
                CartLine { product_id: pid.to_string(), variant_id: vid.to_string(), quantity: q as i64, ..Default::default() }
            })
            .collect();
        place.dispatch(OrderInput {
            items,
            shipping: Shipping { full_name: name.get(), phone: phone.get(), email: email.get(), address: address.get(), district: district.get(), thana: thana.get() },
            notes: notes.get(),
            coupon_code: coupon.get(),
            payment_method: payment.get(),
            transaction_id: txn.get(),
            sender_number: sender.get(),
        });
    };

    view! {
        <Title text="Checkout — Amar Bazar"/>
        <Breadcrumb label="Checkout".to_string()/>
        <Show
            when=move || done.get().is_none()
            fallback=move || view! {
                <div class="mx-auto max-w-xl px-4 py-20 text-center">
                    <div class="mx-auto grid h-16 w-16 place-items-center bg-green-600 text-3xl font-bold text-white">"✓"</div>
                    <h1 class="mt-4 text-2xl font-bold">{content.get("shop.labels.order_success")}</h1>
                    <p class="mt-2 text-gray-600">"অর্ডার আইডি: "<b class="font-mono">{done.get().unwrap_or_default()}</b></p>
                    <p class="mt-1 text-gray-600">"আমাদের প্রতিনিধি শীঘ্রই আপনাকে কল করে অর্ডার কনফার্ম করবেন।"</p>
                    <div class="mt-6 flex justify-center gap-3">
                        <a href="/track-order" class=BTN_OUT>{content.get("global.header.track_order")}</a>
                        <a href="/" class=BTN>{content.get("shop.labels.continue_shopping")}</a>
                    </div>
                </div>
            }
        >
            <form on:submit=submit class="mx-auto grid max-w-7xl gap-6 px-4 pb-6 md:grid-cols-[3fr_2fr]">
                <div class=" bg-white p-5 md:p-8">
                    <h2 class="mb-5 text-lg font-bold">{content.get("shop.labels.checkout_heading")}</h2>
                    <div class="grid gap-4 sm:grid-cols-2">
                        <label class="block"><span class="mb-1 block text-sm">{content.get("shop.labels.name_label")}</span><input class=input bind:value=name autocomplete="name"/></label>
                        <label class="block"><span class="mb-1 block text-sm">{content.get("shop.labels.phone_label")}</span><input class=input bind:value=phone type="tel" inputmode="numeric" autocomplete="tel" placeholder="01XXXXXXXXX"/></label>
                        <label class="block sm:col-span-2"><span class="mb-1 block text-sm">{content.get("shop.labels.address_label")}</span><textarea class=input rows="3" bind:value=address autocomplete="street-address"></textarea></label>
                        <label class="block"><span class="mb-1 block text-sm">{content.get("shop.labels.district_label")}</span><input class=input bind:value=district list="districts"/></label>
                        <datalist id="districts">
                            {["Dhaka", "Chattogram", "Gazipur", "Narayanganj", "Sylhet", "Rajshahi", "Khulna", "Barishal", "Rangpur", "Mymensingh", "Cumilla", "Bogura"].map(|d| view! { <option value=d></option> })}
                        </datalist>
                        <label class="block"><span class="mb-1 block text-sm">{content.get("shop.labels.thana_label")}</span><input class=input bind:value=thana/></label>
                        <label class="block"><span class="mb-1 block text-sm">{content.get("shop.labels.email_label")}</span><input class=input type="email" bind:value=email autocomplete="email"/></label>
                        <label class="block"><span class="mb-1 block text-sm">{content.get("shop.labels.coupon_label")}</span><input class=input bind:value=coupon/></label>
                        <label class="block sm:col-span-2"><span class="mb-1 block text-sm">{content.get("shop.labels.note_label")}</span><input class=input bind:value=notes/></label>
                    </div>
                </div>
                <div class="h-fit bg-white p-5 md:p-8">
                    <h2 class="mb-4 text-lg font-bold">{content.get("shop.labels.order_summary")}</h2>
                    {move || cart.lines().into_iter().map(|(_, p, q)| view! {
                        <div class="flex justify-between gap-3 border-b py-2 text-sm"><span>{p.name.clone()} " × " {q}</span><b>{tk(p.price * q as i64)}</b></div>
                    }).collect_view()}
                    <div class="mt-3 space-y-1 text-sm">
                        <div class="flex justify-between"><span>{content.get("shop.labels.subtotal")}</span><span>{move || tk(cart.total())}</span></div>
                        <div class="flex justify-between"><span>{content.get("shop.labels.delivery")}</span><span>{move || tk(shipping())}</span></div>
                        <Show when=move || { discount() > 0 }><div class="flex justify-between text-green-700"><span>{content.get("shop.labels.discount")}</span><span>"-"{move || tk(discount())}</span></div></Show>
                        <Show when=move || { !coupon.get().trim().is_empty() && discount() == 0 }><p class="text-xs text-red-600">"এই কুপন কোডটি কাজ করছে না।"</p></Show>
                        <div class="flex justify-between border-t pt-2 text-base font-bold"><span>{content.get("shop.labels.total")}</span><span class="text-brand">{move || tk(cart.total() + shipping() - discount())}</span></div>
                    </div>
                    <div class="mt-4">
                        <h3 class="mb-2 text-sm font-bold">"পেমেন্ট মাধ্যম"</h3>
                        {move || {
                            let shop = shop.get().and_then(Result::ok).unwrap_or_default();
                            let total = cart.total() + shipping() - discount();
                            let online_amount = if shop.pay_mode == "delivery_charge" && shipping() > 0 { shipping().min(total) } else { total };
                            let mut options: Vec<(String, String, String)> = vec![];
                            if shop.cod_enabled {
                                options.push(("cash-on-delivery".into(), "ক্যাশ অন ডেলিভারি".into(),
                                    if shop.cod_instructions.is_empty() { "পণ্য হাতে পেয়ে টাকা দিন".into() } else { shop.cod_instructions.clone() }));
                            }
                            if !shop.manual_bkash_number.trim().is_empty() {
                                options.push(("bkash".into(), "bKash (ম্যানুয়াল)".into(),
                                    format!("{} নম্বরে Send Money করে Transaction ID দিন", shop.manual_bkash_number.trim())));
                            }
                            if !shop.manual_nagad_number.trim().is_empty() {
                                options.push(("nagad".into(), "Nagad (ম্যানুয়াল)".into(),
                                    format!("{} নম্বরে Send Money করে Transaction ID দিন", shop.manual_nagad_number.trim())));
                            }
                            for g in shop.gateways_for("checkout") {
                                options.push((format!("online-{}", g.gateway), format!("{} অনলাইন", g.name),
                                    if shop.pay_mode == "delivery_charge" {
                                        format!("এখন ডেলিভারি চার্জ {} দিন, বাকি টাকা ডেলিভারিতে", tk(online_amount))
                                    } else {
                                        format!("এখন পুরো {} অনলাইনে দিন", tk(online_amount))
                                    }));
                            }
                            if options.is_empty() {
                                options.push(("cash-on-delivery".into(), "ক্যাশ অন ডেলিভারি".into(), "পণ্য হাতে পেয়ে টাকা দিন".into()));
                            }
                            options.into_iter().map(|(value, label, detail)| {
                                let v = value.clone();
                                view! {
                                    <label class="mb-2 flex cursor-pointer items-start gap-2 border border-gray-300 p-3">
                                        <input type="radio" name="checkout-payment" class="mt-1"
                                            prop:checked=move || payment.get() == v
                                            on:change=move |_| payment.set(value.clone())/>
                                        <span>
                                            <span class="block text-sm font-bold">{label}</span>
                                            <span class="block text-xs text-gray-500">{detail}</span>
                                        </span>
                                    </label>
                                }
                            }).collect_view()
                        }}
                        <Show when=move || matches!(payment.get().as_str(), "bkash" | "nagad")>
                            <div class="grid gap-3 sm:grid-cols-2">
                                <label class="block"><span class="mb-1 block text-sm">"Transaction ID *"</span><input class=input bind:value=txn/></label>
                                <label class="block"><span class="mb-1 block text-sm">"যে নম্বর থেকে পাঠিয়েছেন *"</span><input class=input type="tel" inputmode="numeric" bind:value=sender placeholder="01XXXXXXXXX"/></label>
                            </div>
                        </Show>
                    </div>
                    <Show when=move || !error.read().is_empty()><p class="mt-3 text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                    <button type="submit" disabled=move || place.pending().get() || start.pending().get() class=format!("{BTN} mt-4 w-full py-3 disabled:opacity-60")>{content.get("shop.labels.confirm_order")}</button>
                </div>
            </form>
        </Show>
    }
}

/// /payment/result?order=ORD-..&status=paid|failed|pending|expired — where gateway
/// callbacks land the shopper. The callback already verified server-side; this page
/// shows the outcome and offers a retry (phone-checked) when unpaid.
#[component]
pub fn PaymentResultPage() -> impl IntoView {
    use crate::api::payments::{payment_state, start_payment};
    let query = use_query_map();
    let order_id = move || query.read().get("order").unwrap_or_default();
    let status = move || query.read().get("status").unwrap_or_default();
    let phone = RwSignal::new(String::new());
    let gateway = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let catalog = use_catalog();
    let shop = catalog.shop;
    let state = Action::new(|(oid, ph): &(String, String)| payment_state(oid.clone(), ph.clone()));
    let start = Action::new(|(oid, gw, ph): &(String, String, String)| start_payment(oid.clone(), gw.clone(), ph.clone()));
    Effect::new(move |_| match start.value().get() {
        Some(Ok(r)) => {
            let _ = window().location().set_href(&r.redirect_url);
        }
        Some(Err(e)) => error.set(crate::admin::err_text(&e)),
        None => {}
    });
    let input = "w-full border border-gray-300 px-3 py-2.5 outline-none focus:border-brand";
    view! {
        <Title text="Payment — Amar Bazar"/>
        <div class="mx-auto max-w-xl px-4 py-16">
            {move || {
                let (mark, colour, heading, body) = match status().as_str() {
                    "paid" => ("✓", "bg-green-600", "পেমেন্ট সফল হয়েছে", "আপনার অর্ডারের টাকা পাওয়া গেছে। আমাদের প্রতিনিধি শীঘ্রই কল করে অর্ডার কনফার্ম করবেন।"),
                    "pending" => ("…", "bg-orange-500", "পেমেন্ট যাচাই চলছে", "গেটওয়ে থেকে নিশ্চিতকরণ এখনো আসেনি। কিছুক্ষণ পর Track order পেজে অবস্থা দেখুন; টাকা কাটা হয়ে থাকলে আবার পেমেন্ট করবেন না।"),
                    "expired" => ("!", "bg-red-600", "পেমেন্টের সময় শেষ", "নির্ধারিত সময়ে পেমেন্ট না হওয়ায় অর্ডারটি বাতিল হয়েছে। আবার অর্ডার করুন।"),
                    _ => ("!", "bg-red-600", "পেমেন্ট হয়নি", "পেমেন্ট সম্পন্ন হয়নি। নিচে মোবাইল নম্বর দিয়ে আবার চেষ্টা করতে পারেন।"),
                };
                view! {
                    <div class="bg-white p-6 text-center shadow-sm">
                        <div class=format!("mx-auto grid h-16 w-16 place-items-center text-3xl font-bold text-white {colour}")>{mark}</div>
                        <h1 class="mt-4 text-2xl font-bold">{heading}</h1>
                        <p class="mt-2 text-gray-600">{body}</p>
                        <p class="mt-2 text-gray-600">"অর্ডার আইডি: "<b class="font-mono">{order_id()}</b></p>
                    </div>
                }
            }}
            <Show when=move || matches!(status().as_str(), "failed" | "pending")>
                <div class="mt-4 space-y-3 bg-white p-6 shadow-sm">
                    <h2 class="font-bold">"আবার পেমেন্ট করুন"</h2>
                    <label class="block"><span class="mb-1 block text-sm">"অর্ডারের মোবাইল নম্বর"</span>
                        <input class=input type="tel" inputmode="numeric" bind:value=phone placeholder="01XXXXXXXXX"/></label>
                    <div class="flex flex-wrap gap-2">
                        {move || shop.get().and_then(Result::ok).map(|s| s.gateways_for("checkout")).unwrap_or_default().into_iter().map(|g| {
                            let gw = g.gateway.clone();
                            view! {
                                <button type="button" class=BTN_OUT
                                    on:click=move |_| {
                                        error.set(String::new());
                                        gateway.set(gw.clone());
                                        state.dispatch((order_id(), phone.get()));
                                        start.dispatch((order_id(), gw.clone(), phone.get()));
                                    }>
                                    {g.name.clone()}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                    {move || state.value().get().map(|r| match r {
                        Ok(v) if v.state == "paid" => view! { <p class="text-sm font-semibold text-green-700">"এই অর্ডার ইতিমধ্যে পরিশোধিত।"</p> }.into_any(),
                        Ok(v) => view! { <p class="text-sm text-gray-600">{format!("বর্তমান অবস্থা: {}", v.state)}</p> }.into_any(),
                        Err(e) => view! { <p class="text-sm text-red-600">{crate::admin::err_text(&e)}</p> }.into_any(),
                    })}
                    <Show when=move || !error.read().is_empty()><p class="text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                </div>
            </Show>
            <div class="mt-6 flex justify-center gap-3">
                <a href="/track-order" class=BTN_OUT>"অর্ডার ট্র্যাক করুন"</a>
                <a href="/" class=BTN>"কেনাকাটা চালিয়ে যান"</a>
            </div>
        </div>
    }
}

/// CMS info page (/about, /faq, ...): title + markdown-ish body from
/// `site_pages`, seeded with defaults on first load.
#[component]
pub fn InfoPage(slug: &'static str) -> impl IntoView {
    let catalog = use_catalog();
    view! {
        {move || match catalog.site_page(slug) {
            None => view! { <p class="py-20 text-center text-gray-500">"…"</p> }.into_any(),
            Some(Ok(Some(p))) => view! {
                <Title text=format!("{} — Amar Bazar", p.title())/>
                <section class="mx-auto max-w-3xl px-4 py-8">
                    <h1 class="mb-4 text-3xl font-bold">{p.title().to_string()}</h1>
                    <div class="bg-white p-5 md:p-8" inner_html=crate::content::render_markdown(p.body())></div>
                </section>
            }.into_any(),
            _ => view! { <NotFound/> }.into_any(),
        }}
    }
}

/// Admin-created CMS page at /{slug} (the seeded ones have their own routes above).
#[component]
pub fn CmsPage() -> impl IntoView {
    let params = use_params_map();
    let catalog = use_catalog();
    move || {
        let slug = params.read().get("slug").unwrap_or_default();
        match catalog.site_page(&slug) {
            None => view! { <p class="py-20 text-center text-gray-500">"…"</p> }.into_any(),
            Some(Ok(Some(p))) => view! {
                <Title text=format!("{} — Amar Bazar", p.title())/>
                <section class="mx-auto max-w-3xl px-4 py-8">
                    <h1 class="mb-4 text-3xl font-bold">{p.title().to_string()}</h1>
                    <div class="bg-white p-5 md:p-8" inner_html=crate::content::render_markdown(p.body())></div>
                </section>
            }.into_any(),
            _ => view! { <NotFound/> }.into_any(),
        }
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <div class="mx-auto max-w-xl px-4 py-24 text-center">
            <div class="mx-auto grid h-16 w-16 place-items-center bg-forest text-3xl font-bold text-white">"?"</div>
            <h1 class="mt-4 text-2xl font-bold">"Page not found"</h1>
            <p class="mt-2 text-gray-600">"এই পেজটি এখনো তৈরি হয়নি।"</p>
            <a href="/" class=format!("{BTN} mt-6")>"Back to Home"</a>
        </div>
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn review_math() {
        use super::review_stats;
        assert_eq!(review_stats(&[]), (0.0, 0, [0; 5]));
        let (avg, rec, pct) = review_stats(&[5, 4, 1]);
        assert!((avg - 3.333).abs() < 0.01);
        assert_eq!(rec, 66);
        assert_eq!(pct, [33, 33, 0, 0, 33]);
    }
}
