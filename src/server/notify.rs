//! Admin bell notifications: one shared entry per event, read state per staffer.
//! Best-effort — a failed insert is logged, never blocks the order/chat/task.

use super::db::{col, new_id, now_ms, ADMIN_NOTIFICATIONS};
use crate::model::AdminNotification;
use crate::rules::clean;

pub async fn notify_admins(kind: &str, title: &str, body: &str, link: &str) {
    let n = AdminNotification {
        id: new_id(),
        kind: kind.to_string(),
        title: clean(title, 160),
        body: clean(body, 300),
        link: link.to_string(),
        created_at: now_ms(),
        ..Default::default()
    };
    if let Err(e) = col::<AdminNotification>(ADMIN_NOTIFICATIONS).insert_one(&n).await {
        eprintln!("notification insert failed ({kind}): {e}");
    }
}
