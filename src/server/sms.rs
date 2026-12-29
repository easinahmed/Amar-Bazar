//! BulkSMSBD SMS gateway. Credentials come from `notification_settings` (masked in
//! the panel); until the boss saves an API key + sender ID every send is a clear
//! "not configured" error and nothing is attempted. `sms_opt_outs` is always
//! respected, whatever the caller passes in.

use super::db::{col, find_vec, SMS_OPT_OUTS};
use crate::model::{NotificationSettings, SmsOptOut};
use crate::rules::{phone_key, sms_parts, valid_mobile};
use std::collections::HashSet;

pub const NOT_CONFIGURED: &str =
    "SMS is not configured yet. Save the BulkSMSBD API key and sender ID in Notifications settings and switch SMS on.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmsOutcome {
    pub sent: i64,
    pub failed: i64,
    /// Phones dropped before sending (opted out, invalid or duplicate).
    pub skipped: i64,
    pub detail: String,
}

/// Normalises, de-duplicates and drops invalid numbers. Pure; opt-out filtering
/// happens in `send_sms` against the database.
pub fn clean_phones(phones: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    phones
        .iter()
        .map(|p| phone_key(p))
        .filter(|p| valid_mobile(p) && seen.insert(p.clone()))
        .collect()
}

async fn opted_out() -> HashSet<String> {
    find_vec(&col::<SmsOptOut>(SMS_OPT_OUTS), bson::doc! {}, None, None)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|o| phone_key(&o.phone))
        .collect()
}

/// BulkSMSBD answers JSON like {"response_code":202,"success_message":"..."} for a
/// queued SMS; anything else carries an error_message. Pure so it is testable
/// without a live key.
pub fn parse_send_response(v: &serde_json::Value) -> Result<String, String> {
    let code = v["response_code"].as_i64().or_else(|| v["response_code"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
    if code == 202 {
        Ok(v["success_message"].as_str().unwrap_or("SMS queued").to_string())
    } else {
        let msg = v["error_message"].as_str().filter(|s| !s.is_empty()).unwrap_or("BulkSMSBD refused the SMS");
        Err(format!("{msg} (code {code})"))
    }
}

/// Balance response: {"response_code":202,"balance":"123.45"} (taka, as string).
pub fn parse_balance_response(v: &serde_json::Value) -> Result<String, String> {
    let code = v["response_code"].as_i64().or_else(|| v["response_code"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
    if code == 202 {
        let balance = v["balance"].as_str().map(str::to_string).or_else(|| v["balance"].as_f64().map(|b| format!("{b:.2}"))).unwrap_or_default();
        if balance.is_empty() {
            Err("BulkSMSBD did not return a balance".into())
        } else {
            Ok(balance)
        }
    } else {
        let msg = v["error_message"].as_str().filter(|s| !s.is_empty()).unwrap_or("BulkSMSBD refused the balance check");
        Err(format!("{msg} (code {code})"))
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build().map_err(|e| e.to_string())
}

/// Sends one message to many phones (chunks of 50 numbers per API call).
/// Errors only when SMS is unconfigured or the message is empty; per-chunk
/// failures are counted in the outcome.
pub async fn send_sms(settings: &NotificationSettings, phones: &[String], message: &str) -> Result<SmsOutcome, String> {
    if !settings.sms_configured() {
        return Err(NOT_CONFIGURED.into());
    }
    let message = message.trim();
    if message.is_empty() {
        return Err("Write the SMS message first".into());
    }
    let cleaned = clean_phones(phones);
    let opt_outs = opted_out().await;
    let targets: Vec<String> = cleaned.iter().filter(|p| !opt_outs.contains(*p)).cloned().collect();
    let mut outcome = SmsOutcome { skipped: (phones.len() - targets.len()) as i64, ..Default::default() };
    if targets.is_empty() {
        outcome.detail = "No reachable numbers (all invalid or opted out)".into();
        return Ok(outcome);
    }
    let (_, unicode) = sms_parts(message);
    let client = client()?;
    for chunk in targets.chunks(50) {
        let numbers = chunk.iter().map(|p| format!("88{p}")).collect::<Vec<_>>().join(",");
        let resp = client
            .post("https://bulksmsbd.net/api/smsapi")
            .form(&[
                ("api_key", settings.bulksmsbd_api_key.trim()),
                ("type", if unicode { "unicode" } else { "text" }),
                ("number", numbers.as_str()),
                ("senderid", settings.bulksmsbd_sender_id.trim()),
                ("message", message),
            ])
            .send()
            .await;
        let result = match resp {
            Ok(r) => match r.json::<serde_json::Value>().await {
                Ok(v) => parse_send_response(&v),
                Err(e) => Err(format!("Unreadable BulkSMSBD reply: {e}")),
            },
            Err(e) => Err(format!("BulkSMSBD request failed: {e}")),
        };
        match result {
            Ok(detail) => {
                outcome.sent += chunk.len() as i64;
                outcome.detail = detail;
            }
            Err(e) => {
                outcome.failed += chunk.len() as i64;
                outcome.detail = e;
            }
        }
    }
    Ok(outcome)
}

/// Current BulkSMSBD balance in taka, as the API reports it.
pub async fn balance(settings: &NotificationSettings) -> Result<String, String> {
    if settings.bulksmsbd_api_key.trim().is_empty() {
        return Err(NOT_CONFIGURED.into());
    }
    let v: serde_json::Value = client()?
        .post("https://bulksmsbd.net/api/getBalanceApi")
        .form(&[("api_key", settings.bulksmsbd_api_key.trim())])
        .send()
        .await
        .map_err(|e| format!("BulkSMSBD request failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Unreadable BulkSMSBD reply: {e}"))?;
    parse_balance_response(&v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_cleaned_and_deduped() {
        let input = vec!["+8801712345678".into(), "01712-345678".into(), "123".into(), "01912345678".into()];
        assert_eq!(clean_phones(&input), vec!["01712345678", "01912345678"]);
    }

    #[test]
    fn response_parsing() {
        assert!(parse_send_response(&serde_json::json!({"response_code": 202, "success_message": "SMS Submitted Successfully"})).is_ok());
        assert!(parse_send_response(&serde_json::json!({"response_code": "202"})).is_ok());
        let err = parse_send_response(&serde_json::json!({"response_code": 1002, "error_message": "Sender Id/Masking Not Found"})).unwrap_err();
        assert!(err.contains("1002"));
        assert_eq!(parse_balance_response(&serde_json::json!({"response_code": 202, "balance": "55.20"})).unwrap(), "55.20");
        assert!(parse_balance_response(&serde_json::json!({"response_code": 1001})).is_err());
    }
}
