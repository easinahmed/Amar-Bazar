//! Payment + shop settings: single documents, gateway credentials stored server-side and
//! only ever handed back masked. Saving merges credentials — an empty or masked field
//! keeps the stored value, so the panel never needs the raw secret to round-trip.

use super::db::{col, now_ms, PAYMENT_SETTINGS, SHOP_SETTINGS};
use crate::model::{gateway_fields, GatewaySettings, GatewayTestResult, PaymentSettings, ShopSettings};
use crate::rules::clean;
use leptos::prelude::ServerFnError;

fn db_err(e: impl std::fmt::Display) -> ServerFnError {
    eprintln!("database error: {e}");
    ServerFnError::new("Something went wrong. Please try again.")
}

fn err(msg: impl std::fmt::Display) -> ServerFnError {
    ServerFnError::new(msg.to_string())
}

pub async fn load_payment() -> Result<PaymentSettings, ServerFnError> {
    Ok(col::<PaymentSettings>(PAYMENT_SETTINGS)
        .find_one(bson::doc! { "_id": "payment" })
        .await
        .map_err(db_err)?
        .unwrap_or_default())
}

pub async fn load_shop() -> Result<ShopSettings, ServerFnError> {
    Ok(col::<ShopSettings>(SHOP_SETTINGS)
        .find_one(bson::doc! { "_id": "shop" })
        .await
        .map_err(db_err)?
        .unwrap_or_default())
}

async fn store_payment(s: &PaymentSettings) -> Result<(), ServerFnError> {
    col::<PaymentSettings>(PAYMENT_SETTINGS)
        .replace_one(bson::doc! { "_id": "payment" }, s)
        .upsert(true)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Validates one gateway from the client and merges its credentials over the stored ones.
fn merge_gateway(name: &str, incoming: &GatewaySettings, stored: &GatewaySettings) -> Result<GatewaySettings, ServerFnError> {
    if !matches!(incoming.mode.as_str(), "sandbox" | "live") {
        return Err(err("Gateway mode must be sandbox or live"));
    }
    if !matches!(incoming.visibility.as_str(), "checkout" | "landing" | "nowhere") {
        return Err(err("Gateway visibility must be checkout, landing or nowhere"));
    }
    let fields = gateway_fields(name).ok_or_else(|| err("Unknown gateway"))?;
    let mut credentials = stored.credentials.clone();
    for (key, value) in &incoming.credentials {
        if !fields.contains(&key.as_str()) {
            return Err(err(format!("Unknown {name} credential field: {key}")));
        }
        let value = value.trim();
        // Empty or still-masked means "unchanged"; anything else is a new secret.
        if !value.is_empty() && !value.starts_with("••••") {
            credentials.insert(key.clone(), clean(value, 4000));
        }
    }
    Ok(GatewaySettings {
        enabled: incoming.enabled,
        mode: incoming.mode.clone(),
        visibility: incoming.visibility.clone(),
        credentials,
        // Test history is server-owned; the client cannot forge it.
        last_test_at: stored.last_test_at,
        last_test_result: stored.last_test_result.clone(),
    })
}

pub async fn save_payment(incoming: PaymentSettings, actor: &str) -> Result<PaymentSettings, ServerFnError> {
    if !matches!(incoming.pay_mode.as_str(), "full" | "delivery_charge") {
        return Err(err("Pay mode must be full or delivery_charge"));
    }
    if !(10..=1440).contains(&incoming.unpaid_expiry_minutes) {
        return Err(err("Unpaid expiry must be between 10 and 1440 minutes"));
    }
    let stored = load_payment().await?;
    let saved = PaymentSettings {
        id: "payment".into(),
        bkash: merge_gateway("bkash", &incoming.bkash, &stored.bkash)?,
        nagad: merge_gateway("nagad", &incoming.nagad, &stored.nagad)?,
        sslcommerz: merge_gateway("sslcommerz", &incoming.sslcommerz, &stored.sslcommerz)?,
        pay_mode: incoming.pay_mode,
        unpaid_expiry_minutes: incoming.unpaid_expiry_minutes,
        updated_at: now_ms(),
        updated_by: actor.to_string(),
    };
    store_payment(&saved).await?;
    Ok(saved.masked())
}

pub async fn save_shop(incoming: ShopSettings, actor: &str) -> Result<ShopSettings, ServerFnError> {
    let saved = ShopSettings {
        id: "shop".into(),
        manual_bkash_number: clean(&incoming.manual_bkash_number, 20),
        manual_nagad_number: clean(&incoming.manual_nagad_number, 20),
        manual_instructions: clean(&incoming.manual_instructions, 1000),
        cod_enabled: incoming.cod_enabled,
        cod_instructions: clean(&incoming.cod_instructions, 1000),
        updated_at: now_ms(),
        updated_by: actor.to_string(),
    };
    col::<ShopSettings>(SHOP_SETTINGS)
        .replace_one(bson::doc! { "_id": "shop" }, &saved)
        .upsert(true)
        .await
        .map_err(db_err)?;
    Ok(saved)
}

/// Stub until the gateway integrations land (Phase 9): reports missing credentials honestly
/// and never pretends a live connection was tested. Records the attempt either way.
pub async fn test_gateway(gateway: &str) -> Result<GatewayTestResult, ServerFnError> {
    let fields = gateway_fields(gateway).ok_or_else(|| err("Unknown gateway"))?;
    let mut settings = load_payment().await?;
    let g = settings.gateway(gateway).expect("known gateway");
    let missing: Vec<&str> = fields.iter().copied().filter(|f| g.credentials.get(*f).map(|v| v.trim().is_empty()).unwrap_or(true)).collect();
    let result = GatewayTestResult {
        gateway: gateway.to_string(),
        ok: false,
        message: if missing.is_empty() {
            format!("Credentials are saved, but the live {gateway} connection test is not built yet (gateway integration phase). Nothing was contacted.")
        } else {
            format!("Credentials missing for {gateway}: {}. Save them first, then test.", missing.join(", "))
        },
        tested_at: now_ms(),
    };
    let g = settings.gateway_mut(gateway).expect("known gateway");
    g.last_test_at = result.tested_at;
    g.last_test_result = result.message.clone();
    store_payment(&settings).await?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_or_empty_keeps_stored_secret() {
        let mut stored = GatewaySettings::default();
        stored.credentials.insert("app_key".into(), "real-key-1234".into());
        let mut incoming = GatewaySettings { enabled: true, ..Default::default() };
        incoming.credentials.insert("app_key".into(), "••••1234".into());
        incoming.credentials.insert("app_secret".into(), "  ".into());
        let merged = merge_gateway("bkash", &incoming, &stored).unwrap();
        assert_eq!(merged.credentials["app_key"], "real-key-1234");
        assert!(!merged.credentials.contains_key("app_secret"));
        assert!(merged.enabled);

        incoming.credentials.insert("app_key".into(), "new-key-9999".into());
        let merged = merge_gateway("bkash", &incoming, &stored).unwrap();
        assert_eq!(merged.credentials["app_key"], "new-key-9999");

        incoming.credentials.insert("bogus".into(), "x".into());
        assert!(merge_gateway("bkash", &incoming, &stored).is_err());
    }
}
