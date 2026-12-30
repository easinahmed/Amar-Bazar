#![recursion_limit = "512"]

#[cfg(feature = "ssr")]
fn main() {
    // The storefront SSR view tree is deep; default 2 MiB worker stacks
    // overflow rendering the homepage (abort/hang). Give workers room.
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(32 * 1024 * 1024)
        .build()
        .expect("tokio runtime")
        .block_on(async_main());
}

#[cfg(feature = "ssr")]
async fn async_main() {
    use amar_bazar::app::{shell, App};
    use axum::Router;
    use leptos::prelude::*;
    use leptos_axum::{generate_route_list, LeptosRoutes};

    use amar_bazar::server;
    use axum::extract::DefaultBodyLimit;
    use axum::routing::{get, post};

    let _ = dotenvy::dotenv();
    server::db::connect().await.expect("MongoDB connection failed (set MONGODB_URI)");
    server::seed::run().await.expect("seeding failed");
    // Expire unpaid online orders (cancel + stock release) every minute.
    server::payments::spawn_sweep();

    // Render (and most PaaS) inject PORT and expect a 0.0.0.0 bind.
    // An explicit LEPTOS_SITE_ADDR still wins; without either, Leptos
    // defaults to 127.0.0.1:3000 for local dev.
    if std::env::var_os("LEPTOS_SITE_ADDR").is_none() {
        if let Ok(port) = std::env::var("PORT") {
            if port.parse::<u16>().is_ok() {
                std::env::set_var("LEPTOS_SITE_ADDR", format!("0.0.0.0:{port}"));
            }
        }
    }
    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;
    let routes = generate_route_list(App);

    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/sw.js", get(server::routes::service_worker))
        .route("/api/admin-login", post(server::routes::admin_login))
        .route("/api/customer-login", post(server::routes::customer_login))
        .route("/api/customer-register", post(server::routes::customer_register))
        .route("/api/auth/google", get(server::routes::google_start))
        .route("/api/auth/google/callback", get(server::routes::google_callback))
        .route("/api/upload", post(server::routes::upload).layer(DefaultBodyLimit::max(11 * 1024 * 1024)))
        .route("/api/orders/export.csv", get(server::routes::export_csv))
        .route("/api/finance/entries.csv", get(server::routes::export_finance_csv))
        .route("/api/payments/bkash/callback", get(server::routes::bkash_callback))
        .route("/api/payments/nagad/callback", get(server::routes::nagad_callback))
        .route("/api/payments/sslcommerz/ipn", post(server::routes::ssl_ipn))
        .route("/api/payments/sslcommerz/success", post(server::routes::ssl_success))
        .route("/api/payments/sslcommerz/fail", post(server::routes::ssl_fail))
        .route("/api/payments/sslcommerz/cancel", post(server::routes::ssl_cancel))
        .leptos_routes(&leptos_options, routes, {
            let leptos_options = leptos_options.clone();
            move || shell(leptos_options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options);

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    leptos::logging::log!("listening on http://{}", &addr);
    axum::serve(listener, app.into_make_service()).await.unwrap();
}

#[cfg(not(feature = "ssr"))]
pub fn main() {}
