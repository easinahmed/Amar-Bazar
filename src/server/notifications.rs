//! Notification core: settings (masked merge), audience resolution, the campaign
//! background sender, and the order-status automation hooked into `change_status`.
//! Everything here is best-effort — a push/SMS failure never blocks an order.

use super::db::{col, find_vec, now_ms, NOTIFICATION_CAMPAIGNS, NOTIFICATION_SETTINGS, ORDERS, PUSH_SUBSCRIPTIONS, SMS_OPT_OUTS, USERS};
use super::{push, sms};
use crate::model::*;
use crate::rules::{clean, order_status_message, phone_key, shipped_sms, sms_parts, valid_mobile};
use std::collections::HashSet;

pub async fn load_settings() -> NotificationSettings {
    col::<NotificationSettings>(NOTIFICATION_SETTINGS)
        .find_one(bson::doc! { "_id": "notifications" })
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn keep_secret(incoming: &str, stored: &str) -> String {
    let v = incoming.trim();
    if v.is_empty() || v.starts_with("••••") {
        stored.to_string()
    } else {
        clean(v, 500)
    }
}

/// Saves settings from the panel: empty/masked secrets keep the stored value and
/// the VAPID keys are server-owned (whatever the client sends is ignored).
pub async fn save_settings(incoming: NotificationSettings, actor: &str) -> Result<NotificationSettings, String> {
    let stored = load_settings().await;
    if !(1..=65535).contains(&incoming.smtp_port) {
        return Err("SMTP port must be between 1 and 65535".into());
    }
    if !incoming.smtp_from.trim().is_empty() && !crate::rules::is_email(incoming.smtp_from.trim()) {
        return Err("Enter a valid From email address".into());
    }
    let saved = NotificationSettings {
        id: "notifications".into(),
        push_pending: incoming.push_pending,
        push_confirmed: incoming.push_confirmed,
        push_processing: incoming.push_processing,
        push_shipped: incoming.push_shipped,
        push_delivered: incoming.push_delivered,
        push_cancelled: incoming.push_cancelled,
        sms_on_shipped: incoming.sms_on_shipped,
        sms_enabled: incoming.sms_enabled,
        bulksmsbd_api_key: keep_secret(&incoming.bulksmsbd_api_key, &stored.bulksmsbd_api_key),
        bulksmsbd_sender_id: clean(&incoming.bulksmsbd_sender_id, 40),
        sms_cost_per_part_paisa: incoming.sms_cost_per_part_paisa.clamp(0, 100_000),
        vapid_public_key: stored.vapid_public_key.clone(),
        vapid_private_key: stored.vapid_private_key.clone(),
        vapid_subject: clean(&incoming.vapid_subject, 200),
        email_enabled: incoming.email_enabled,
        smtp_host: clean(&incoming.smtp_host, 200),
        smtp_port: incoming.smtp_port,
        smtp_user: clean(&incoming.smtp_user, 200),
        smtp_password: keep_secret(&incoming.smtp_password, &stored.smtp_password),
        smtp_from: clean(&incoming.smtp_from, 254).to_lowercase(),
        smtp_from_name: clean(&incoming.smtp_from_name, 100),
        updated_at: now_ms(),
        updated_by: actor.to_string(),
    };
    col::<NotificationSettings>(NOTIFICATION_SETTINGS)
        .replace_one(bson::doc! { "_id": "notifications" }, &saved)
        .upsert(true)
        .await
        .map_err(|e| e.to_string())?;
    Ok(saved.masked())
}

// ---------- audience ----------

pub const AUDIENCES: [&str; 5] = ["everyone", "ordered", "registered", "guests", "one"];

struct AudienceData {
    subs: Vec<PushSubscription>,
    order_phones: HashSet<String>,
    order_customer_ids: HashSet<String>,
    guest_order_phones: HashSet<String>,
    user_phones: HashSet<String>,
    opt_outs: HashSet<String>,
}

async fn audience_data() -> AudienceData {
    let subs = find_vec(&col::<PushSubscription>(PUSH_SUBSCRIPTIONS), bson::doc! {}, None, None).await.unwrap_or_default();
    let orders = find_vec(&col::<Order>(ORDERS), bson::doc! {}, None, None).await.unwrap_or_default();
    let users = find_vec(&col::<super::auth::UserDoc>(USERS), bson::doc! { "role": "customer" }, None, None).await.unwrap_or_default();
    let opt_outs = find_vec(&col::<SmsOptOut>(SMS_OPT_OUTS), bson::doc! {}, None, None)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|o| phone_key(&o.phone))
        .collect();
    let mut d = AudienceData {
        subs,
        order_phones: HashSet::new(),
        order_customer_ids: HashSet::new(),
        guest_order_phones: HashSet::new(),
        user_phones: HashSet::new(),
        opt_outs,
    };
    for o in &orders {
        let phone = phone_key(&o.phone_digits);
        if valid_mobile(&phone) {
            d.order_phones.insert(phone.clone());
            if o.customer_id.is_empty() {
                d.guest_order_phones.insert(phone);
            }
        }
        if !o.customer_id.is_empty() {
            d.order_customer_ids.insert(o.customer_id.clone());
        }
    }
    for u in &users {
        let phone = phone_key(&u.phone);
        if valid_mobile(&phone) {
            d.user_phones.insert(phone);
        }
    }
    d
}

