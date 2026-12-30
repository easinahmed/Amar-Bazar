use crate::app::use_cart;
use crate::content::use_content;
use crate::data::*;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

/// Lucide icon paths (24x24, stroke).
pub mod ic {
    pub const SEARCH: &str = "M21 21l-4.3-4.3M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16z";
    pub const USER: &str = "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z";
    pub const HEART: &str = "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z";
    pub const CART: &str = "M8 22a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM19 22a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM2.05 2.05h2l2.66 12.42a2 2 0 0 0 2 1.58h9.78a2 2 0 0 0 1.95-1.57l1.65-7.43H5.12";
    pub const PIN: &str = "M20 10c0 4.99-5.54 10.19-7.4 11.8a1 1 0 0 1-1.2 0C9.54 20.19 4 14.99 4 10a8 8 0 0 1 16 0M12 13a3 3 0 1 0 0-6 3 3 0 0 0 0 6z";
    pub const MENU: &str = "M4 6h16M8 12h12M4 18h16";
    pub const DOWN: &str = "m6 9 6 6 6-6";
    pub const LEFT: &str = "m15 18-6-6 6-6";
    pub const RIGHT: &str = "m9 18 6-6-6-6";
    pub const BAG: &str = "M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4zM3 6h18M16 10a4 4 0 0 1-8 0";
    pub const PHONE: &str = "M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z";
    pub const CHAT: &str = "M7.9 20A9 9 0 1 0 4 16.1L2 22Z";
    pub const UP: &str = "m5 12 7-7 7 7M12 19V5";
    pub const X: &str = "M18 6 6 18M6 6l12 12";
    pub const TRASH: &str = "M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2";
    pub const GIFT: &str = "M20 12v10H4V12M2 7h20v5H2zM12 22V7M12 7H7.5a2.5 2.5 0 0 1 0-5C11 2 12 7 12 7zM12 7h4.5a2.5 2.5 0 0 0 0-5C13 2 12 7 12 7z";
    pub const ARROW: &str = "M5 12h14M12 5l7 7-7 7";
    pub const FLAME: &str = "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.07-2.14-.22-4.05 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.15.43-2.29 1-3 0 .5.5 2.5 2.5 3z";
    pub const HOME: &str = "M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z";
}

pub const BTN: &str = "inline-flex items-center justify-center gap-1.5 bg-brand px-4 py-2 text-sm font-semibold text-white transition hover:bg-brand-dark active:scale-95";
pub const BTN_OUT: &str = "inline-flex items-center justify-center gap-1.5 border border-brand px-4 py-2 text-sm font-semibold text-brand transition hover:bg-brand hover:text-white active:scale-95";

#[component]
pub fn Icon(d: &'static str, #[prop(default = "w-6 h-6")] cls: &'static str) -> impl IntoView {
    view! {
        <svg class=cls viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d=d/>
        </svg>
    }
}

#[component]
pub fn Logo() -> impl IntoView {
    let content = use_content();
    view! {
        <a href="/" class="flex items-center gap-2 shrink-0">
            {move || {
                let img = content.get("global.store.logo_image");
                if img.is_empty() {
                    view! {
                        <span class="grid place-items-center w-10 h-10 bg-brand text-white">
                            <Icon d=ic::HOME cls="w-6 h-6"/>
                        </span>
                    }.into_any()
                } else {
                    view! { <img src=img alt="" class="h-10 w-auto object-contain"/> }.into_any()
                }
            }}
            <span class="leading-[1.05] font-bold text-brand text-lg tracking-wide">
                {move || {
                    let name = content.get("global.store.shop_name").to_uppercase();
                    let mut words = name.split_whitespace();
                    let first = words.next().unwrap_or_default().to_string();
                    let rest = words.collect::<Vec<_>>().join(" ");
                    view! { {first}<br/>{rest} }
                }}
            </span>
        </a>
    }
}

