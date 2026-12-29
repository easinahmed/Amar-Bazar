//! Courier API: settings (masked), test, dispatch, Pathao areas, fraud check.
//! Staff only — moderators dispatch too, like the original panel.

use super::orders::BulkReport;
#[cfg(feature = "ssr")]
use super::orders::{BulkResult, MAX_BULK};
use crate::model::*;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

/// Both providers, credentials masked (••••1234), never raw.
#[server(input = Json)]
pub async fn courier_settings_get() -> Result<Vec<CourierSettings>, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::load_all_masked().await
}

/// Saves one provider; empty/masked credential fields keep the stored secret.
/// Returns both providers masked. Marking one default clears the other.
#[server(input = Json)]
pub async fn courier_settings_save(settings: CourierSettings) -> Result<Vec<CourierSettings>, ServerFnError> {
    let me = crate::server::auth::require_staff().await?;
    crate::server::courier::save(settings, &me.id).await
}

/// Missing credentials -> clear stub result, no network call. With credentials a real
/// lightweight API call is attempted and failures are reported plainly.
#[server(input = Json)]
pub async fn courier_test(provider: String) -> Result<CourierTestResult, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::test(&provider).await
}

/// Settings + dispatch tiles + quick-dispatch list for the Courier page.
#[server(input = Json)]
pub async fn courier_overview() -> Result<crate::model::CourierOverview, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::overview().await
}

/// Hands one order to a courier ("" / "default" = the default provider) and marks it
/// Shipped. Unconfigured courier -> clear error, order untouched.
#[server(input = Json)]
pub async fn dispatch_order(order_id: String, provider: String) -> Result<Order, ServerFnError> {
    use crate::server::{courier, orders};
    let me = crate::server::auth::require_staff().await?;
    courier::dispatch(&order_id, &provider, orders::actor(&me)).await.map_err(super::err)
}

/// One order at a time; one failure never stops the rest.
#[server(input = Json)]
pub async fn bulk_dispatch(ids: Vec<String>, provider: String) -> Result<BulkReport, ServerFnError> {
    use crate::server::{courier, orders};
    let me = crate::server::auth::require_staff().await?;
    let mut ids: Vec<String> = ids.into_iter().map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect();
    ids.dedup();
    if ids.is_empty() || ids.len() > MAX_BULK {
        return Err(super::err(format!("Send between 1 and {MAX_BULK} order ids")));
    }
    let mut report = BulkReport::default();
    for id in ids {
        let r = match courier::dispatch(&id, &provider, orders::actor(&me)).await {
            Ok(o) => BulkResult { id: o.order_id, ok: true, changed: true, ..Default::default() },
            Err(e) => BulkResult { id, error: e, ..Default::default() },
        };
        if r.ok { report.ok += 1 } else { report.failed += 1 }
        report.results.push(r);
    }
    Ok(report)
}

/// Asks the courier for the latest status of a dispatched order and stores it.
#[server(input = Json)]
pub async fn refresh_courier_status(order_id: String) -> Result<Order, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::refresh_status(&order_id).await.map_err(super::err)
}

/// Pathao city list; clear not-configured error until Pathao credentials are saved.
#[server(input = Json)]
pub async fn pathao_cities() -> Result<Vec<PathaoPlace>, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::pathao_cities().await.map_err(super::err)
}

#[server(input = Json)]
pub async fn pathao_zones(city_id: i64) -> Result<Vec<PathaoPlace>, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::pathao_zones(city_id).await.map_err(super::err)
}

#[server(input = Json)]
pub async fn pathao_areas(zone_id: i64) -> Result<Vec<PathaoPlace>, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::pathao_areas(zone_id).await.map_err(super::err)
}

/// Stores the Pathao city/zone/area chosen for an order (needed before Pathao dispatch).
#[server(input = Json)]
pub async fn set_pathao_location(
    order_id: String,
    city_id: i64,
    zone_id: i64,
    area_id: i64,
    city_name: String,
    zone_name: String,
    area_name: String,
) -> Result<Order, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::set_pathao_location(&order_id, city_id, zone_id, area_id, &city_name, &zone_name, &area_name)
        .await
        .map_err(super::err)
}

/// Fraud verdict for an order's phone: own history + Steadfast when configured.
/// Cached per phone per day; `refresh` re-checks.
#[server(input = Json)]
pub async fn fraud_check(order_id: String, refresh: bool) -> Result<crate::model::FraudCheck, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::fraud_for_order(&order_id, refresh).await.map_err(super::err)
}

/// Same check by phone number (customer detail page).
#[server(input = Json)]
pub async fn fraud_check_phone(phone: String, refresh: bool) -> Result<crate::model::FraudCheck, ServerFnError> {
    crate::server::auth::require_staff().await?;
    crate::server::courier::fraud_for_phone(&phone, refresh).await.map_err(super::err)
}
