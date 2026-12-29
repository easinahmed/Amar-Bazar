#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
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

    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;
    let routes = generate_route_list(App);

    let app = Router::new()
        .route("/api/upload", post(server::routes::upload).layer(DefaultBodyLimit::max(11 * 1024 * 1024)))
        .route("/api/orders/export.csv", get(server::routes::export_csv))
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
