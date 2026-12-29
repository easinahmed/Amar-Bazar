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
        self.items.update(|v| match v.iter_mut().find(|i| i.0 == id) {
            Some(i) => i.1 += qty,
            None => v.push((id.to_string(), qty)),
        });
    }
    pub fn set_qty(&self, id: &str, qty: u32) {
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
    /// A cart key is "product id" or "product id|variant id". Returns the product priced and
    /// named as that variant, or None when it is no longer for sale.
    pub fn resolve(&self, key: &str) -> Option<crate::data::Product> {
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
    // Storefront labels are Bangla; the admin panel provides its own switchable one.
    provide_context(crate::admin::Lang(RwSignal::new(true)));
    provide_context(Cart { items: RwSignal::new(vec![]), open: RwSignal::new(false), catalog });

    view! {
        <Stylesheet id="leptos" href="/pkg/amar-bazar.css"/>
        <Title text="Amar Bazar — নিরাপদ খাবারের ঠিকানা"/>
        <Router>
            <Routes fallback=|| view! { <Suspense><Header/><NotFound/><Footer/><CartDrawer/></Suspense> }>
                <ParentRoute path=StaticSegment("admin") view=crate::admin::AdminLayout>
                    <Route path=StaticSegment("") view=crate::admin::Dashboard/>
                    <Route path=StaticSegment("orders") view=crate::admin::Orders/>
                    <Route path=(StaticSegment("orders"), StaticSegment("print")) view=crate::admin::PrintOrdersPage/>
                    <Route path=StaticSegment("courier") view=crate::admin::CourierPage/>
                    <Route path=(StaticSegment("orders"), ParamSegment("id")) view=crate::admin::OrderDetailPage/>
                    <Route path=StaticSegment("products") view=crate::admin::Products/>
                    <Route path=(StaticSegment("products"), ParamSegment("id")) view=crate::admin::ProductEdit/>
                    <Route path=StaticSegment("categories") view=crate::admin::Categories/>
                    <Route path=StaticSegment("brands") view=crate::admin::Brands/>
                    <Route path=StaticSegment("customers") view=crate::admin::Customers/>
                    <Route path=(StaticSegment("customers"), ParamSegment("id")) view=crate::admin::CustomerDetailPage/>
                    <Route path=StaticSegment("reviews") view=crate::admin::Reviews/>
                    <Route path=StaticSegment("team") view=crate::admin::Team/>
                    <Route path=StaticSegment("settings") view=crate::admin::SettingsPage/>
                    <Route path=(StaticSegment("settings"), StaticSegment("payments")) view=crate::admin::PaymentSettingsPage/>
                </ParentRoute>
                <ParentRoute path=StaticSegment("") view=ShopLayout>
                    <Route path=StaticSegment("") view=HomePage/>
                    <Route path=(StaticSegment("products"), ParamSegment("slug")) view=ProductPage/>
                    <Route path=(StaticSegment("category"), ParamSegment("slug")) view=CategoryPage/>
                    <Route path=StaticSegment("search") view=SearchPage/>
                    <Route path=StaticSegment("checkout") view=CheckoutPage/>
                    <Route path=StaticSegment("login") view=crate::account::LoginPage/>
                    <Route path=StaticSegment("account") view=crate::account::AccountPage/>
                    <Route path=StaticSegment("track-order") view=crate::account::TrackOrderPage/>
                </ParentRoute>
            </Routes>
        </Router>
    }
}

/// Storefront frame around every shop page.
#[component]
fn ShopLayout() -> impl IntoView {
    view! {
        <Suspense fallback=|| view! { <div class="grid min-h-screen place-items-center text-brand">"…"</div> }>
            <Header/>
            <main class="min-h-[60vh]">
                <Outlet/>
            </main>
            <Footer/>
            <FloatingCart/>
            <CartDrawer/>
        </Suspense>
    }
}