/// Percent-encode a search query for the URL.
pub fn encode(q: &str) -> String {
    q.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[component]
fn SearchBox(#[prop(default = "")] cls: &'static str) -> impl IntoView {
    let q = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    let catalog = use_catalog();
    let content = use_content();
    let results = Memo::new(move |_| q.with(|q| search(&catalog.products(), q).into_iter().take(8).collect::<Vec<_>>()));
    let navigate = use_navigate();
    let close = move || {
        open.set(false);
        q.set(String::new());
    };
    view! {
        <form
            class=format!("relative w-full {cls}")
            on:submit=move |ev| {
                ev.prevent_default();
                let url = format!("/search?q={}", encode(&q.get()));
                close();
                navigate(&url, Default::default());
            }
        >
            <input
                bind:value=q
                type="search"
                placeholder=move || content.get("global.header.search_placeholder")
                autocomplete="off"
                aria-label="Search products"
                on:focus=move |_| open.set(true)
                on:input=move |_| open.set(true)
                on:blur=move |_| open.set(false)
                on:keydown=move |ev| if ev.key() == "Escape" { open.set(false) }
                class="w-full bg-gray-100 py-2.5 pl-4 pr-11 text-sm outline-none ring-brand/40 focus:ring-2"
            />
            <button type="submit" aria-label="Search" class="absolute right-3 top-1/2 -translate-y-1/2 text-ink">
                <Icon d=ic::SEARCH cls="w-5 h-5"/>
            </button>
            <Show when=move || { open.get() && !q.with(|q| q.trim().is_empty()) }>
                <div class="absolute left-0 right-0 top-full z-50 mt-1 max-h-[400px] overflow-y-auto border bg-white shadow-xl">
                    {move || {
                        let found = results.get();
                        if found.is_empty() {
                            return view! { <p class="px-4 py-6 text-center text-sm text-gray-500">{content.get("global.header.no_results")}</p> }.into_any();
                        }
                        found.into_iter().map(|p| view! {
                            <a
                                href=format!("/products/{}", p.slug)
                                // Keep input focus so blur doesn't hide the list before the click lands.
                                on:mousedown=|ev| ev.prevent_default()
                                on:click=move |_| close()
                                class="flex items-center gap-3 border-b px-3 py-3 last:border-0 hover:bg-orange-50"
                            >
                                <span class="w-12 shrink-0"><ProductImg p=p.clone() size="text-2xl" badge=false/></span>
                                <span class="min-w-0">
                                    <span class="block truncate text-[15px] font-medium text-ink">{p.name.clone()}</span>
                                    <span class="flex items-baseline gap-2 text-sm font-bold">
                                        <span class="text-brand">{tk(p.price)}</span>
                                        {(p.save() > 0).then(|| view! { <del class="text-xs text-gray-400">{format!("{}.00", tk(p.original_price))}</del> })}
                                    </span>
                                    <span class="block text-xs text-gray-500">{p.brand.clone()}</span>
                                </span>
                            </a>
                        }).collect_view().into_any()
                    }}
                </div>
            </Show>
        </form>
    }
}

#[component]
fn HeadLink(href: &'static str, d: &'static str, label: String) -> impl IntoView {
    view! {
        <a href=href class="flex flex-col items-center gap-0.5 text-ink hover:text-brand">
            <Icon d=d/>
            <span class="hidden md:block text-[13px]">{label}</span>
        </a>
    }
}

#[component]
pub fn Header() -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    view! {
        <header class="sticky top-0 z-40 bg-white shadow-sm">
            <div class="mx-auto max-w-7xl px-4 py-3 flex items-center gap-4 md:gap-8">
                <Logo/>
                <SearchBox cls="hidden md:block max-w-md mx-auto"/>
                <nav class="ml-auto flex items-center gap-4 md:gap-6">
                    <span class="hidden sm:contents">
                        <HeadLink href="/track-order" d=ic::PIN label=content.get("global.header.track_order")/>
                    </span>
                    <HeadLink href="/account" d=ic::USER label=content.get("global.header.account")/>
                    <HeadLink href="/wishlist" d=ic::HEART label=content.get("global.header.wishlist")/>
                    <button on:click=move |_| cart.open.set(true) class="relative flex flex-col items-center gap-0.5 text-ink hover:text-brand">
                        <Icon d=ic::CART/>
                        {move || (cart.count() > 0).then(|| view! {
                            <span class="absolute -top-1.5 right-0 md:right-1 grid place-items-center min-w-4 h-4 px-1 bg-brand text-[10px] text-white">
                                {cart.count()}
                            </span>
                        })}
                        <span class="hidden md:block text-[13px]">{content.get("global.header.cart")}</span>
                    </button>
                    <HeadLink href="/category/all" d=ic::MENU label=content.get("global.header.more")/>
                </nav>
            </div>
            <div class="md:hidden px-4 pb-3"><SearchBox/></div>
            <CategoryNav/>
        </header>
    }
}

