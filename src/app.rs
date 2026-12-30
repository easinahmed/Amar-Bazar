use crate::pages::*;
use crate::ui::*;
use leptos::prelude::*;
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Outlet, ParentRoute, Route, Router, Routes},
    ParamSegment, StaticSegment,
};

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="bn">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <link rel="preconnect" href="https://fonts.googleapis.com"/>
                <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin=""/>
                <link
                    rel="stylesheet"
                    href="https://fonts.googleapis.com/css2?family=Hind+Siliguri:wght@400;600;700&family=Open+Sans:wght@400;500;600;700&display=swap"
                />
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body class="bg-cream text-ink font-sans antialiased">
                <App/>
            </body>
        </html>
    }
}

/// Client-side cart of (product id, quantity). Prices always come from the catalog; the server
/// re-prices on checkout.
/// shortcut: lives in memory only (lost on full reload); keep it in localStorage if shoppers ask.
#[derive(Clone, Copy)]
pub struct Cart {
    pub items: RwSignal<Vec<(String, u32)>>,
    pub open: RwSignal<bool>,
    pub catalog: crate::data::Catalog,
}

impl Cart {
    pub fn add(&self, id: &str, qty: u32) {
        // Server caps a line at MAX_ITEM_QUANTITY; cap here so checkout never
        // rejects a cart the shopper built up past it.
        let cap = crate::rules::MAX_ITEM_QUANTITY as u32;
        self.items.update(|v| match v.iter_mut().find(|i| i.0 == id) {
            Some(i) => i.1 = (i.1 + qty).min(cap),
            None => v.push((id.to_string(), qty.min(cap))),
        });
    }
    pub fn set_qty(&self, id: &str, qty: u32) {
        let qty = qty.min(crate::rules::MAX_ITEM_QUANTITY as u32);
        self.items.update(|v| {
            if qty == 0 {
                v.retain(|i| i.0 != id)
            } else if let Some(i) = v.iter_mut().find(|i| i.0 == id) {
                i.1 = qty
            }
        });
    }
    pub fn count(&self) -> u32 {
        self.items.with(|v| v.iter().map(|i| i.1).sum())
    }
    /// A cart key is "product id", "product id|variant id" or "combo:combo id". Returns
    /// the line priced and named for display, or None when it is no longer for sale.
    pub fn resolve(&self, key: &str) -> Option<crate::data::Product> {
        if let Some(combo_id) = key.strip_prefix("combo:") {
            let c = self.catalog.combo_by_id(combo_id)?;
            return Some(crate::data::Product {
                id: key.to_string(),
                name: c.name,
                slug: c.slug,
                price: c.price,
                original_price: c.separately_price,
                stock: c.stock,
                images: c.images,
                category: "combo".into(),
                combo_deal: true,
                is_active: true,
                ..Default::default()
            });
        }
        let (pid, vid) = key.split_once('|').unwrap_or((key, ""));
        let mut p = self.catalog.by_id(pid)?;
        if !vid.is_empty() {
            let v = p.variants.iter().find(|v| v.id == vid && v.is_active)?.clone();
            p.price = v.price;
            p.original_price = v.original_price;
            p.name = format!("{} — {}", p.name, v.label);
            if let Some(i) = v.images.first() {
                p.images.insert(0, i.clone());
            }
        }
        Some(p)
    }
    /// (cart key, product, quantity) for every line still for sale.
    pub fn lines(&self) -> Vec<(String, crate::data::Product, u32)> {
        self.items.get().into_iter().filter_map(|(k, q)| self.resolve(&k).map(|p| (k, p, q))).collect()
    }
    pub fn total(&self) -> i64 {
        self.lines().iter().map(|(_, p, q)| p.price * *q as i64).sum()
    }
}

