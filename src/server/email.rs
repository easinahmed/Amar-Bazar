//! SMTP email via lettre. Settings live in `notification_settings` (password
//! masked in the panel). Every attempt is written to `email_logs` first — that row
//! is both the queue record and the audit trail. Without SMTP settings the mail is
//! logged with status "unsent" and the caller is told plainly; nothing pretends
//! to have been delivered.

use super::db::{col, new_id, now_ms, EMAIL_LOGS};
use crate::model::{EmailLog, NotificationSettings};
use lettre::message::{Mailbox, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub const NOT_CONFIGURED: &str =
    "Email is not configured yet. Save the SMTP settings in Notifications settings and switch email on.";

#[derive(Clone, Debug, PartialEq)]
pub struct EmailOutcome {
    /// sent | failed | unsent
    pub status: String,
    pub detail: String,
}

impl EmailOutcome {
    pub fn sent(&self) -> bool {
        self.status == "sent"
    }
}

/// Sends (or honestly logs as unsent) one plain-text email. Never errors:
/// the outcome says what happened.
pub async fn send_email(settings: &NotificationSettings, to: &str, subject: &str, body: &str, kind: &str) -> EmailOutcome {
    let mut log = EmailLog {
        id: new_id(),
        to: to.trim().to_lowercase(),
        subject: subject.to_string(),
        body: body.to_string(),
        kind: kind.to_string(),
        status: "unsent".into(),
        created_at: now_ms(),
        ..Default::default()
    };
    let outcome = if !settings.email_configured() {
        log.error = NOT_CONFIGURED.into();
        EmailOutcome { status: "unsent".into(), detail: NOT_CONFIGURED.into() }
    } else {
        match deliver(settings, &log.to, subject, body).await {
            Ok(()) => {
                log.status = "sent".into();
                log.sent_at = now_ms();
                EmailOutcome { status: "sent".into(), detail: format!("Email sent to {}", log.to) }
            }
            Err(e) => {
                log.status = "failed".into();
                log.error = e.clone();
                EmailOutcome { status: "failed".into(), detail: e }
            }
        }
    };
    if let Err(e) = col::<EmailLog>(EMAIL_LOGS).insert_one(&log).await {
        eprintln!("email log insert failed ({kind}): {e}");
    }
    outcome
}

async fn deliver(settings: &NotificationSettings, to: &str, subject: &str, body: &str) -> Result<(), String> {
    let from_name = if settings.smtp_from_name.trim().is_empty() { "Amar Bazar" } else { settings.smtp_from_name.trim() };
    let from: Mailbox = format!("{from_name} <{}>", settings.smtp_from.trim()).parse().map_err(|e| format!("Bad From address: {e}"))?;
    let to_box: Mailbox = to.parse().map_err(|e| format!("Bad recipient address: {e}"))?;
    let message = Message::builder()
        .from(from)
        .to(to_box)
        .subject(subject)
        .singlepart(SinglePart::plain(body.to_string()))
        .map_err(|e| e.to_string())?;

    let port = if settings.smtp_port > 0 { settings.smtp_port as u16 } else { 587 };
    // 465 = implicit TLS, everything else STARTTLS (587 is the usual submission port).
    let builder = if port == 465 {
        AsyncSmtpTransport::<Tokio1Executor>::relay(settings.smtp_host.trim())
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(settings.smtp_host.trim())
    }
    .map_err(|e| format!("SMTP setup failed: {e}"))?
    .port(port)
    .timeout(Some(std::time::Duration::from_secs(20)));
    let builder = if settings.smtp_user.trim().is_empty() {
        builder
    } else {
        builder.credentials(Credentials::new(settings.smtp_user.trim().to_string(), settings.smtp_password.clone()))
    };
    builder.build().send(message).await.map(|_| ()).map_err(|e| format!("SMTP send failed: {e}"))
}
