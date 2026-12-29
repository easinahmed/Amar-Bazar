#![recursion_limit = "256"]

pub mod account;
pub mod admin;
pub mod api;
pub mod app;
pub mod content;
pub mod data;
pub mod landing;
pub mod model;
pub mod pages;
pub mod push_prompt;
pub mod rules;
pub mod support;
#[cfg(feature = "ssr")]
pub mod server;
pub mod ui;
pub mod wishlist;

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(app::App);
}
