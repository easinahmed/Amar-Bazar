//! Wishlist: product ids in localStorage (guests and customers alike — simple and
//! it survives sign-in), heart toggle on product cards, /wishlist page.

use crate::data::use_catalog;
use crate::ui::{ic, Icon, ProductCard, BTN};
use leptos::prelude::*;
use leptos_meta::Title;

#[cfg(feature = "hydrate")]
const KEY: &str = "amar_bazar_wishlist";

#[derive(Clone, Copy)]
pub struct Wishlist(pub RwSignal<Vec<String>>);

pub fn use_wishlist() -> Wishlist {
    expect_context::<Wishlist>()
}

fn persist(ids: &[String]) {
    #[cfg(feature = "hydrate")]
    if let Some(s) = window().local_storage().ok().flatten() {
        let _ = s.set_item(KEY, &serde_json::to_string(ids).unwrap_or_else(|_| "[]".into()));
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = ids;
}

impl Wishlist {
    pub fn new() -> Self {
        Self(RwSignal::new(vec![]))
    }
    /// Hydrate from localStorage once (called from App's effect).
    pub fn load(&self) {
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            if let Ok(Some(raw)) = s.get_item(KEY) {
                if let Ok(ids) = serde_json::from_str::<Vec<String>>(&raw) {
                    self.0.set(ids);
                }
            }
        }
    }
    pub fn has(&self, id: &str) -> bool {
        self.0.with(|v| v.iter().any(|x| x == id))
    }
    pub fn toggle(&self, id: &str) {
        self.0.update(|v| match v.iter().position(|x| x == id) {
            Some(i) => {
                v.remove(i);
            }
            None => v.push(id.to_string()),
        });
        persist(&self.0.get_untracked());
    }
    pub fn remove(&self, id: &str) {
        self.0.update(|v| v.retain(|x| x != id));
        persist(&self.0.get_untracked());
    }
}

/// Heart button overlaid on a product card.
#[component]
pub fn WishlistHeart(id: String) -> impl IntoView {
    let wishlist = use_wishlist();
    let id = StoredValue::new(id);
    view! {
        <button
            type="button"
            aria-label="Wishlist"
            class=move || if wishlist.has(&id.get_value()) {
                "absolute right-3 top-12 z-10 grid h-9 w-9 place-items-center bg-brand text-white"
            } else {
                "absolute right-3 top-12 z-10 grid h-9 w-9 place-items-center bg-white text-ink ring-1 ring-gray-200 hover:text-brand"
            }
            on:click=move |ev| {
                ev.prevent_default();
                wishlist.toggle(&id.get_value());
            }
        >
            <Icon d=ic::HEART cls="w-5 h-5"/>
        </button>
    }
}

#[component]
pub fn WishlistPage() -> impl IntoView {
    let wishlist = use_wishlist();
    let catalog = use_catalog();
    // Prune ids of deleted/unpublished products once the catalog is in.
    Effect::new(move |_| {
        if catalog.products.get().is_some() {
            let ids = wishlist.0.get_untracked();
            let kept: Vec<String> = ids.iter().filter(|id| catalog.by_id(id).is_some()).cloned().collect();
            if kept.len() != ids.len() {
                wishlist.0.set(kept.clone());
                persist(&kept);
            }
        }
    });
    let items = move || {
        wishlist
            .0
            .get()
            .iter()
            .filter_map(|id| catalog.by_id(id))
            .collect::<Vec<_>>()
    };
    view! {
        <Title text="Wishlist — Amar Bazar"/>
        <div class="mx-auto max-w-7xl space-y-4 px-4 py-8">
            <h1 class="text-2xl font-bold">"উইশলিস্ট"</h1>
            {move || {
                if catalog.products.get().is_none() {
                    return view! { <p class="py-10 text-center text-gray-500">"…"</p> }.into_any();
                }
                let list = items();
                if list.is_empty() {
                    view! {
                        <div class="space-y-3 bg-white p-8 text-center shadow-sm">
                            <p class="text-gray-500">"উইশলিস্টে এখনো কোনো পণ্য নেই। পণ্যের কার্ডে হার্ট চিহ্নে ক্লিক করে যোগ করুন।"</p>
                            <a href="/category/all" class=BTN>"কেনাকাটা শুরু করুন"</a>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                            {list.into_iter().map(|p| {
                                let id = p.id.clone();
                                view! {
                                    <div class="relative">
                                        <ProductCard p/>
                                        <button
                                            class="absolute left-3 top-3 z-10 bg-white px-2 py-1 text-xs font-semibold text-red-600 ring-1 ring-gray-200 hover:bg-red-50"
                                            on:click=move |_| wishlist.remove(&id)
                                        >"সরান"</button>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}
