//! Admin panel (/admin): staff sign in, then manage orders, products, categories, brands,
//! customers and reviews. Every label is English + Bangla; the switch is kept in localStorage.

mod catalog;
mod cms;
mod combos;
mod conversations;
mod courier;
mod customers;
mod dashboard;
mod finance;
mod homepage;
mod inventory;
mod landing;
mod notifications;
mod orders;
mod print;
mod products;
mod reviews;
mod settings;
mod tasks;
mod team;

pub use catalog::{Brands, Categories};
pub use cms::Cms;
pub use combos::ComboDeals;
pub use conversations::Conversations;
pub use courier::{CourierPage, CourierPanel, FraudPanel};
pub use customers::{CustomerDetailPage, Customers};
pub use dashboard::Dashboard;
pub use finance::FinancePage;
pub use homepage::HomepageSections;
pub use inventory::Inventory;
pub use landing::{LandingEditor, LandingPages};
pub use notifications::NotificationsPage;
pub use orders::{OrderDetailPage, Orders};
pub use print::PrintOrdersPage;
pub use products::{ProductEdit, Products};
pub use reviews::Reviews;
pub use settings::{PaymentSettingsPage, SettingsPage};
pub use tasks::Tasks;
pub use team::Team;

use crate::api::auth::{logout, me};
use crate::model::PublicUser;
use crate::ui::{ic, Icon};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::components::{Outlet, A};
use leptos_router::hooks::use_location;

pub const CARD: &str = " bg-white p-4 shadow-sm ring-1 ring-black/5";
pub const INPUT: &str = "w-full border border-gray-300 bg-white px-3 py-2 text-sm outline-none focus:border-brand focus:ring-2 focus:ring-brand/20";
pub const LABEL: &str = "block text-xs font-semibold text-gray-600 mb-1";
pub const BTN_SM: &str = "inline-flex items-center gap-1 bg-brand px-3 py-1.5 text-xs font-semibold text-white hover:bg-brand-dark disabled:opacity-50";
pub const BTN_GHOST: &str = "inline-flex items-center gap-1 border border-gray-300 bg-white px-3 py-1.5 text-xs font-semibold text-ink hover:border-brand hover:text-brand disabled:opacity-50";
pub const TH: &str = "px-3 py-2 text-left text-xs font-semibold uppercase tracking-wide text-gray-500";
pub const TD: &str = "px-3 py-2 align-middle";

/// true = Bangla.
#[derive(Clone, Copy)]
pub struct Lang(pub RwSignal<bool>);

/// Reactive label in the chosen language.
pub fn t(en: &'static str, bn: &'static str) -> impl Fn() -> &'static str + Copy + Send + Sync + 'static {
    let l = expect_context::<Lang>().0;
    move || if l.get() { bn } else { en }
}

pub fn is_bn() -> bool {
    expect_context::<Lang>().0.get()
}

pub type MeResource = Resource<Result<Option<PublicUser>, ServerFnError>>;

pub fn err_text(e: &ServerFnError) -> String {
    let s = e.to_string();
    s.split_once(": ").map(|(_, m)| m.to_string()).unwrap_or(s)
}

pub fn status_label(s: &str, bn: bool) -> &'static str {
    match (s, bn) {
        ("pending", false) => "Pending",
        ("pending", true) => "অপেক্ষমাণ",
        ("confirmed", false) => "Confirmed",
        ("confirmed", true) => "নিশ্চিত",
        ("Processing", false) => "Processing",
        ("Processing", true) => "প্রসেসিং",
        ("Shipped", false) => "Shipped",
        ("Shipped", true) => "পাঠানো হয়েছে",
        ("Delivered", false) => "Delivered",
        ("Delivered", true) => "ডেলিভারি সম্পন্ন",
        ("Cancelled", false) => "Cancelled",
        ("Cancelled", true) => "বাতিল",
        _ => "—",
    }
}

