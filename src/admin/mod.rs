//! Admin panel (/admin): staff sign in, then manage orders, products, categories, brands,
//! customers and reviews. Every label is English + Bangla; the switch is kept in localStorage.

mod catalog;
mod courier;
mod customers;
mod dashboard;
mod orders;
mod print;
mod products;
mod reviews;
mod settings;
mod team;

pub use catalog::{Brands, Categories};
pub use courier::{CourierPage, CourierPanel, FraudPanel};
pub use customers::{CustomerDetailPage, Customers};
pub use dashboard::Dashboard;
pub use orders::{OrderDetailPage, Orders};
pub use print::PrintOrdersPage;
pub use products::{ProductEdit, Products};
pub use reviews::Reviews;
pub use settings::{PaymentSettingsPage, SettingsPage};
pub use team::Team;

use crate::api::auth::{login, logout, me};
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

/// Grouped like the original panel. Groups with no items yet (Marketing, Content,
/// Operations) stay declared here and appear as their modules land.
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
            item("/admin/customers", "Customers", "কাস্টমার", ic::USER),
        ],
    },
    NavGroup { en: "Marketing", bn: "মার্কেটিং", items: &[] },
    NavGroup {
        en: "Team",
        bn: "টিম",
        items: &[admin_item(
            "/admin/team",
            "Team",
            "টিম",
            "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM22 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8",
        )],
    },
    NavGroup {
        en: "Catalog",
        bn: "ক্যাটালগ",
        items: &[
            item("/admin/products", "Products", "পণ্য", "M21 8 12 3 3 8v8l9 5 9-5zM3 8l9 5 9-5M12 13v8"),
            item("/admin/categories", "Categories", "ক্যাটাগরি", "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"),
            item("/admin/brands", "Brands", "ব্র্যান্ড", "M20.6 13.4 13.4 20.6a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8zM7.5 7.5h.01"),
            item("/admin/reviews", "Reviews", "রিভিউ", "M12 2l3.1 6.3 6.9 1-5 4.9 1.2 6.8L12 17.8 5.8 21l1.2-6.8-5-4.9 6.9-1z"),
        ],
    },
    NavGroup { en: "Content", bn: "কনটেন্ট", items: &[] },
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
        <div class="flex min-h-screen">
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
                    <a href="/" target="_blank" class="px-3 py-2 text-xs text-white/60 hover:text-white">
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
        </div>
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
    let me = expect_context::<MeResource>();
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let act = Action::new(|(e, p): &(String, String)| login(e.clone(), p.clone()));
    Effect::new(move |_| match act.value().get() {
        Some(Ok(_)) => me.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let signin = t("Sign in", "সাইন ইন");
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(String::new());
        act.dispatch((email.get(), password.get()));
    };
    view! {
        <div class="grid min-h-screen place-items-center bg-forest p-4">
            <form on:submit=submit class="w-full max-w-sm space-y-4 bg-white p-6 shadow-xl">
                <div class="flex items-center justify-between">
                    <h1 class="text-xl font-bold">{t("Admin sign in", "অ্যাডমিন সাইন ইন")}</h1>
                    <LangSwitch/>
                </div>
                <div>
                    <label class=LABEL for="email">{t("Email", "ইমেইল")}</label>
                    <input id="email" type="email" required autocomplete="username" class=INPUT bind:value=email/>
                </div>
                <div>
                    <label class=LABEL for="password">{t("Password", "পাসওয়ার্ড")}</label>
                    <input id="password" type="password" required autocomplete="current-password" class=INPUT bind:value=password/>
                </div>
                <ErrorLine msg=error/>
                <button type="submit" class="w-full bg-brand py-2.5 font-semibold text-white hover:bg-brand-dark disabled:opacity-60" disabled=move || act.pending().get()>
                    {move || if act.pending().get() { "…" } else { signin() }}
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
