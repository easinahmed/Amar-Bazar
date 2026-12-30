//! Admin bell + Phase 10 push/SMS/email campaigns (admin only).

use crate::model::AdminNotification;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotificationList {
    pub items: Vec<AdminNotification>,
    pub unread: i64,
}

#[server(input = Json)]
pub async fn notifications_list() -> Result<NotificationList, ServerFnError> {
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    let mut items = find_vec(
        &col::<AdminNotification>(ADMIN_NOTIFICATIONS),
        bson::doc! {},
        Some(bson::doc! { "created_at": -1 }),
        Some(50),
    )
    .await
    .map_err(super::db_err)?;
    for n in &mut items {
        n.read = n.read_by.contains(&me.id);
    }
    // Unread counts everything, not just the 50 shown.
    let unread = col::<AdminNotification>(ADMIN_NOTIFICATIONS)
        .count_documents(bson::doc! { "read_by": { "$ne": &me.id } })
        .await
        .map_err(super::db_err)? as i64;
    Ok(NotificationList { items, unread })
}

#[server(input = Json)]
pub async fn notification_mark_read(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    col::<AdminNotification>(ADMIN_NOTIFICATIONS)
        .update_one(bson::doc! { "_id": &id }, bson::doc! { "$addToSet": { "read_by": &me.id } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

#[server(input = Json)]
pub async fn notifications_mark_all_read() -> Result<(), ServerFnError> {
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    col::<AdminNotification>(ADMIN_NOTIFICATIONS)
        .update_many(bson::doc! { "read_by": { "$ne": &me.id } }, bson::doc! { "$addToSet": { "read_by": &me.id } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

// ---------- Phase 10: web push subscriptions + marketing campaigns ----------

use crate::model::{NotificationCampaign, NotificationSettings};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SubscriberCounts {
    pub total: i64,
    pub offers: i64,
    pub order_updates: i64,
    pub registered: i64,
    pub guests: i64,
    pub sms_opt_outs: i64,
}

/// Everything the admin notifications page loads in one call. Settings arrive
/// masked (VAPID private key removed); campaigns newest first.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotificationAdmin {
    pub settings: NotificationSettings,
    pub campaigns: Vec<NotificationCampaign>,
    pub counts: SubscriberCounts,
    pub google_configured: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PreviewCounts {
    pub push_recipients: i64,
    pub sms_recipients: i64,
    pub sms_parts: i64,
    pub sms_unicode: bool,
    pub sms_cost_paisa: i64,
}

/// The VAPID public key browsers subscribe with; generated server-side on first use.
#[server(input = Json)]
pub async fn push_public_key() -> Result<String, ServerFnError> {
    let settings = crate::server::push::ensure_vapid().await.map_err(super::err)?;
    Ok(settings.vapid_public_key)
}

/// Stores (or refreshes) this browser's push subscription. Guests may subscribe;
/// a signed-in customer is linked automatically, and `phone` links guest devices
/// to their orders for status updates.
#[server(input = Json)]
pub async fn push_subscribe(
    endpoint: String,
    p256dh: String,
    auth: String,
    phone: String,
    offers_allowed: bool,
    order_updates: bool,
    lang: String,
) -> Result<(), ServerFnError> {
    use crate::model::PushSubscription;
    use crate::rules::{clean, phone_key, valid_mobile};
    use crate::server::db::*;
    let endpoint = clean(&endpoint, 1000);
    if !endpoint.starts_with("https://") || p256dh.trim().is_empty() || auth.trim().is_empty() {
        return Err(super::err("Invalid push subscription"));
    }
    // Reject keys that could never decrypt, so campaigns do not count dead devices.
    let key = crate::server::push::b64url_decode(&p256dh).map_err(super::err)?;
    let secret = crate::server::push::b64url_decode(&auth).map_err(super::err)?;
    if key.len() != 65 || secret.len() < 16 {
        return Err(super::err("Invalid push subscription keys"));
    }
    if order_updates && !phone.trim().is_empty() && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX) for order updates"));
    }
    let customer_id = crate::server::auth::current_user().await.map(|u| u.id).unwrap_or_default();
    let now = now_ms();
    let existing = col::<PushSubscription>(PUSH_SUBSCRIPTIONS)
        .find_one(bson::doc! { "endpoint": &endpoint })
        .await
        .map_err(super::db_err)?;
    let sub = PushSubscription {
        id: existing.as_ref().map(|s| s.id.clone()).unwrap_or_else(new_id),
        endpoint: endpoint.clone(),
        p256dh: clean(&p256dh, 200),
        auth: clean(&auth, 100),
        customer_id: if customer_id.is_empty() {
            existing.as_ref().map(|s| s.customer_id.clone()).unwrap_or_default()
        } else {
            customer_id
        },
        phone: phone_key(&phone),
        offers_allowed,
        order_updates,
        lang: if lang == "en" { "en".into() } else { "bn".into() },
        created_at: existing.as_ref().map(|s| s.created_at).unwrap_or(now),
        updated_at: now,
    };
    col::<PushSubscription>(PUSH_SUBSCRIPTIONS)
        .replace_one(bson::doc! { "endpoint": &endpoint }, &sub)
        .upsert(true)
        .await
        .map_err(super::db_err)?;
    Ok(())
}

#[server(input = Json)]
pub async fn push_unsubscribe(endpoint: String) -> Result<(), ServerFnError> {
    use crate::model::PushSubscription;
    use crate::server::db::*;
    col::<PushSubscription>(PUSH_SUBSCRIPTIONS)
        .delete_one(bson::doc! { "endpoint": endpoint.trim() })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

/// Admin only — moderators never see or send campaigns.
#[server(input = Json)]
pub async fn notifications_admin() -> Result<NotificationAdmin, ServerFnError> {
    use crate::model::{PushSubscription, SmsOptOut};
    use crate::server::db::*;
    crate::server::auth::require_admin().await?;
    let settings = crate::server::push::ensure_vapid().await.map_err(super::err)?;
    let campaigns = find_vec(
        &col::<NotificationCampaign>(NOTIFICATION_CAMPAIGNS),
        bson::doc! {},
        Some(bson::doc! { "created_at": -1 }),
        Some(50),
    )
    .await
    .map_err(super::db_err)?;
    let subs = col::<PushSubscription>(PUSH_SUBSCRIPTIONS);
    let count = |filter: bson::Document| {
        let subs = subs.clone();
        async move { subs.count_documents(filter).await.map_err(super::db_err).map(|n| n as i64) }
    };
    let counts = SubscriberCounts {
        total: count(bson::doc! {}).await?,
        offers: count(bson::doc! { "offers_allowed": true }).await?,
        order_updates: count(bson::doc! { "order_updates": true }).await?,
        registered: count(bson::doc! { "customer_id": { "$ne": "" } }).await?,
        guests: count(bson::doc! { "customer_id": "" }).await?,
        sms_opt_outs: col::<SmsOptOut>(SMS_OPT_OUTS).count_documents(bson::doc! {}).await.map_err(super::db_err)? as i64,
    };
    Ok(NotificationAdmin {
        settings: settings.masked(),
        campaigns,
        counts,
        google_configured: crate::server::routes::google_configured(),
    })
}

#[cfg(feature = "ssr")]
fn check_campaign(channel: &str, audience: &str) -> Result<(), ServerFnError> {
    if !matches!(channel, "push" | "sms" | "both") {
        return Err(super::err("Channel must be push, SMS or both"));
    }
    if !crate::server::notifications::AUDIENCES.contains(&audience) {
        return Err(super::err("Unknown audience"));
    }
    Ok(())
}

/// Recipient + SMS cost preview for the composer. Admin only.
#[server(input = Json)]
pub async fn campaign_preview(
    channel: String,
    audience: String,
    phone: String,
    message: String,
) -> Result<PreviewCounts, ServerFnError> {
    crate::server::auth::require_admin().await?;
    check_campaign(&channel, &audience)?;
    let p = crate::server::notifications::preview(&channel, &audience, &phone, &message).await;
    Ok(PreviewCounts {
        push_recipients: p.push_recipients,
        sms_recipients: p.sms_recipients,
        sms_parts: p.sms_parts,
        sms_unicode: p.sms_unicode,
        sms_cost_paisa: p.sms_cost_paisa,
    })
}

/// Creates the campaign and sends it in the background; the history table polls
/// its counts. Admin only — this is the send button moderators must not reach.
#[server(input = Json)]
pub async fn campaign_send(
    channel: String,
    audience: String,
    phone: String,
    title: String,
    message: String,
    link: String,
    picture: String,
) -> Result<NotificationCampaign, ServerFnError> {
    use crate::rules::{clean, phone_key, valid_mobile};
    use crate::server::db::*;
    use crate::server::orders::actor;
    let me = crate::server::auth::require_admin().await?;
    check_campaign(&channel, &audience)?;
    let message = clean(&message, 1000);
    if message.is_empty() {
        return Err(super::err("Write the message first"));
    }
    let title = clean(&title, 120);
    if channel != "sms" && title.is_empty() {
        return Err(super::err("Push notifications need a title"));
    }
    let phone = phone_key(&phone);
    if audience == "one" && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number for the single customer"));
    }
    let link = clean(&link, 500);
    if !link.is_empty() && !link.starts_with('/') && !link.starts_with("https://") {
        return Err(super::err("Link must start with / or https://"));
    }
    let campaign = NotificationCampaign {
        id: new_id(),
        channel,
        audience,
        audience_phone: phone,
        title,
        message,
        link,
        picture: clean(&picture, 1000),
        status: "sending".into(),
        sender: actor(&me),
        created_at: now_ms(),
        ..Default::default()
    };
    col::<NotificationCampaign>(NOTIFICATION_CAMPAIGNS).insert_one(&campaign).await.map_err(super::db_err)?;
    tokio::spawn(crate::server::notifications::run_campaign(campaign.clone()));
    Ok(campaign)
}

/// Admin only. Empty/masked secrets keep the stored value; VAPID keys are
/// server-owned and cannot be set from the panel.
#[server(input = Json)]
pub async fn notification_settings_save(settings: NotificationSettings) -> Result<NotificationSettings, ServerFnError> {
    let me = crate::server::auth::require_admin().await?;
    crate::server::notifications::save_settings(settings, &me.full_name).await.map_err(super::err)
}

/// Admin only. BulkSMSBD balance in taka, as reported.
#[server(input = Json)]
pub async fn sms_balance() -> Result<String, ServerFnError> {
    crate::server::auth::require_admin().await?;
    let settings = crate::server::notifications::load_settings().await;
    crate::server::sms::balance(&settings).await.map_err(super::err)
}

/// Admin only. One test SMS to the given number (opt-outs still respected).
#[server(input = Json)]
pub async fn sms_test(phone: String) -> Result<String, ServerFnError> {
    crate::server::auth::require_admin().await?;
    if !crate::rules::valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number for the test SMS"));
    }
    let settings = crate::server::notifications::load_settings().await;
    let outcome = crate::server::sms::send_sms(&settings, &[phone], "Amar Bazar: test SMS. Notifications are working.")
        .await
        .map_err(super::err)?;
    if outcome.sent > 0 {
        Ok(format!("Test SMS sent. {}", outcome.detail))
    } else {
        Err(super::err(if outcome.detail.is_empty() { "Test SMS was not sent".into() } else { outcome.detail }))
    }
}

/// Admin only. One test email through the saved SMTP settings.
#[server(input = Json)]
pub async fn email_test(to: String) -> Result<String, ServerFnError> {
    crate::server::auth::require_admin().await?;
    if !crate::rules::is_email(to.trim()) {
        return Err(super::err("Enter a valid email address for the test"));
    }
    let settings = crate::server::notifications::load_settings().await;
    let outcome = crate::server::email::send_email(
        &settings,
        &to,
        "Amar Bazar test email",
        "This is a test email from Amar Bazar. Email notifications are working.",
        "test",
    )
    .await;
    if outcome.sent() {
        Ok(outcome.detail)
    } else {
        Err(super::err(outcome.detail))
    }
}