#[component]
pub fn StatusBadge(#[prop(into)] status: String) -> impl IntoView {
    let color = match status.as_str() {
        "Delivered" => "bg-green-100 text-green-800",
        "Cancelled" => "bg-red-100 text-red-700",
        "Shipped" => "bg-blue-100 text-blue-800",
        _ => "bg-amber-100 text-amber-800",
    };
    let l = expect_context::<Lang>().0;
    view! {
        <span class=format!("inline-block px-2 py-0.5 text-xs font-semibold {color}")>
            {move || status_label(&status, l.get())}
        </span>
    }
}

/// Red line when `msg` is non-empty.
#[component]
pub fn ErrorLine(msg: RwSignal<String>) -> impl IntoView {
    view! {
        <Show when=move || !msg.read().is_empty()>
            <p role="alert" class=" bg-red-50 px-3 py-2 text-sm text-red-700">{move || msg.get()}</p>
        </Show>
    }
}

#[component]
pub fn Loading() -> impl IntoView {
    view! { <p class="py-10 text-center text-sm text-gray-500">{t("Loading…", "লোড হচ্ছে…")}</p> }
}

/// Stat / filter tile: big value, label, optional sub-line. Clickable when `on_click` is set;
/// `active` draws the brand border like the orders tiles.
#[component]
pub fn Tile(
    #[prop(into)] label: Signal<&'static str>,
    #[prop(into)] value: Signal<String>,
    #[prop(optional, into)] sub: Option<Signal<String>>,
    #[prop(optional, into)] active: Signal<bool>,
    #[prop(optional)] on_click: Option<Callback<()>>,
) -> impl IntoView {
    let cls = move || {
        if active.get() {
            "border-2 border-brand bg-white p-3 text-left shadow-sm"
        } else if on_click.is_some() {
            "border border-gray-200 bg-white p-3 text-left shadow-sm hover:border-brand"
        } else {
            "border border-gray-200 bg-white p-3 text-left shadow-sm"
        }
    };
    view! {
        <button class=cls disabled=on_click.is_none() on:click=move |_| if let Some(cb) = on_click { cb.run(()) }>
            <span class="block truncate text-2xl font-bold">{move || value.get()}</span>
            <span class="block text-xs font-semibold text-gray-600">{move || label.get()}</span>
            {sub.map(|sub| view! { <span class="block text-[11px] text-gray-400">{move || sub.get()}</span> })}
        </button>
    }
}

/// Two clicks to confirm, no browser dialog.
#[component]
pub fn ConfirmButton(#[prop(into)] label: Signal<&'static str>, on_confirm: Callback<()>, #[prop(optional)] cls: &'static str) -> impl IntoView {
    let armed = RwSignal::new(false);
    let sure = t("Sure? Click again", "নিশ্চিত? আবার ক্লিক করুন");
    view! {
        <button
            class=if cls.is_empty() { " px-2 py-1 text-xs font-semibold text-red-600 hover:bg-red-50" } else { cls }
            on:click=move |_| if armed.get() { armed.set(false); on_confirm.run(()) } else { armed.set(true) }
            on:blur=move |_| armed.set(false)
        >
            {move || if armed.get() { sure() } else { label.get() }}
        </button>
    }
}

/// Uploads one picked image to Cloudinary through /api/upload; returns its URL.
pub async fn upload_image(file: web_sys::File, folder: &'static str) -> Result<String, String> {
    #[cfg(feature = "hydrate")]
    {
        let fd = web_sys::FormData::new().map_err(|_| "Upload failed".to_string())?;
        fd.append_with_blob_and_filename("file", &file, &file.name()).map_err(|_| "Upload failed".to_string())?;
        let resp = gloo_net::http::Request::post(&format!("/api/upload?folder={folder}"))
            .body(fd)
            .map_err(|e| e.to_string())?
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let v: serde_json::Value = serde_json::from_str(&resp.text().await.unwrap_or_default()).unwrap_or_default();
        if resp.ok() {
            v["url"].as_str().map(str::to_string).ok_or_else(|| "Upload failed".into())
        } else {
            Err(v["message"].as_str().unwrap_or("Upload failed").to_string())
        }
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (file, folder);
        Err("Uploads run in the browser".into())
    }
}

