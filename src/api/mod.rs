//! Server functions: the backend API. Each is a POST endpoint under /api/ that the Leptos
//! frontend calls with shared types; bodies run only on the server.
pub mod auth;
pub mod catalog;
pub mod cms;
pub mod combos;
pub mod courier;
pub mod customers;
pub mod dashboard;
pub mod finance;
pub mod inventory;
pub mod landing;
pub mod notifications;
pub mod orders;
pub mod payments;
pub mod reviews;
pub mod settings;
pub mod support;
pub mod tasks;
pub mod team;

#[cfg(feature = "ssr")]
pub(crate) fn err(msg: impl std::fmt::Display) -> leptos::prelude::ServerFnError {
    leptos::prelude::ServerFnError::new(msg.to_string())
}

/// Turns any DB error into a ServerFnError without leaking internals to shoppers.
#[cfg(feature = "ssr")]
pub(crate) fn db_err(e: impl std::fmt::Display) -> leptos::prelude::ServerFnError {
    eprintln!("database error: {e}");
    err("Something went wrong. Please try again.")
}
