use crate::app::use_cart;
use crate::data::*;
use crate::ui::*;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use std::time::Duration;

static SLIDES: &[(&str, &str, &str, &str)] = &[
    ("খাঁটি সরিষার তেল", "৫ লিটারে ১০০ টাকা ছাড়", "🫗", "bg-gradient-to-r from-amber-200 via-yellow-100 to-amber-300"),
    ("সুন্দরবনের খাঁটি মধু", "১ কেজিতে ১০০ টাকা ছাড়", "🍯", "bg-gradient-to-r from-orange-200 via-amber-100 to-orange-300"),
    ("প্রিমিয়াম আজওয়া খেজুর", "সীমিত সময়ের অফার", "🌴", "bg-gradient-to-r from-rose-200 via-orange-100 to-rose-300"),
];

#[component]
fn Hero() -> impl IntoView {
    let idx = RwSignal::new(0usize);
    // Effects run only in the browser, so the timer never starts during SSR.
    Effect::new(move |_| {
        set_interval(move || idx.update(|i| *i = (*i + 1) % SLIDES.len()), Duration::from_secs(5));
    });
    view! {
        <section class="mx-auto grid max-w-7xl gap-5 px-4 pt-5 md:grid-cols-[2fr_1fr]">
            <div class="relative aspect-[5/2] overflow-hidden rounded-xl">
                {SLIDES.iter().enumerate().map(|(i, (title, sub, emoji, bg))| view! {
                    <a
                        href="/category/offer"
                        class=move || format!(
                            "absolute inset-0 flex items-center justify-between gap-4 px-6 md:px-14 transition-opacity duration-700 {bg} {}",
                            if idx.get() == i { "opacity-100" } else { "opacity-0 pointer-events-none" }
                        )
                    >
                        <div>
                            <p class="text-2xl font-bold text-amber-900 md:text-5xl">{*title}</p>
                            <p class="mt-2 text-lg font-semibold text-red-700 md:mt-4 md:text-3xl">{*sub}</p>
                            <span class=format!("{BTN} mt-4 md:mt-6")>"এখনই কিনুন"</span>
                        </div>
                        <span class="text-[5rem] drop-shadow-2xl md:text-[10rem]">{*emoji}</span>
                    </a>
                }).collect_view()}
                <div class="absolute bottom-4 left-6 flex gap-2">
                    {(0..SLIDES.len()).map(|i| view! {
                        <button
                            aria-label=format!("Slide {}", i + 1)
                            on:click=move |_| idx.set(i)
                            class=move || if idx.get() == i { "h-2.5 w-2.5 rounded-full bg-brand" } else { "h-2.5 w-2.5 rounded-full bg-white" }
                        ></button>
                    }).collect_view()}
                </div>
            </div>
            <a href="/category/gurr" class="flex flex-col items-center justify-center rounded-xl bg-gradient-to-br from-emerald-800 to-emerald-600 p-6 text-center text-white">
                <p class="text-2xl font-bold md:text-3xl">"ঝোলা, দানাদার অথবা পাটালি"</p>
                <p class="mt-1 text-lg">"শীতের সেরা খেজুর গুড়"</p>
                <span class="mt-3 rounded-md bg-emerald-500 px-4 py-1.5 font-semibold">"প্রি-অর্ডার করুন এখনি"</span>
                <span class="mt-3 text-7xl">"🍫"</span>
            </a>
        </section>
    }
}