/// Image list with upload + remove. `max` caps how many.
#[component]
pub fn ImagesField(images: Signal<Vec<String>>, set: Callback<Vec<String>>, folder: &'static str, #[prop(default = 8)] max: usize) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let on_pick = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let Some(files) = input.files() else { return };
        let picked: Vec<web_sys::File> = (0..files.length()).filter_map(|i| files.get(i)).collect();
        input.set_value("");
        busy.set(true);
        error.set(String::new());
        leptos::task::spawn_local(async move {
            let mut list = images.get_untracked();
            for f in picked {
                if list.len() >= max {
                    break;
                }
                match upload_image(f, folder).await {
                    Ok(url) => list.push(url),
                    Err(e) => error.set(e),
                }
            }
            set.run(list);
            busy.set(false);
        });
    };
    view! {
        <div class="space-y-2">
            <div class="flex flex-wrap gap-2">
                <For each=move || images.get().into_iter().enumerate() key=|(i, u)| format!("{i}{u}") let:item>
                    <div class="relative h-20 w-20 overflow-hidden ring-1 ring-gray-200">
                        <img src=item.1.clone() class="h-full w-full object-cover" alt=""/>
                        <button
                            type="button"
                            aria-label="Remove"
                            class="absolute right-0.5 top-0.5 grid h-5 w-5 place-items-center bg-black/60 text-white"
                            on:click=move |_| {
                                let mut l = images.get_untracked();
                                l.remove(item.0);
                                set.run(l);
                            }
                        >
                            <Icon d=ic::X cls="w-3 h-3"/>
                        </button>
                    </div>
                </For>
                <Show when=move || { images.get().len() < max }>
                    <label class="grid h-20 w-20 cursor-pointer place-items-center border-2 border-dashed border-gray-300 text-center text-[11px] text-gray-500 hover:border-brand">
                        {move || if busy.get() { "…" } else { "+ Photo" }}
                        <input type="file" accept="image/jpeg,image/png,image/webp" multiple class="hidden" on:change=on_pick/>
                    </label>
                </Show>
            </div>
            <ErrorLine msg=error/>
        </div>
    }
}

pub struct NavItem {
    pub href: &'static str,
    pub en: &'static str,
    pub bn: &'static str,
    pub icon: &'static str,
    /// Hidden from moderators (and enforced again server-side).
    pub admin_only: bool,
}

pub struct NavGroup {
    pub en: &'static str,
    pub bn: &'static str,
    pub items: &'static [NavItem],
}

const fn item(href: &'static str, en: &'static str, bn: &'static str, icon: &'static str) -> NavItem {
    NavItem { href, en, bn, icon, admin_only: false }
}

const fn admin_item(href: &'static str, en: &'static str, bn: &'static str, icon: &'static str) -> NavItem {
    NavItem { href, en, bn, icon, admin_only: true }
}