#[component]
fn CategoryNav() -> impl IntoView {
    let content = use_content();
    let item = "flex items-center gap-1 whitespace-nowrap px-3 py-3 text-[15px] text-white/95 hover:text-brand";
    let catalog = use_catalog();
    // Navbar sections: "combos" categories sit right after the Combos link, "featured"
    // ones are pulled forward and highlighted, the rest follow in sort order.
    let ordered = move || {
        let mut cats: Vec<_> = catalog.cats().into_iter().filter(|c| c.show_in_nav).collect();
        let rank = |c: &Category| match c.navbar_section.as_str() {
            "combos" => 0,
            "featured" => 1,
            _ => 2,
        };
        cats.sort_by_key(rank);
        cats
    };
    view! {
        <div class="bg-forest">
            <ul class="no-scrollbar mx-auto max-w-7xl px-2 flex overflow-x-auto md:overflow-visible">
                <li><a class=item href="/category/offer">{content.get("global.header.offer_zone")}</a></li>
                <li><a class=item href="/category/combo">{content.get("global.header.combos")}</a></li>
                {move || ordered().into_iter().map(|c| {
                    let href = format!("/category/{}", c.slug);
                    let has_subs = !c.subcategories.is_empty();
                    let cls = if c.navbar_section == "featured" {
                        "flex items-center gap-1 whitespace-nowrap px-3 py-3 text-[15px] font-bold text-brand hover:text-white"
                    } else {
                        item
                    };
                    view! {
                        <li class="relative group">
                            <a class=cls href=href.clone()>
                                {c.name.clone()}
                                {has_subs.then(|| view! { <Icon d=ic::DOWN cls="w-4 h-4"/> })}
                            </a>
                            {has_subs.then(|| view! {
                                <div class="absolute left-0 top-full z-50 hidden md:group-hover:block min-w-48 bg-white py-2 shadow-lg">
                                    {c.subcategories.iter().map(|s| view! {
                                        <a href=format!("{}?sub={}", href, encode(s)) class="block px-4 py-2 text-sm text-ink hover:bg-orange-50 hover:text-brand">{s.clone()}</a>
                                    }).collect_view()}
                                </div>
                            })}
                        </li>
                    }
                }).collect_view()}
                <li><a class=item href="/category/certified">{content.get("global.header.certified")}</a></li>
            </ul>
        </div>
    }
}

#[component]
pub fn ProductImg(p: Product, #[prop(default = "text-7xl")] size: &'static str, #[prop(default = true)] badge: bool) -> impl IntoView {
    let _ = badge;
    // No badge here: cards already carry one "Save X%" badge; this used to add a
    // second red "tk DISCOUNT" box under it on every discounted product.
    view! {
        <div class=format!("relative w-full aspect-square {} grid place-items-center overflow-hidden", tint(&p.category))>
            {match p.image() {
                Some(u) => view! { <img src=u.to_string() alt=p.name.clone() loading="lazy" class="h-full w-full object-cover transition duration-300 group-hover:scale-105"/> }.into_any(),
                None => view! { <span class=format!("{size} select-none font-bold text-brand/60")>{placeholder_letter(&p.name)}</span> }.into_any(),
            }}
        </div>
    }
}