/// Push devices for a marketing campaign: only `offers_allowed` subscriptions.
fn push_targets(d: &AudienceData, audience: &str, phone: &str) -> Vec<PushSubscription> {
    d.subs
        .iter()
        .filter(|s| s.offers_allowed)
        .filter(|s| match audience {
            "everyone" => true,
            "ordered" => {
                (!s.customer_id.is_empty() && d.order_customer_ids.contains(&s.customer_id))
                    || (!s.phone.is_empty() && d.order_phones.contains(&phone_key(&s.phone)))
            }
            "registered" => !s.customer_id.is_empty(),
            "guests" => s.customer_id.is_empty(),
            "one" => !phone.is_empty() && phone_key(&s.phone) == phone,
            _ => false,
        })
        .cloned()
        .collect()
}

/// SMS numbers for a campaign, opt-outs already removed.
fn sms_targets(d: &AudienceData, audience: &str, phone: &str) -> Vec<String> {
    let sub_phones: HashSet<String> = d.subs.iter().map(|s| phone_key(&s.phone)).filter(|p| valid_mobile(p)).collect();
    let guest_sub_phones: HashSet<String> =
        d.subs.iter().filter(|s| s.customer_id.is_empty()).map(|s| phone_key(&s.phone)).filter(|p| valid_mobile(p)).collect();
    let set: HashSet<String> = match audience {
        "everyone" => d.order_phones.union(&d.user_phones).cloned().chain(sub_phones).collect(),
        "ordered" => d.order_phones.clone(),
        "registered" => d.user_phones.clone(),
        "guests" => d.guest_order_phones.union(&guest_sub_phones).cloned().collect(),
        "one" => {
            if valid_mobile(phone) {
                HashSet::from([phone.to_string()])
            } else {
                HashSet::new()
            }
        }
        _ => HashSet::new(),
    };
    let mut out: Vec<String> = set.into_iter().filter(|p| !d.opt_outs.contains(p)).collect();
    out.sort();
    out
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub push_recipients: i64,
    pub sms_recipients: i64,
    pub sms_parts: i64,
    pub sms_unicode: bool,
    /// Estimated SMS cost in paisa (parts x recipients x configured per-part cost).
    pub sms_cost_paisa: i64,
}

pub async fn preview(channel: &str, audience: &str, phone: &str, message: &str) -> Preview {
    let settings = load_settings().await;
    let d = audience_data().await;
    let phone = phone_key(phone);
    let (parts, unicode) = sms_parts(message);
    let sms_recipients = if channel == "push" { 0 } else { sms_targets(&d, audience, &phone).len() as i64 };
    Preview {
        push_recipients: if channel == "sms" { 0 } else { push_targets(&d, audience, &phone).len() as i64 },
        sms_recipients,
        sms_parts: parts,
        sms_unicode: unicode,
        sms_cost_paisa: parts * sms_recipients * settings.sms_cost_per_part_paisa,
    }
}

