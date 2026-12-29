//! Settings API: own notification prefs (any staff), payment + shop settings (admin only).
//! Gateway credentials are returned masked only; see `server::settings`.

use crate::model::{GatewayTestResult, PaymentSettings, PublicUser, ShopSettings};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

/// Saves the signed-in staff member's email notification preferences.
#[server(input = Json)]
pub async fn save_notify_prefs(notify_new_order: bool, notify_task: bool, notify_message: bool) -> Result<PublicUser, ServerFnError> {
    use crate::server::auth::*;
    use crate::server::db::*;
    let mut u = require_staff().await?;
    u.notify_new_order = notify_new_order;
    u.notify_task = notify_task;
    u.notify_message = notify_message;
    col::<UserDoc>(USERS)
        .update_one(
            bson::doc! { "_id": &u.id },
            bson::doc! { "$set": {
                "notify_new_order": notify_new_order,
                "notify_task": notify_task,
                "notify_message": notify_message,
            } },
        )
        .await
        .map_err(super::db_err)?;
    Ok(u.public())
}

/// Admin only. Credentials come back masked (••••1234), never raw.
#[server(input = Json)]
pub async fn get_payment_settings() -> Result<PaymentSettings, ServerFnError> {
    crate::server::auth::require_admin().await?;
    Ok(crate::server::settings::load_payment().await?.masked())
}

/// Admin only. Empty/masked credential fields keep the stored secret.
#[server(input = Json)]
pub async fn save_payment_settings(settings: PaymentSettings) -> Result<PaymentSettings, ServerFnError> {
    let me = crate::server::auth::require_admin().await?;
    crate::server::settings::save_payment(settings, &me.id).await
}

#[server(input = Json)]
pub async fn get_shop_settings() -> Result<ShopSettings, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::settings::load_shop().await
}

#[server(input = Json)]
pub async fn save_shop_settings(settings: ShopSettings) -> Result<ShopSettings, ServerFnError> {
    let me = crate::server::auth::require_admin().await?;
    crate::server::settings::save_shop(settings, &me.id).await
}

/// Admin only. Stub for now: reports missing credentials, otherwise says plainly that the
/// live test arrives with the gateway integration. No network call is made.
#[server(input = Json)]
pub async fn test_gateway(gateway: String) -> Result<GatewayTestResult, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::settings::test_gateway(&gateway).await
}