#[component]
pub fn Price(p: Product, #[prop(default = "text-base")] size: &'static str) -> impl IntoView {
    view! {
        <div class=format!("flex items-baseline gap-2 font-bold {size}")>
            <span class="text-brand">{tk(p.price)}</span>
            {(p.save() > 0).then(|| view! { <del class="text-gray-400 font-semibold text-[0.85em]">{tk(p.original_price)}</del> })}
        </div>
    }
}

/// Products with options need a choice first, so their buttons open the product page.
fn add_or_open(cart: crate::app::Cart, id: &str, has_variants: bool, slug: &str) {
    if has_variants {
        let _ = window().location().set_href(&format!("/products/{slug}"));
    } else {
        cart.add(id, 1);
    }
}

/// Grid / carousel card.
#[component]
pub fn ProductCard(p: Product) -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    let href = format!("/products/{}", p.slug);
    let id = p.id.clone();
    let tag = p.tag();
    let has_variants = !p.variants.is_empty();
    let out = p.stock <= 0;
    let slug = p.slug.clone();
    view! {
        <div class="group relative flex flex-col border border-gray-200 bg-white p-2 transition hover:shadow-lg">
            {(!tag.is_empty()).then(|| view! {
                <span class="absolute left-3 top-3 z-10 bg-brand px-1.5 py-0.5 text-[11px] font-semibold text-white">{tag}</span>
            })}
            {(p.save_pct() > 0).then(|| view! {
                <span class="absolute right-3 top-3 z-10 bg-green-600 px-1.5 py-0.5 text-[11px] font-semibold text-white">{format!("Save {}%", p.save_pct())}</span>
            })}
            <a href=href.clone()><ProductImg p=p.clone()/></a>
            <crate::wishlist::WishlistHeart id=p.id.clone()/>
            <a href=href class="mt-3 line-clamp-2 min-h-12 px-1 font-medium leading-6 hover:text-brand">{p.name.clone()}</a>
            <div class="px-1 mt-1"><Price p=p.clone()/></div>
            <button class=format!("{BTN_OUT} mt-3 w-full disabled:opacity-50") disabled=out on:click=move |_| add_or_open(cart, &id, has_variants, &slug)>
                <Icon d=ic::CART cls="w-4 h-4"/>{if out { content.get("shop.labels.out_of_stock") } else { content.get("shop.labels.add_to_cart") }}
            </button>
        </div>
    }
}