pub fn use_cart() -> Cart {
    expect_context::<Cart>()
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    let catalog = crate::data::Catalog::load();
    provide_context(catalog);
    let content = crate::content::Content::load();
    provide_context(content);
    // Storefront labels are Bangla; the admin panel provides its own switchable one.
    provide_context(crate::admin::Lang(RwSignal::new(true)));
    provide_context(Cart { items: RwSignal::new(vec![]), open: RwSignal::new(false), catalog });
    let wishlist = crate::wishlist::Wishlist::new();
    provide_context(wishlist);
    Effect::new(move |_| wishlist.load());

    view! {
        <Stylesheet id="leptos" href="/pkg/amar-bazar.css"/>
        <Title text=move || content.get("global.seo.title")/>
        <Router>
            <Routes fallback=|| view! { <Transition fallback=|| view! { <div class="grid min-h-screen place-items-center text-brand">"…"</div> }><Header/><NotFound/><Footer/><CartDrawer/></Transition> }>
                <ParentRoute path=StaticSegment("admin") view=crate::admin::AdminLayout>
                    <Route path=StaticSegment("") view=crate::admin::Dashboard/>
                    <Route path=StaticSegment("orders") view=crate::admin::Orders/>
                    <Route path=(StaticSegment("orders"), StaticSegment("print")) view=crate::admin::PrintOrdersPage/>
                    <Route path=StaticSegment("courier") view=crate::admin::CourierPage/>
                    <Route path=(StaticSegment("orders"), ParamSegment("id")) view=crate::admin::OrderDetailPage/>
                    <Route path=StaticSegment("products") view=crate::admin::Products/>
                    <Route path=StaticSegment("inventory") view=crate::admin::Inventory/>
                    <Route path=StaticSegment("combo-deals") view=crate::admin::ComboDeals/>
                    <Route path=(StaticSegment("products"), ParamSegment("id")) view=crate::admin::ProductEdit/>
                    <Route path=StaticSegment("categories") view=crate::admin::Categories/>
                    <Route path=StaticSegment("brands") view=crate::admin::Brands/>
                    <Route path=StaticSegment("customers") view=crate::admin::Customers/>
                    <Route path=(StaticSegment("customers"), ParamSegment("id")) view=crate::admin::CustomerDetailPage/>
                    <Route path=StaticSegment("reviews") view=crate::admin::Reviews/>
                    <Route path=StaticSegment("finance") view=crate::admin::FinancePage/>
                    <Route path=StaticSegment("conversations") view=crate::admin::Conversations/>
                    <Route path=StaticSegment("notifications") view=crate::admin::NotificationsPage/>
                    <Route path=StaticSegment("landing-pages") view=crate::admin::LandingPages/>
                    <Route path=(StaticSegment("landing-pages"), ParamSegment("id")) view=crate::admin::LandingEditor/>
                    <Route path=StaticSegment("cms") view=crate::admin::Cms/>
                    <Route path=StaticSegment("homepage-sections") view=crate::admin::HomepageSections/>
                    <Route path=StaticSegment("team") view=crate::admin::Team/>
                    <Route path=StaticSegment("tasks") view=crate::admin::Tasks/>
                    <Route path=StaticSegment("settings") view=crate::admin::SettingsPage/>
                    <Route path=(StaticSegment("settings"), StaticSegment("payments")) view=crate::admin::PaymentSettingsPage/>
                </ParentRoute>
                <Route path=(StaticSegment("lp"), ParamSegment("slug")) view=crate::landing::LandingPageView/>
                <ParentRoute path=StaticSegment("") view=ShopLayout>
                    <Route path=StaticSegment("") view=HomePage/>
                    <Route path=(StaticSegment("products"), ParamSegment("slug")) view=ProductPage/>
                    <Route path=(StaticSegment("combo"), ParamSegment("slug")) view=ComboPage/>
                    <Route path=(StaticSegment("category"), ParamSegment("slug")) view=CategoryPage/>
                    <Route path=StaticSegment("search") view=SearchPage/>
                    <Route path=StaticSegment("checkout") view=CheckoutPage/>
                    <Route path=(StaticSegment("payment"), StaticSegment("result")) view=PaymentResultPage/>
                    <Route path=StaticSegment("login") view=crate::account::LoginPage/>
                    <Route path=StaticSegment("forgot-password") view=crate::account::ForgotPasswordPage/>
                    <Route path=StaticSegment("reset-password") view=crate::account::ResetPasswordPage/>
                    <Route path=StaticSegment("verify-email") view=crate::account::VerifyEmailPage/>
                    <Route path=StaticSegment("wishlist") view=crate::wishlist::WishlistPage/>
                    <Route path=StaticSegment("account") view=crate::account::AccountPage/>
                    <Route path=StaticSegment("track-order") view=crate::account::TrackOrderPage/>
                    <Route path=StaticSegment("contact") view=crate::support::ContactPage/>
                    <Route path=StaticSegment("about") view=|| view! { <InfoPage slug="about"/> }/>
                    <Route path=StaticSegment("faq") view=|| view! { <InfoPage slug="faq"/> }/>
                    <Route path=StaticSegment("privacy") view=|| view! { <InfoPage slug="privacy"/> }/>
                    <Route path=StaticSegment("terms") view=|| view! { <InfoPage slug="terms"/> }/>
                    <Route path=StaticSegment("refund") view=|| view! { <InfoPage slug="refund"/> }/>
                    <Route path=StaticSegment("shipping") view=|| view! { <InfoPage slug="shipping"/> }/>
                    <Route path=StaticSegment("payment-policy") view=|| view! { <InfoPage slug="payment-policy"/> }/>
                    <Route path=StaticSegment("how-to-order") view=|| view! { <InfoPage slug="how-to-order"/> }/>
                    <Route path=StaticSegment("support") view=|| view! { <InfoPage slug="support"/> }/>
                    <Route path=ParamSegment("slug") view=CmsPage/>
                </ParentRoute>
            </Routes>
        </Router>
    }
}

/// Storefront frame around every shop page.
#[component]
fn ShopLayout() -> impl IntoView {
    // Staff opening the storefront land in /admin, unless they came through the
    // panel's "View store" link (30-minute pass in localStorage).
    let me = Resource::new(|| (), |_| crate::api::auth::me());
    Effect::new(move |_| {
        #[cfg(feature = "hydrate")]
        if let Some(Ok(Some(user))) = me.get() {
            if user.is_staff() {
                let pass = window()
                    .local_storage()
                    .ok()
                    .flatten()
                    .and_then(|s| s.get_item("view_storefront_until").ok().flatten())
                    .and_then(|v| v.parse::<f64>().ok())
                    .map(|until| until > js_sys::Date::now())
                    .unwrap_or(false);
                if !pass {
                    let _ = window().location().set_href("/admin");
                }
            }
        }
    });
    #[cfg(not(feature = "hydrate"))]
    let _ = &me;
    view! {
        <Transition fallback=|| view! { <div class="grid min-h-screen place-items-center text-brand">"…"</div> }>
            <Header/>
            <main class="min-h-[60vh]">
                <Outlet/>
            </main>
            <Footer/>
            <FloatingCart/>
            <crate::support::SupportWidget/>
            <crate::push_prompt::PushPrompt/>
            <CartDrawer/>
        </Transition>
    }
}