// ---------- campaign sender (background) ----------

async fn update_campaign(id: &str, set: bson::Document) {
    let _ = col::<NotificationCampaign>(NOTIFICATION_CAMPAIGNS).update_one(bson::doc! { "_id": id }, bson::doc! { "$set": set }).await;
}

/// Runs one campaign to completion, updating its counts as it goes. Spawned as a
/// background task by the API; also safe to await.
pub async fn run_campaign(campaign: NotificationCampaign) {
    let settings = match push::ensure_vapid().await {
        Ok(s) => s,
        Err(e) => {
            update_campaign(&campaign.id, bson::doc! { "status": "failed", "error": e, "finished_at": now_ms() }).await;
            return;
        }
    };
    let d = audience_data().await;
    let phone = phone_key(&campaign.audience_phone);
    let push_list = if campaign.channel == "sms" { vec![] } else { push_targets(&d, &campaign.audience, &phone) };
    let sms_list = if campaign.channel == "push" { vec![] } else { sms_targets(&d, &campaign.audience, &phone) };
    update_campaign(
        &campaign.id,
        bson::doc! { "push_recipients": push_list.len() as i64, "sms_recipients": sms_list.len() as i64 },
    )
    .await;

    let (mut push_sent, mut push_failed) = (0i64, 0i64);
    if !push_list.is_empty() {
        let payload = serde_json::json!({
            "title": campaign.title,
            "body": campaign.message,
            "link": if campaign.link.is_empty() { "/".to_string() } else { campaign.link.clone() },
            "picture": campaign.picture,
            "tag": format!("campaign-{}", campaign.id),
        });
        for sub in &push_list {
            match push::send_push(sub, &settings, &payload).await {
                push::PushOutcome::Sent => push_sent += 1,
                push::PushOutcome::Gone => {
                    push_failed += 1;
                    let _ = col::<PushSubscription>(PUSH_SUBSCRIPTIONS).delete_one(bson::doc! { "_id": &sub.id }).await;
                }
                push::PushOutcome::Failed(e) => {
                    push_failed += 1;
                    eprintln!("campaign {} push failed: {e}", campaign.id);
                }
            }
            if (push_sent + push_failed) % 20 == 0 {
                update_campaign(&campaign.id, bson::doc! { "push_sent": push_sent, "push_failed": push_failed }).await;
            }
        }
    }

    let (mut sms_sent, mut sms_failed, mut error) = (0i64, 0i64, String::new());
    if !sms_list.is_empty() {
        let text = if campaign.title.is_empty() {
            campaign.message.clone()
        } else {
            format!("{}: {}", campaign.title, campaign.message)
        };
        match sms::send_sms(&settings, &sms_list, &text).await {
            Ok(outcome) => {
                sms_sent = outcome.sent;
                sms_failed = outcome.failed;
                if outcome.failed > 0 {
                    error = outcome.detail;
                }
            }
            Err(e) => {
                sms_failed = sms_list.len() as i64;
                error = e;
            }
        }
    }

    let status = if push_sent + sms_sent == 0 && push_failed + sms_failed > 0 { "failed" } else { "done" };
    update_campaign(
        &campaign.id,
        bson::doc! {
            "push_sent": push_sent, "push_failed": push_failed,
            "sms_sent": sms_sent, "sms_failed": sms_failed,
            "status": status, "error": error, "finished_at": now_ms(),
        },
    )
    .await;
}

// ---------- order-status automation ----------