/// Wide "Top Selling" card.
#[component]
pub fn BigCard(p: Product) -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    let navigate = use_navigate();
    let href = format!("/products/{}", p.slug);
    let (id, id2) = (p.id.clone(), p.id.clone());
    let tag = p.tag();
    let has_variants = !p.variants.is_empty();
    let out = p.stock <= 0;
    let (slug, slug2) = (p.slug.clone(), p.slug.clone());
    view! {
        <div class="group relative grid grid-cols-[2fr_3fr] items-center gap-4 bg-white p-4 md:gap-8 md:p-6">
            {(!tag.is_empty()).then(|| view! {
                <span class="absolute right-0 top-0 flex items-center gap-1 bg-red-500 px-2 py-1 text-xs font-semibold text-white">
                    <Icon d=ic::FLAME cls="w-3.5 h-3.5"/>{tag}
                </span>
            })}
            <a href=href.clone()><ProductImg p=p.clone() size="text-8xl"/></a>
            <div>
                <a href=href class="text-lg font-semibold hover:text-brand md:text-xl">{p.name.clone()}</a>
                <div class="mt-2"><Price p=p.clone() size="text-lg"/></div>
                {(p.save() > 0).then(|| view! {
                    <span class="mt-2 inline-block bg-lime-400 px-2 py-0.5 text-xs font-semibold">"Save " {tk(p.save())}</span>
                })}
                <div class="mt-5 flex flex-wrap gap-2">
                    <button class=format!("{BTN_OUT} disabled:opacity-50") disabled=out on:click=move |_| add_or_open(cart, &id, has_variants, &slug)>
                        <Icon d=ic::CART cls="w-4 h-4"/>{if out { content.get("shop.labels.out_of_stock") } else { content.get("shop.labels.add_to_cart") }}
                    </button>
                    <button class=format!("{BTN} disabled:opacity-50") disabled=out on:click=move |_| { add_or_open(cart, &id2, has_variants, &slug2); if !has_variants { navigate("/checkout", Default::default()); } }>
                        <Icon d=ic::CART cls="w-4 h-4"/>{content.get("shop.labels.buy_now")}
                    </button>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn SectionHead(
    title: String,
    #[prop(optional, into)] href: Option<String>,
    #[prop(optional, into)] link_text: String,
) -> impl IntoView {
    let content = use_content();
    let link_text = if link_text.is_empty() { content.get("shop.labels.see_all") } else { link_text };
    view! {
        <div class="mb-5 flex items-end justify-between border-b border-gray-200">
            <h2 class="relative pb-2 text-xl font-bold md:text-2xl after:absolute after:-bottom-px after:left-0 after:h-1 after:w-10 after:bg-brand">
                {title}
            </h2>
            {href.filter(|h| !h.is_empty()).map(|h| view! {
                <a href=h class="mb-2 flex items-center gap-1 text-sm font-semibold text-brand underline underline-offset-4">
                    {link_text.clone()} <Icon d=ic::ARROW cls="w-4 h-4"/>
                </a>
            })}
        </div>
    }
}

/// Horizontal scroller with arrow buttons.
#[component]
pub fn Carousel(children: Children, #[prop(optional)] autoplay: bool) -> impl IntoView {
    let track = NodeRef::<leptos::html::Div>::new();
    let paused = RwSignal::new(false);
    let go = move |dx: f64| {
        if let Some(el) = track.get() {
            el.scroll_by_with_x_and_y(dx * el.client_width() as f64 * 0.8, 0.0);
        }
    };
    if autoplay {
        // Browser-only: advance one page every 4s, wrap to start at the end, pause on hover.
        Effect::new(move |_| {
            set_interval(
                move || {
                    if paused.get_untracked() {
                        return;
                    }
                    if let Some(el) = track.get_untracked() {
                        if el.scroll_left() + el.client_width() >= el.scroll_width() - 5 {
                            el.scroll_to_with_x_and_y(0.0, 0.0);
                        } else {
                            el.scroll_by_with_x_and_y(el.client_width() as f64 * 0.8, 0.0);
                        }
                    }
                },
                std::time::Duration::from_secs(4),
            );
        });
    }
    let arrow = "absolute top-1/2 z-10 hidden -translate-y-1/2 place-items-center w-9 h-9 bg-brand text-white shadow md:grid hover:bg-brand-dark";
    view! {
        <div class="relative" on:mouseenter=move |_| paused.set(true) on:mouseleave=move |_| paused.set(false)>
            <button aria-label="Previous" class=format!("{arrow} -left-4") on:click=move |_| go(-1.0)><Icon d=ic::LEFT cls="w-5 h-5"/></button>
            <div node_ref=track class="no-scrollbar flex snap-x gap-4 overflow-x-auto pb-2">{children()}</div>
            <button aria-label="Next" class=format!("{arrow} -right-4") on:click=move |_| go(1.0)><Icon d=ic::RIGHT cls="w-5 h-5"/></button>
        </div>
    }
}

#[component]
pub fn ProductRow(
    title: String,
    #[prop(into)] href: String,
    items: Vec<Product>,
    #[prop(optional, into)] link_text: String,
    #[prop(optional)] autoplay: bool,
) -> impl IntoView {
    view! {
        <section class="mx-auto max-w-7xl px-4 py-6">
            <SectionHead title href link_text/>
            <Carousel autoplay>
                {items.into_iter().map(|p| view! {
                    <div class="w-[46%] shrink-0 snap-start sm:w-[31%] lg:w-[19%]"><ProductCard p/></div>
                }).collect_view()}
            </Carousel>
        </section>
    }
}

#[component]
pub fn FloatingCart() -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    view! {
        <button
            on:click=move |_| cart.open.set(true)
            class="fixed right-0 top-1/2 z-30 hidden -translate-y-1/2 overflow-hidden shadow-lg md:block"
        >
            <div class="flex flex-col items-center gap-1 bg-brand px-3 py-2 text-xs text-white">
                <Icon d=ic::BAG cls="w-5 h-5"/>
                {move || format!("{} {}", cart.count(), content.get("shop.labels.items_label"))}
            </div>
            <div class="bg-white px-3 py-1.5 text-sm font-bold text-brand">{move || tk(cart.total())}</div>
        </button>
        <button
            aria-label="Back to top"
            on:click=move |_| window().scroll_to_with_x_and_y(0.0, 0.0)
            class="fixed bottom-24 right-6 z-30 grid w-10 h-10 place-items-center bg-brand text-white shadow-lg hover:bg-brand-dark"
        >
            <Icon d=ic::UP cls="w-5 h-5"/>
        </button>
        // The support chat button lives in crate::support::SupportWidget.
    }
}