/// Grouped like the original panel.
pub const NAV_GROUPS: &[NavGroup] = &[
    NavGroup {
        en: "Overview",
        bn: "সারসংক্ষেপ",
        items: &[item("/admin", "Dashboard", "ড্যাশবোর্ড", "M3 3h7v9H3zM14 3h7v5h-7zM14 12h7v9h-7zM3 16h7v5H3z")],
    },
    NavGroup {
        en: "Sales",
        bn: "বিক্রয়",
        items: &[
            item("/admin/orders", "Orders", "অর্ডার", ic::BAG),
            item("/admin/conversations", "Conversations", "কথোপকথন", ic::CHAT),
            item("/admin/customers", "Customers", "কাস্টমার", ic::USER),
            admin_item(
                "/admin/finance",
                "Finance",
                "ফাইন্যান্স",
                "M12 2v20M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
            ),
        ],
    },
    NavGroup {
        en: "Marketing",
        bn: "মার্কেটিং",
        items: &[
            admin_item(
                "/admin/notifications",
                "Notifications",
                "নোটিফিকেশন",
                "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.94 1.94 0 0 0 3.4 0",
            ),
            item(
            "/admin/landing-pages",
            "Landing Pages",
            "ল্যান্ডিং পেজ",
            "M4 4h16v4H4zM4 12h10v8H4zM18 12h2v8h-2z",
            ),
        ],
    },
    NavGroup {
        en: "Team",
        bn: "টিম",
        items: &[
            admin_item(
                "/admin/team",
                "Team",
                "টিম",
                "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM22 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8",
            ),
            item("/admin/tasks", "Tasks", "টাস্ক", "m9 11 3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"),
        ],
    },
    NavGroup {
        en: "Catalog",
        bn: "ক্যাটালগ",
        items: &[
            item("/admin/products", "Products", "পণ্য", "M21 8 12 3 3 8v8l9 5 9-5zM3 8l9 5 9-5M12 13v8"),
            item("/admin/inventory", "Inventory", "ইনভেন্টরি", "M21 8 12 3 3 8v8l9 5 9-5zM3 8l9 5 9-5M12 13v8M7.5 5.5l9 5"),
            item("/admin/combo-deals", "Combo Deals", "কম্বো ডিল", "M20 12v10H4V12M2 7h20v5H2zM12 22V7M12 7H7.5a2.5 2.5 0 0 1 0-5C11 2 12 7 12 7zM12 7h4.5a2.5 2.5 0 0 0 0-5C13 2 12 7 12 7z"),
            item("/admin/categories", "Categories", "ক্যাটাগরি", "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"),
            item("/admin/brands", "Brands", "ব্র্যান্ড", "M20.6 13.4 13.4 20.6a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8zM7.5 7.5h.01"),
            item("/admin/reviews", "Reviews", "রিভিউ", "M12 2l3.1 6.3 6.9 1-5 4.9 1.2 6.8L12 17.8 5.8 21l1.2-6.8-5-4.9 6.9-1z"),
        ],
    },
    NavGroup {
        en: "Content",
        bn: "কনটেন্ট",
        items: &[
            item("/admin/cms", "CMS", "সিএমএস", "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M16 13H8M16 17H8"),
            item("/admin/homepage-sections", "Homepage Sections", "হোমপেজ সেকশন", "M3 3h18v7H3zM3 14h18v7H3z"),
        ],
    },
    NavGroup {
        en: "Operations",
        bn: "অপারেশন",
        items: &[item(
            "/admin/courier",
            "Courier",
            "কুরিয়ার",
            "M1 3h15v13H1zM16 8h4l3 3v5h-7zM5.5 21a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM18.5 21a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z",
        )],
    },
    NavGroup {
        en: "System",
        bn: "সিস্টেম",
        items: &[
            item(
                "/admin/settings",
                "Settings",
                "সেটিংস",
                "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.9 2.9l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.2a1.7 1.7 0 0 0-1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.9-2.9l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.2a1.7 1.7 0 0 0 1.5-1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.9-2.9l.1.1a1.7 1.7 0 0 0 1.9.3h0a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.2a1.7 1.7 0 0 0 1 1.5h0a1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.9 2.9l-.1.1a1.7 1.7 0 0 0-.3 1.9v0a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.2a1.7 1.7 0 0 0-1.4 1z",
            ),
            admin_item("/admin/settings/payments", "Payments", "পেমেন্ট", "M2 8.5h20M2 6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2zM6 15h4"),
        ],
    },
];

