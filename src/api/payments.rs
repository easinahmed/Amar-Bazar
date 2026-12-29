//! Online payment API: public shop subset for checkout/landing, start/retry a
//! gateway payment, read payment state, and the admin check-status button.
//! Gateway credentials never appear here — see `server::payments`.

use crate::model::{PaymentStateView, PublicShopSettings, StartPaymentResult};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

/// Manual numbers, COD, pay mode and enabled online gateways (names/visibility only).
#[server(input = Json)]
pub async fn get_public_shop_settings() -> Result<PublicShopSettings, ServerFnError> {
    crate::server::payments::public_shop().await.map_err(super::err)
}

/// Start or retry paying an order online; returns the gateway redirect URL.
/// `phone` must match the order unless the caller owns it or is staff.
#[server(input = Json)]
pub async fn start_payment(order_id: String, gateway: String, phone: String) -> Result<StartPaymentResult, ServerFnError> {
    let headers: axum::http::HeaderMap = leptos_axum::extract().await.unwrap_or_default();
    crate::server::payments::start(&order_id, &gateway, &phone, Some(&headers)).await.map_err(super::err)
}

/// Payment state for the result page / retry UI. Phone must match the order
/// (or the caller owns it / is staff), like order tracking.
#[server(input = Json)]
pub async fn payment_state(order_id: String, phone: String) -> Result<PaymentStateView, ServerFnError> {
    let order = crate::server::orders::find(order_id.trim()).await.ok_or_else(|| super::err("Order not found"))?;
    let user = crate::server::auth::current_user().await;
    let owns = user.as_ref().map(|u| u.is_staff() || (!order.customer_id.is_empty() && u.id == order.customer_id)).unwrap_or(false);
    if !owns && crate::rules::phone_key(&phone) != order.phone_digits {
        return Err(super::err("Order not found"));
    }
    let payment = crate::server::payments::latest_payment(&order.order_id).await;
    Ok(crate::server::payments::state_view(&order, payment.as_ref()))
}

/// Staff: ask the gateway about the latest attempt and settle the order.
#[server(input = Json)]
pub async fn check_payment_status(order_id: String) -> Result<PaymentStateView, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::payments::check_status(&order_id).await.map_err(super::err)
}