#[component]
pub fn QtyStepper(value: Signal<u32>, on_set: impl Fn(u32) + Copy + Send + Sync + 'static) -> impl IntoView {
    let b = "grid w-8 h-8 place-items-center text-lg text-gray-600 hover:text-brand";
    view! {
        <div class="inline-flex items-center border border-gray-300">
            <button class=b aria-label="Decrease" on:click=move |_| on_set(value.get().saturating_sub(1))>"−"</button>
            <span class="w-8 text-center text-sm font-semibold">{move || value.get()}</span>
            <button class=b aria-label="Increase" on:click=move |_| on_set(value.get() + 1)>"+"</button>
        </div>
    }
}

#[component]
pub fn CartDrawer() -> impl IntoView {
    let cart = use_cart();
    let content = use_content();
    view! {
        <div class=move || if cart.open.get() { "fixed inset-0 z-50" } else { "hidden" }>
            <div class="absolute inset-0 bg-black/40" on:click=move |_| cart.open.set(false)></div>
            <aside class="absolute right-0 top-0 flex h-full w-full max-w-sm flex-col bg-white shadow-2xl">
                <div class="flex items-center justify-between border-b px-5 py-4">
                    <h3 class="text-lg font-bold">{content.get("shop.labels.cart_title")}" (" {move || cart.count()} ")"</h3>
                    <button aria-label="Close cart" on:click=move |_| cart.open.set(false)><Icon d=ic::X/></button>
                </div>
                <div class="flex-1 overflow-y-auto px-5">
                    <Show
                        when=move || { cart.count() > 0 }
                        fallback=move || view! {
                            <div class="grid h-full place-items-center text-center text-gray-500">
                                <div><div class="flex justify-center text-gray-300"><Icon d=ic::CART cls="w-16 h-16"/></div><p class="mt-3">{content.get("shop.labels.empty_cart")}</p></div>
                            </div>
                        }
                    >
                        {move || cart.lines().into_iter().map(|(key, p, q)| {
                            let (id, id2) = (StoredValue::new(key.clone()), key);
                            view! {
                            <div class="flex gap-3 border-b py-4">
                                <div class="w-20 shrink-0"><ProductImg p=p.clone() size="text-4xl" badge=false/></div>
                                <div class="flex-1">
                                    <p class="text-sm font-medium leading-5">{p.name.clone()}</p>
                                    <p class="mt-1 text-sm font-bold text-brand">{tk(p.price * q as i64)}</p>
                                    <div class="mt-2 flex items-center justify-between">
                                        <QtyStepper value=Signal::derive(move || q) on_set=move |n| cart.set_qty(&id.get_value(), n)/>
                                        <button aria-label="Remove" class="text-gray-400 hover:text-red-500" on:click=move |_| cart.set_qty(&id2, 0)>
                                            <Icon d=ic::TRASH cls="w-5 h-5"/>
                                        </button>
                                    </div>
                                </div>
                            </div>
                        }}).collect_view()}
                    </Show>
                </div>
                <div class="border-t px-5 py-4">
                    <div class="mb-3 flex justify-between font-bold"><span>{content.get("shop.labels.subtotal")}</span><span class="text-brand">{move || tk(cart.total())}</span></div>
                    <a href="/checkout" on:click=move |_| cart.open.set(false) class=format!("{BTN} w-full py-3")>{content.get("shop.labels.checkout_btn")}</a>
                </div>
            </aside>
        </div>
    }
}