#[component]
pub fn AdminLayout() -> impl IntoView {
    let lang = RwSignal::new(false);
    provide_context(Lang(lang));
    Effect::new(move |_| {
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            lang.set(s.get_item("admin_lang").ok().flatten().as_deref() == Some("bn"));
        }
    });
    let me: MeResource = Resource::new(|| (), |_| me());
    provide_context(me);
    view! {
        <Title text="Admin — Amar Bazar"/>
        <div class="min-h-screen bg-gray-50 text-ink">
            // Every resource read below this boundary must sit inside its
            // own Transition in the component that created the resource.
            // A read outside one suspends to here, recreating Shell+page
            // (and their Resources) on resolve: infinite SSR loop.
            <Transition fallback=Loading>
                {move || me.get().map(|r| match r {
                    Ok(Some(u)) if u.is_staff() => view! { <Shell user=u/> }.into_any(),
                    Ok(Some(_)) => view! { <NotStaff/> }.into_any(),
                    _ => view! { <Login/> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn LangSwitch() -> impl IntoView {
    let lang = expect_context::<Lang>().0;
    let set = move |bn: bool| {
        lang.set(bn);
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            let _ = s.set_item("admin_lang", if bn { "bn" } else { "en" });
        }
    };
    let cls = move |on: bool| if on { " px-2 py-1 bg-brand text-white" } else { " px-2 py-1 text-gray-600 hover:text-brand" };
    view! {
        <div class="inline-flex border border-gray-200 bg-white p-0.5 text-xs font-semibold" role="group" aria-label="Language">
            <button class=move || cls(!lang.get()) on:click=move |_| set(false)>"EN"</button>
            <button class=move || cls(lang.get()) on:click=move |_| set(true)>"বাংলা"</button>
        </div>
    }
}

#[component]
fn Shell(user: PublicUser) -> impl IntoView {
    let me = expect_context::<MeResource>();
    let path = use_location().pathname;
    let is_admin = user.role == "admin";
    let visible = move |i: &NavItem| !i.admin_only || is_admin;
    // Longest matching href wins, so /admin/settings/payments does not also light up Settings.
    let active = move |href: &str| {
        let p = path.get();
        let matches = |h: &str| p == h || (h != "/admin" && p.starts_with(&format!("{h}/")));
        matches(href)
            && !NAV_GROUPS.iter().flat_map(|g| g.items.iter()).any(|i| i.href.len() > href.len() && matches(i.href))
    };
    let out = Action::new(|_: &()| logout());
    Effect::new(move |_| {
        if out.value().get().is_some() {
            me.refetch();
        }
    });
    let l = expect_context::<Lang>().0;
    let collapsed = RwSignal::new(false);
    let dark = RwSignal::new(false);
    let palette = RwSignal::new(false);
    let palette_q = RwSignal::new(String::new());
    Effect::new(move |_| {
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            dark.set(s.get_item("admin_dark").ok().flatten().as_deref() == Some("1"));
        }
    });
    let toggle_dark = move |_| {
        dark.update(|d| *d = !*d);
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            let _ = s.set_item("admin_dark", if dark.get_untracked() { "1" } else { "0" });
        }
    };
    #[cfg(feature = "hydrate")]
    {
        use leptos::ev::keydown;
        use leptos::prelude::window_event_listener;
        let _ = window_event_listener(keydown, move |ev| {
            if (ev.meta_key() || ev.ctrl_key()) && ev.key().eq_ignore_ascii_case("k") {
                ev.prevent_default();
                palette.update(|v| *v = !*v);
            } else if ev.key() == "Escape" {
                palette.set(false);
            }
        });
    }
    Effect::new(move |_| {
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            collapsed.set(s.get_item("admin_sidebar").ok().flatten().as_deref() == Some("collapsed"));
        }
    });
    let toggle = move |_| {
        collapsed.update(|c| *c = !*c);
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            let _ = s.set_item("admin_sidebar", if collapsed.get_untracked() { "collapsed" } else { "open" });
        }
    };
    let link = move |i: &'static NavItem, mobile: bool| {
        let href = i.href;
        let cls = move || match (active(href), mobile) {
            (true, false) => "flex items-center gap-3 bg-white/10 px-3 py-2 text-sm font-semibold text-white",
            (false, false) => "flex items-center gap-3 px-3 py-2 text-sm text-white/75 hover:bg-white/5 hover:text-white",
            (true, true) => "shrink-0 bg-brand px-3 py-1.5 text-xs font-semibold text-white",
            (false, true) => "shrink-0 bg-white px-3 py-1.5 text-xs font-semibold text-ink ring-1 ring-gray-200",
        };
        view! {
            <A href=href attr:class=cls attr:title=i.en>
                {(!mobile).then(|| view! { <Icon d=i.icon cls="w-5 h-5 shrink-0"/> })}
                <span class=move || if !mobile && collapsed.get() { "hidden" } else { "" }>{move || if l.get() { i.bn } else { i.en }}</span>
            </A>
        }
    };
    view! {
        <div class=move || if dark.get() { "admin-dark flex min-h-screen" } else { "flex min-h-screen" }>
            <aside class=move || format!("sticky top-0 hidden h-screen shrink-0 flex-col overflow-y-auto bg-forest p-4 md:flex {}", if collapsed.get() { "w-[4.5rem]" } else { "w-60" })>
                <a href="/" class="mb-6 flex items-center gap-2 px-2 text-white">
                    <span class="grid h-9 w-9 shrink-0 place-items-center bg-brand"><Icon d=ic::HOME cls="w-5 h-5"/></span>
                    <span class=move || if collapsed.get() { "hidden" } else { "font-bold leading-tight" }>"Amar Bazar"<br/><span class="text-xs font-normal text-white/60">"Admin"</span></span>
                </a>
                <nav class="flex flex-col gap-4">
                    {NAV_GROUPS.iter().filter(|g| g.items.iter().any(|i| visible(i))).map(|g| view! {
                        <div class="flex flex-col gap-1">
                            <p class=move || if collapsed.get() { "hidden" } else { "px-3 pb-1 text-[11px] font-bold uppercase tracking-wider text-white/40" }>
                                {move || if l.get() { g.bn } else { g.en }}
                            </p>
                            {g.items.iter().filter(|i| visible(i)).map(|i| link(i, false)).collect_view()}
                        </div>
                    }).collect_view()}
                </nav>
                <div class="mt-auto flex flex-col gap-1 pt-6">
                    <a href="/" target="_blank" class="px-3 py-2 text-xs text-white/60 hover:text-white"
                        on:click=move |_| {
                            #[cfg(feature = "hydrate")]
                            if let Some(s) = window().local_storage().ok().flatten() {
                                let until = js_sys::Date::now() + 30.0 * 60.0 * 1000.0;
                                let _ = s.set_item("view_storefront_until", &until.to_string());
                            }
                        }>
                        <span class=move || if collapsed.get() { "hidden" } else { "" }>{t("View store ↗", "স্টোর দেখুন ↗")}</span>
                        <span class=move || if collapsed.get() { "" } else { "hidden" }>"↗"</span>
                    </a>
                    <button class="px-3 py-2 text-left text-xs text-white/60 hover:text-white" on:click=toggle>
                        {move || if collapsed.get() { "»" } else if l.get() { "« সংকুচিত করুন" } else { "« Collapse" }}
                    </button>
                </div>
            </aside>
            <div class="min-w-0 flex-1">
                <header class="sticky top-0 z-30 flex items-center gap-3 border-b border-gray-200 bg-white/90 px-4 py-3 backdrop-blur">
                    <span class="font-bold text-brand md:hidden">"Admin"</span>
                    <div class="ml-auto flex items-center gap-3">
                        <button class=BTN_GHOST title="Command palette (Ctrl+K)" on:click=move |_| palette.set(true)>"⌘K"</button>
                        <button class=BTN_GHOST title="Dark mode" on:click=toggle_dark>{move || if dark.get() { "Light" } else { "Dark" }}</button>
                        <Bell/>
                        <LangSwitch/>
                        <span class="hidden text-sm text-gray-600 sm:inline">{user.full_name.clone()}" · "{user.role.clone()}</span>
                        <button class=BTN_GHOST on:click=move |_| { out.dispatch(()); }>{t("Sign out", "সাইন আউট")}</button>
                    </div>
                </header>
                <nav class="no-scrollbar flex gap-2 overflow-x-auto px-4 py-2 md:hidden">
                    {NAV_GROUPS.iter().flat_map(|g| g.items.iter()).filter(|i| visible(i)).map(|i| link(i, true)).collect_view()}
                </nav>
                <main class="mx-auto max-w-7xl p-4 md:p-6">
                    <Outlet/>
                </main>
            </div>
            <Show when=move || palette.get()>
                <div class="fixed inset-0 z-50 bg-black/50 p-4" on:click=move |_| palette.set(false)>
                    <div class="mx-auto mt-16 max-w-lg bg-white p-3 shadow-xl" on:click=move |ev| ev.stop_propagation()>
                        <input class=INPUT placeholder="Go to…" bind:value=palette_q/>
                        <div class="mt-2 max-h-80 overflow-y-auto">
                            {NAV_GROUPS.iter().flat_map(|g| g.items.iter()).filter(|i| visible(i)).map(|i| {
                                let href = i.href;
                                view! {
                                    <Show when=move || palette_q.get().is_empty() || i.en.to_lowercase().contains(&palette_q.get().to_lowercase())>
                                        <a href=href class="block px-3 py-2 text-sm hover:bg-gray-100" on:click=move |_| { palette.set(false); palette_q.set(String::new()); }>
                                            {move || if l.get() { i.bn } else { i.en }}
                                        </a>
                                    </Show>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                </div>
            </Show>
        </div>
    }
}

/// Notification bell: unread badge + dropdown, polled every 30s (SSE comes later).
#[component]
fn Bell() -> impl IntoView {
    use crate::api::notifications::{notification_mark_read, notifications_list, notifications_mark_all_read};
    let list = Resource::new(|| (), |_| notifications_list());
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        set_interval(move || list.refetch(), std::time::Duration::from_secs(30));
    });
    let unread = move || list.get().and_then(Result::ok).map(|l| l.unread).unwrap_or(0);
    let mark_all = move |_| {
        leptos::task::spawn_local(async move {
            let _ = notifications_mark_all_read().await;
            list.refetch();
        });
    };
    view! {
        <Transition fallback=|| view! { <div class="relative"><span class="grid h-9 w-9 place-items-center border border-gray-300 bg-white text-ink"><Icon d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.94 1.94 0 0 0 3.4 0" cls="w-5 h-5"/></span></div> }>
        <div class="relative">
            <button
                class="relative grid h-9 w-9 place-items-center border border-gray-300 bg-white text-ink hover:border-brand hover:text-brand"
                aria-label=t("Notifications", "নোটিফিকেশন")
                on:click=move |_| {
                    open.update(|o| *o = !*o);
                    if open.get_untracked() {
                        list.refetch();
                    }
                }
            >
                <Icon d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.94 1.94 0 0 0 3.4 0" cls="w-5 h-5"/>
                <Show when=move || { unread() > 0 }>
                    <span class="absolute -right-1 -top-1 min-w-5 bg-red-600 px-1 text-center text-[11px] font-bold leading-5 text-white">
                        {move || if unread() > 99 { "99+".to_string() } else { unread().to_string() }}
                    </span>
                </Show>
            </button>
            <Show when=move || open.get()>
                <div class="absolute right-0 top-11 z-40 w-80 max-w-[90vw] border border-gray-200 bg-white shadow-xl">
                    <div class="flex items-center justify-between border-b border-gray-100 px-3 py-2">
                        <span class="text-sm font-semibold">{t("Notifications", "নোটিফিকেশন")}</span>
                        <button class="text-xs font-semibold text-brand hover:underline" on:click=mark_all>
                            {t("Mark all read", "সব পড়া হয়েছে")}
                        </button>
                    </div>
                    <div class="max-h-96 overflow-y-auto">
                        {move || match list.get() {
                            None => view! { <p class="px-3 py-4 text-sm text-gray-500">{t("Loading…", "লোড হচ্ছে…")}</p> }.into_any(),
                            Some(Err(e)) => view! { <p class="px-3 py-4 text-sm text-red-600">{err_text(&e)}</p> }.into_any(),
                            Some(Ok(l)) if l.items.is_empty() => view! {
                                <p class="px-3 py-4 text-sm text-gray-500">{t("Nothing yet.", "এখনো কিছু নেই।")}</p>
                            }.into_any(),
                            Some(Ok(l)) => l.items.into_iter().map(|n| {
                                let id = n.id.clone();
                                view! {
                                    <a
                                        href=n.link.clone()
                                        class=if n.read { "block border-b border-gray-50 px-3 py-2 hover:bg-gray-50" } else { "block border-b border-gray-50 bg-brand/5 px-3 py-2 hover:bg-brand/10" }
                                        on:click=move |_| {
                                            open.set(false);
                                            let id = id.clone();
                                            leptos::task::spawn_local(async move {
                                                let _ = notification_mark_read(id).await;
                                                list.refetch();
                                            });
                                        }
                                    >
                                        <span class="flex items-baseline justify-between gap-2">
                                            <span class="text-sm font-semibold">{n.title.clone()}</span>
                                            <span class="shrink-0 text-[11px] text-gray-400">{date_time(n.created_at)}</span>
                                        </span>
                                        <span class="block truncate text-xs text-gray-600">{n.body.clone()}</span>
                                    </a>
                                }
                            }).collect_view().into_any(),
                        }}
                    </div>
                </div>
            </Show>
        </div>
        </Transition>
    }
}

#[component]
fn NotStaff() -> impl IntoView {
    let me = expect_context::<MeResource>();
    let out = Action::new(|_: &()| logout());
    Effect::new(move |_| {
        if out.value().get().is_some() {
            me.refetch();
        }
    });
    view! {
        <div class="grid min-h-screen place-items-center p-4">
            <div class=format!("{CARD} max-w-sm text-center space-y-3")>
                <p class="font-semibold">{t("This account has no admin access.", "এই অ্যাকাউন্টে অ্যাডমিন অ্যাক্সেস নেই।")}</p>
                <button class=BTN_SM on:click=move |_| { out.dispatch(()); }>{t("Sign in with another account", "অন্য অ্যাকাউন্টে সাইন ইন")}</button>
            </div>
        </div>
    }
}

#[component]
fn Login() -> impl IntoView {
    // Plain form POST to /api/admin-login (see server::routes::admin_login):
    // sign-in must not depend on WASM hydration finishing first, or an early
    // submit native-reloads /admin and lands back here with no error shown.
    // A failed attempt redirects back with ?error=invalid|disabled.
    let search = use_location().search;
    let error = move || {
        let s = search.get();
        if s.contains("error=disabled") {
            Some(t("Your account has been disabled. Please contact support.", "আপনার অ্যাকাউন্ট বন্ধ করা হয়েছে। সাপোর্টে যোগাযোগ করুন।")())
        } else if s.contains("error=invalid") {
            Some(t("Invalid email or password", "ইমেইল বা পাসওয়ার্ড ভুল")())
        } else {
            None
        }
    };
    view! {
        <div class="grid min-h-screen place-items-center bg-forest p-4">
            <form method="post" action="/api/admin-login" class="w-full max-w-sm space-y-4 bg-white p-6 shadow-xl">
                <div class="flex items-center justify-between">
                    <h1 class="text-xl font-bold">{t("Admin sign in", "অ্যাডমিন সাইন ইন")}</h1>
                    <LangSwitch/>
                </div>
                <div>
                    <label class=LABEL for="email">{t("Email", "ইমেইল")}</label>
                    <input id="email" name="email" type="email" required autocomplete="username" class=INPUT/>
                </div>
                <div>
                    <label class=LABEL for="password">{t("Password", "পাসওয়ার্ড")}</label>
                    <input id="password" name="password" type="password" required autocomplete="current-password" class=INPUT/>
                </div>
                {move || error().map(|e| view! { <p role="alert" class=" bg-red-50 px-3 py-2 text-sm text-red-700">{e}</p> })}
                <button type="submit" class="w-full bg-brand py-2.5 font-semibold text-white hover:bg-brand-dark">
                    {t("Sign in", "সাইন ইন")}
                </button>
            </form>
        </div>
    }
}

/// Little line chart for KPI cards.
#[component]
pub fn Spark(values: Vec<f64>) -> impl IntoView {
    let max = values.iter().cloned().fold(0.0_f64, f64::max).max(1.0);
    let n = values.len().max(2) - 1;
    let pts = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{:.1},{:.1}", i as f64 * 100.0 / n as f64, 28.0 - v / max * 26.0))
        .collect::<Vec<_>>()
        .join(" ");
    view! {
        <svg viewBox="0 0 100 30" preserveAspectRatio="none" class="h-8 w-full text-brand" aria-hidden="true">
            <polyline points=pts fill="none" stroke="currentColor" stroke-width="2" vector-effect="non-scaling-stroke"/>
        </svg>
    }
}

pub fn date_time(ms: i64) -> String {
    if ms <= 0 { "—".into() } else { crate::rules::dhaka_datetime(ms) }
}