#[component]
fn FeaturedCategories() -> impl IntoView {
    let catalog = use_catalog();
    view! {
        <section class="mx-auto max-w-7xl px-4 py-8">
            <h2 class="mb-6 text-center text-2xl font-semibold">"Featured Categories"</h2>
            <Carousel>
                {catalog.cats().into_iter().map(|c| view! {
                    <a href=format!("/category/{}", c.slug) class="group w-28 shrink-0 snap-start text-center md:w-36">
                        <div class="grid aspect-square place-items-center overflow-hidden rounded-xl bg-white text-5xl shadow-sm transition group-hover:-translate-y-1 group-hover:shadow-md md:text-6xl">
                            {if c.image.is_empty() {
                                (if c.emoji.is_empty() { emoji(&c.slug).to_string() } else { c.emoji.clone() }).into_any()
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

#[component]
fn ComboDeals(items: Vec<Product>) -> impl IntoView {
    let cart = use_cart();
    view! {
        <section class="mx-auto max-w-7xl px-4 py-6">
            <div class="rounded-2xl bg-gradient-to-br from-orange-50 to-amber-100/60 p-5 md:p-10">
                <div class="mb-6 flex items-center justify-between">
                    <h2 class="flex items-center gap-3 text-xl font-bold md:text-2xl">
                        <span class="grid w-9 h-9 place-items-center rounded-md bg-brand text-white"><Icon d=ic::GIFT cls="w-5 h-5"/></span>
                        "Exclusive Combo Deals"
                    </h2>
                    <a href="/category/combo" class=BTN>"View All Combos →"</a>
                </div>
                <div class="grid grid-cols-2 gap-4 md:grid-cols-4">
                    {items.into_iter().take(4).map(|p| {
                        let pct = format!("Save {}%", p.save_pct());
                        let id = p.id.clone();
                        view! {
                            <div class="group relative rounded-lg bg-white p-2">
                                {(p.save() > 0).then(|| view! { <span class="absolute left-2 top-2 z-10 rounded bg-green-600 px-1.5 py-0.5 text-[11px] font-semibold text-white">{pct}</span> })}
                                <span class="absolute right-2 top-2 z-10 rounded bg-brand px-1.5 py-0.5 text-[11px] font-semibold text-white">"Combo Offer"</span>
                                <a href=format!("/products/{}", p.slug)><ProductImg p=p.clone() badge=false/></a>
                                <p class="mt-2 px-1 font-medium">{p.name.clone()}</p>
                                <div class="px-1"><Price p=p.clone()/></div>
                                <button class=format!("{BTN} mt-3 w-full") on:click=move |_| cart.add(&id, 1)>"Add To Cart"</button>
                            </div>
                        }
                    }).collect_view()}
                </div>
            </div>
        </section>
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let catalog = use_catalog();
    move || {
        let all = catalog.products();
        let best: Vec<_> = all.iter().filter(|p| p.best_seller).take(4).cloned().collect();
        let mut cooking = by_category(&all, "oil");
        cooking.extend(by_category(&all, "spices"));
        view! {
            <Hero/>
            <FeaturedCategories/>
            <section class="mx-auto max-w-7xl px-4 py-6">
                <SectionHead title="Top Selling Products" href="/category/all"/>
                <div class="grid gap-5 md:grid-cols-2">{best.into_iter().map(|p| view! { <BigCard p/> }).collect_view()}</div>
            </section>
            <section class="mx-auto max-w-7xl px-4 py-6">
                <SectionHead title="Our Brands"/>
                <div class="grid grid-cols-2 gap-4 md:grid-cols-4">
                    {catalog.brands().into_iter().take(8).map(|b| view! {
                        <div class="flex h-28 items-center justify-center gap-3 rounded-lg border border-gray-200 bg-white text-xl font-bold text-forest">
                            {if b.image.is_empty() { b.name.clone().into_any() } else { view! { <img src=b.image.clone() alt=b.name.clone() class="max-h-20 object-contain"/> }.into_any() }}
                        </div>
                    }).collect_view()}
                </div>
            </section>
            <ProductRow title="All Natural Honey" href="/category/honey" items=by_category(&all, "honey")/>
            <ComboDeals items=by_category(&all, "combo")/>
            <ProductRow title="Premium Dates" href="/category/dates" items=by_category(&all, "dates")/>
            <ProductRow title="Cooking Essentials" href="/category/oil" items=cooking/>
            <ProductRow title="Organic Certified" href="/category/certified" items=by_category(&all, "certified")/>
            <section class="mx-auto max-w-7xl px-4 py-6">
                <SectionHead title="Just For You"/>
                <ProductGrid items=all/>
            </section>
        }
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
    let arrow = "absolute top-1/2 z-10 -translate-y-1/2 grid w-8 h-8 place-items-center rounded-full bg-white/90 text-gray-600 shadow hover:text-brand";
    let tab_cls = move |i: u8| if tab.get() == i {
        "rounded-md bg-brand px-5 py-2.5 text-sm font-semibold text-white"
    } else {
        "rounded-md bg-gray-100 px-5 py-2.5 text-sm font-semibold text-gray-600 hover:text-brand"
    };
    let main_pic = {
        let pics = pics.clone();
        let p = p.clone();
        move || match pics.get(thumb.get()) {
            Some(u) => view! { <img src=u.clone() alt=p.name.clone() class="aspect-square w-full rounded-lg object-cover"/> }.into_any(),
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
            <div class="grid gap-8 rounded-xl bg-white p-4 md:grid-cols-2 md:p-8">
                <div class="flex gap-4">
                    {(pics.len() > 1).then(|| view! {
                        <div class="flex w-16 flex-col gap-3 md:w-20">
                            {pics.iter().enumerate().map(|(i, u)| view! {
                                <button aria-label=format!("Image {}", i + 1) on:click=move |_| thumb.set(i)
                                    class=move || format!("aspect-square overflow-hidden rounded-md border-2 {}", if thumb.get() == i { "border-brand" } else { "border-gray-200" })>
                                    <img src=u.clone() alt="" class="h-full w-full object-cover"/>
                                </button>
                            }).collect_view()}
                        </div>
                    })}
                    <div class="group relative flex-1 rounded-lg border">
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
                                <span class="rounded bg-green-600 px-1.5 py-0.5 text-xs font-semibold text-white">{format!("Save {}%", (old - pr) * 100 / old)}</span>
                            })
                        }}
                    </div>
                    {move || (!in_stock()).then(|| view! { <p class="mt-2 text-sm font-semibold text-red-600">"Out of stock"</p> })}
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
                                                class=move || if chosen.read().get(&n1) == Some(&l1) { "rounded-md border-2 border-brand px-3 py-1.5 text-sm font-semibold text-brand" } else { "rounded-md border border-gray-300 px-3 py-1.5 text-sm hover:border-brand" }
                                                on:click=move |_| chosen.update(|c| { c.insert(n2.clone(), l2.clone()); })
                                            >{v.label.clone()}</button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        }
                    }).collect_view()}
                    <div class="flex items-center gap-6">
                        <span class="text-sm">"Quantity:"</span>
                        <QtyStepper value=qty.into() on_set=move |n| qty.set(n.max(1))/>
                    </div>
                    <div class="mt-5 grid gap-3 sm:grid-cols-2">
                        <button class=format!("{BTN} py-3 disabled:opacity-50") disabled=move || !in_stock() on:click=move |_| { add(); }>
                            <Icon d=ic::BAG cls="w-4 h-4"/>"ADD TO CART"
                        </button>
                        <button
                            class="rounded-md bg-forest py-3 text-sm font-semibold text-white hover:bg-black disabled:opacity-50"
                            disabled=move || !in_stock()
                            on:click=move |_| if add() { navigate("/checkout", Default::default()) }
                        >"BUY NOW"</button>
                        <a href="https://wa.me/8801000000000" target="_blank" rel="noopener" class="flex items-center justify-center gap-2 rounded-md bg-green-600 py-3 text-sm font-semibold text-white hover:bg-green-700">
                            <Icon d=ic::CHAT cls="w-4 h-4"/>"Order On WhatsApp"
                        </a>
                        <a href="tel:+8801000000000" class="flex items-center justify-center gap-2 rounded-md bg-indigo-800 py-3 text-sm font-semibold text-white hover:bg-indigo-900">
                            <Icon d=ic::PHONE cls="w-4 h-4"/>"Call For Order"
                        </a>
                    </div>
                    <Show when=move || !error.read().is_empty()><p class="mt-3 text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                    {(!p.brand.is_empty()).then(|| view! {
                        <div class="mt-5 inline-flex items-center gap-2 rounded-md border px-3 py-2 text-sm">"Brand:" <b class="text-forest">{p.brand.clone()}</b></div>
                    })}
                </div>
            </div>

            <div class="mt-6 flex gap-3 rounded-xl bg-white p-3">
                <button class=move || tab_cls(0) on:click=move |_| tab.set(0)>"Description"</button>
                <button class=move || tab_cls(1) on:click=move |_| tab.set(1)>
                    "Customer Reviews (" {p.reviews} ")"
                </button>
            </div>
            <div class="mt-3 rounded-xl bg-white p-4 md:p-8">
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
        <ProductRow title="Related Products" href="/category/all" link_text="More Products" items=related autoplay=true/>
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

    let input = "w-full rounded-md border border-gray-300 px-3 py-2.5 text-sm outline-none focus:border-brand";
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
                                    <div class="h-1.5 flex-1 rounded bg-gray-200"><div class="h-full rounded bg-brand" style=format!("width:{}%", pct[i])></div></div>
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
                        <button type="submit" disabled=move || send.pending().get() class="rounded-md bg-ink px-6 py-3 text-sm font-semibold text-white hover:bg-black disabled:opacity-60">"SUBMIT REVIEW"</button>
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
                                {r.images.into_iter().map(|u| view! { <img src=u alt="Review photo" class="w-16 h-16 rounded object-cover"/> }).collect_view()}
                            </div>
                        </div>
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn CategoryPage() -> impl IntoView {
    let params = use_params_map();
    let catalog = use_catalog();
    move || {
        let slug = params.read().get("slug").unwrap_or_default();
        let name = category_name(&catalog.cats(), &slug);
        let items = by_category(&catalog.products(), &slug);
        view! {
            <Title text=format!("{name} — Amar Bazar")/>
            <Breadcrumb label=name.clone()/>
            <section class="mx-auto max-w-7xl px-4 pb-6">
                <h1 class="mb-5 text-2xl font-bold">{name} <span class="text-base font-normal text-gray-500">" (" {items.len()} " items)"</span></h1>
                {if items.is_empty() {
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
    move || {
        let q = query.read().get("q").unwrap_or_default();
        let items = search(&catalog.products(), &q);
        view! {
            <Breadcrumb label=format!("Search: {q}")/>
            <section class="mx-auto max-w-7xl px-4 pb-6">
                {if items.is_empty() {
                    view! { <p class="py-20 text-center text-gray-500">"কোনো পণ্য পাওয়া যায়নি।"</p> }.into_any()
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
    use crate::model::Shipping;
    let cart = use_cart();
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
    let shipping = move || crate::rules::delivery_fee(&district.get());
    let discount = move || crate::rules::coupon_discount(&coupon.get(), cart.total());
    let input = "w-full rounded-md border border-gray-300 px-3 py-2.5 outline-none focus:border-brand";

    let place = Action::new(|i: &OrderInput| place_order(i.clone()));
    Effect::new(move |_| match place.value().get() {
        Some(Ok(o)) => {
            cart.items.set(vec![]);
            done.set(Some(o.order_id));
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
        } else {
            ""
        };
        error.set(err.into());
        if !err.is_empty() {
            return;
        }
        let items = cart
            .items
            .get()
            .into_iter()
            .map(|(k, q)| {
                let (pid, vid) = k.split_once('|').unwrap_or((&k, ""));
                CartLine { product_id: pid.to_string(), variant_id: vid.to_string(), quantity: q as i64 }
            })
            .collect();
        place.dispatch(OrderInput {
            items,
            shipping: Shipping { full_name: name.get(), phone: phone.get(), email: email.get(), address: address.get(), district: district.get(), thana: thana.get() },
            notes: notes.get(),
            coupon_code: coupon.get(),
        });
    };

    view! {
        <Title text="Checkout — Amar Bazar"/>
        <Breadcrumb label="Checkout".to_string()/>
        <Show
            when=move || done.get().is_none()
            fallback=move || view! {
                <div class="mx-auto max-w-xl px-4 py-20 text-center">
                    <div class="text-6xl">"✅"</div>
                    <h1 class="mt-4 text-2xl font-bold">"অর্ডার সফল হয়েছে!"</h1>
                    <p class="mt-2 text-gray-600">"অর্ডার আইডি: "<b class="font-mono">{done.get().unwrap_or_default()}</b></p>
                    <p class="mt-1 text-gray-600">"আমাদের প্রতিনিধি শীঘ্রই আপনাকে কল করে অর্ডার কনফার্ম করবেন।"</p>
                    <div class="mt-6 flex justify-center gap-3">
                        <a href="/track-order" class=BTN_OUT>"Track Order"</a>
                        <a href="/" class=BTN>"Continue Shopping"</a>
                    </div>
                </div>
            }
        >
            <form on:submit=submit class="mx-auto grid max-w-7xl gap-6 px-4 pb-6 md:grid-cols-[3fr_2fr]">
                <div class="rounded-xl bg-white p-5 md:p-8">
                    <h2 class="mb-5 text-lg font-bold">"অর্ডার করতে নিচের তথ্যগুলো দিন"</h2>
                    <div class="grid gap-4 sm:grid-cols-2">
                        <label class="block"><span class="mb-1 block text-sm">"আপনার নাম *"</span><input class=input bind:value=name autocomplete="name"/></label>
                        <label class="block"><span class="mb-1 block text-sm">"মোবাইল নম্বর *"</span><input class=input bind:value=phone type="tel" inputmode="numeric" autocomplete="tel" placeholder="01XXXXXXXXX"/></label>
                        <label class="block sm:col-span-2"><span class="mb-1 block text-sm">"সম্পূর্ণ ঠিকানা *"</span><textarea class=input rows="3" bind:value=address autocomplete="street-address"></textarea></label>
                        <label class="block"><span class="mb-1 block text-sm">"জেলা * (ঢাকা ৳70, বাইরে ৳130)"</span><input class=input bind:value=district list="districts"/></label>
                        <datalist id="districts">
                            {["Dhaka", "Chattogram", "Gazipur", "Narayanganj", "Sylhet", "Rajshahi", "Khulna", "Barishal", "Rangpur", "Mymensingh", "Cumilla", "Bogura"].map(|d| view! { <option value=d></option> })}
                        </datalist>
                        <label class="block"><span class="mb-1 block text-sm">"থানা / এলাকা"</span><input class=input bind:value=thana/></label>
                        <label class="block"><span class="mb-1 block text-sm">"ইমেইল (ঐচ্ছিক)"</span><input class=input type="email" bind:value=email autocomplete="email"/></label>
                        <label class="block"><span class="mb-1 block text-sm">"কুপন কোড"</span><input class=input bind:value=coupon/></label>
                        <label class="block sm:col-span-2"><span class="mb-1 block text-sm">"নোট (ঐচ্ছিক)"</span><input class=input bind:value=notes/></label>
                    </div>
                </div>
                <div class="h-fit rounded-xl bg-white p-5 md:p-8">
                    <h2 class="mb-4 text-lg font-bold">"Order Summary"</h2>
                    {move || cart.lines().into_iter().map(|(_, p, q)| view! {
                        <div class="flex justify-between gap-3 border-b py-2 text-sm"><span>{p.name.clone()} " × " {q}</span><b>{tk(p.price * q as i64)}</b></div>
                    }).collect_view()}
                    <div class="mt-3 space-y-1 text-sm">
                        <div class="flex justify-between"><span>"Subtotal"</span><span>{move || tk(cart.total())}</span></div>
                        <div class="flex justify-between"><span>"Delivery"</span><span>{move || tk(shipping())}</span></div>
                        <Show when=move || { discount() > 0 }><div class="flex justify-between text-green-700"><span>"Discount"</span><span>"-"{move || tk(discount())}</span></div></Show>
                        <div class="flex justify-between border-t pt-2 text-base font-bold"><span>"Total"</span><span class="text-brand">{move || tk(cart.total() + shipping() - discount())}</span></div>
                    </div>
                    <p class="mt-3 rounded bg-orange-50 px-3 py-2 text-sm">"💵 Cash on Delivery"</p>
                    <Show when=move || !error.read().is_empty()><p class="mt-3 text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                    <button type="submit" disabled=move || place.pending().get() class=format!("{BTN} mt-4 w-full py-3 disabled:opacity-60")>"অর্ডার কনফার্ম করুন"</button>
                </div>
            </form>
        </Show>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <div class="mx-auto max-w-xl px-4 py-24 text-center">
            <div class="text-6xl">"🧺"</div>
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