#[component]
pub fn Footer() -> impl IntoView {
    let content = use_content();
    // Column headings come from the CMS; links point at the info pages and
    // category pages (labels stay as they always were).
    let cols: Vec<(String, Vec<(&str, &str)>)> = vec![
        (
            content.get("global.footer.col_information"),
            vec![
                ("About us", "/about"),
                ("Contact us", "/contact"),
                ("Company Information", "/about"),
                ("Our Stories", "/about"),
                ("Terms & Conditions", "/terms"),
                ("Privacy Policy", "/privacy"),
                ("Careers", "/about"),
            ],
        ),
        (
            content.get("global.footer.col_shop_by"),
            vec![
                ("Oil & Ghee", "/category/oil"),
                ("Honey", "/category/honey"),
                ("Dates", "/category/dates"),
                ("Spices", "/category/spices"),
                ("Nuts & Seeds", "/category/nuts"),
                ("Beverage", "/category/beverage"),
            ],
        ),
        (
            content.get("global.footer.col_support"),
            vec![
                ("Support Center", "/support"),
                ("How to Order", "/how-to-order"),
                ("Order Tracking", "/track-order"),
                ("Payment", "/payment-policy"),
                ("Shipping", "/shipping"),
                ("FAQ", "/faq"),
            ],
        ),
        (
            content.get("global.footer.col_policy"),
            vec![
                ("Happy Return", "/refund"),
                ("Refund Policy", "/refund"),
                ("Exchange", "/refund"),
                ("Cancellation", "/terms"),
                ("Pre-Order", "/how-to-order"),
            ],
        ),
    ];
    view! {
        <footer class="mt-10 bg-forest text-white/80">
            <div class="mx-auto grid max-w-7xl gap-8 px-4 py-12 md:grid-cols-[1.5fr_repeat(4,1fr)]">
                <div>
                    <div class="mb-4 [&_span]:text-white"><Logo/></div>
                    <p class="text-sm leading-6">{content.get("global.store.footer_about")}</p>
                    <p class="mt-4 text-sm">{content.get("global.store.address")}</p>
                    {let phone = content.get("global.store.phone"); (!phone.contains('X')).then(|| view! { <p class="text-sm">{phone}</p> })}
                    {let email = content.get("global.store.email"); (!email.ends_with(".example")).then(|| view! { <p class="text-sm">{email}</p> })}
                </div>
                {cols.into_iter().map(|(h, links)| view! {
                    <div>
                        <h4 class="mb-4 font-semibold text-white">{h}</h4>
                        <ul class="space-y-2 text-sm">
                            {links.into_iter().map(|(l, href)| view! { <li><a href=href class="hover:text-brand">{l}</a></li> }).collect_view()}
                        </ul>
                    </div>
                }).collect_view()}
            </div>
            <div class="border-t border-white/10 py-4 text-center text-sm">
                {format!("Copyright © 2026 {}", content.get("global.store.shop_name"))}
            </div>
        </footer>
    }
}