/// Push (+ shipped SMS) for one order status change. Best-effort, spawned by
/// `change_status` so the order flow never waits on a push service or gateway.
pub async fn on_order_status(order: Order, status: String) {
    let settings = match push::ensure_vapid().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("order notification skipped: {e}");
            return;
        }
    };
    if settings.push_for_status(&status) {
        let phone = phone_key(&order.phone_digits);
        let mut or = vec![];
        if !order.customer_id.is_empty() {
            or.push(bson::doc! { "customer_id": &order.customer_id });
        }
        if !phone.is_empty() {
            or.push(bson::doc! { "phone": &phone });
        }
        if !or.is_empty() {
            let subs = find_vec(
                &col::<PushSubscription>(PUSH_SUBSCRIPTIONS),
                bson::doc! { "order_updates": true, "$or": or },
                None,
                None,
            )
            .await
            .unwrap_or_default();
            for sub in &subs {
                let bn = sub.lang != "en";
                let (title, body) = order_status_message(&status, &order.order_id, bn);
                let payload = serde_json::json!({
                    "title": title,
                    "body": body,
                    "link": "/track-order",
                    "picture": "",
                    "tag": format!("order-{}", order.order_id),
                });
                match push::send_push(sub, &settings, &payload).await {
                    push::PushOutcome::Gone => {
                        let _ = col::<PushSubscription>(PUSH_SUBSCRIPTIONS).delete_one(bson::doc! { "_id": &sub.id }).await;
                    }
                    push::PushOutcome::Failed(e) => eprintln!("order {} push failed: {e}", order.order_id),
                    push::PushOutcome::Sent => {}
                }
            }
        }
    }
    if status == "Shipped" && settings.sms_on_shipped {
        // Language: the customer's subscription if we have one, else Bangla.
        let phone = phone_key(&order.phone_digits);
        let bn = col::<PushSubscription>(PUSH_SUBSCRIPTIONS)
            .find_one(bson::doc! { "phone": &phone })
            .await
            .ok()
            .flatten()
            .map(|s| s.lang != "en")
            .unwrap_or(true);
        let text = shipped_sms(&order.order_id, &order.courier.tracking_code, bn);
        match sms::send_sms(&settings, std::slice::from_ref(&order.phone), &text).await {
            Ok(outcome) if outcome.failed > 0 => eprintln!("order {} shipped SMS failed: {}", order.order_id, outcome.detail),
            Err(e) => eprintln!("order {} shipped SMS skipped: {e}", order.order_id),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(id: &str, customer: &str, phone: &str, offers: bool) -> PushSubscription {
        PushSubscription { id: id.into(), customer_id: customer.into(), phone: phone.into(), offers_allowed: offers, ..Default::default() }
    }

    fn data() -> AudienceData {
        AudienceData {
            subs: vec![
                sub("1", "u1", "01712345678", true),
                sub("2", "", "01912345678", true),
                sub("3", "u2", "01812345678", false),
            ],
            order_phones: HashSet::from(["01712345678".to_string(), "01612345678".to_string()]),
            order_customer_ids: HashSet::from(["u1".to_string()]),
            guest_order_phones: HashSet::from(["01612345678".to_string()]),
            user_phones: HashSet::from(["01712345678".to_string(), "01512345678".to_string()]),
            opt_outs: HashSet::from(["01512345678".to_string()]),
        }
    }

    #[test]
    fn audience_resolution() {
        let d = data();
        let ids = |a: &str, p: &str| push_targets(&d, a, p).iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("everyone", ""), vec!["1", "2"]); // offers_allowed only
        assert_eq!(ids("ordered", ""), vec!["1"]);
        assert_eq!(ids("registered", ""), vec!["1"]);
        assert_eq!(ids("guests", ""), vec!["2"]);
        assert_eq!(ids("one", "01912345678"), vec!["2"]);
        // SMS: everyone = order + user + sub phones, minus opt-outs.
        assert_eq!(
            sms_targets(&d, "everyone", ""),
            vec!["01612345678", "01712345678", "01812345678", "01912345678"]
        );
        assert_eq!(sms_targets(&d, "registered", ""), vec!["01712345678"]); // 015... opted out
        assert_eq!(sms_targets(&d, "guests", ""), vec!["01612345678", "01912345678"]);
        assert!(sms_targets(&d, "one", "01512345678").is_empty()); // opted out, even when named
    }

    #[test]
    fn secret_merge_keeps_stored() {
        assert_eq!(keep_secret("", "stored"), "stored");
        assert_eq!(keep_secret("••••1234", "stored"), "stored");
        assert_eq!(keep_secret(" new-key ", "stored"), "new-key");
    }
}
