//! Support conversations: settings doc, message append, idle sweep, guest rate limit.

use super::db::{col, find_vec, new_id, now_ms, CONVERSATIONS, MESSAGES, SUPPORT_SETTINGS};
use crate::model::{ChatMessage, Conversation, SupportSettings};
use crate::rules::clean;
use bson::doc;
use leptos::prelude::ServerFnError;
use std::collections::HashMap;
use std::sync::Mutex;

fn db_err(e: impl std::fmt::Display) -> ServerFnError {
    eprintln!("database error: {e}");
    ServerFnError::new("Something went wrong. Please try again.")
}

pub async fn load_settings() -> Result<SupportSettings, ServerFnError> {
    Ok(col::<SupportSettings>(SUPPORT_SETTINGS)
        .find_one(doc! { "_id": "support" })
        .await
        .map_err(db_err)?
        .unwrap_or_default())
}

pub async fn save_settings(mut s: SupportSettings, actor: &str) -> Result<SupportSettings, ServerFnError> {
    s.id = "support".into();
    s.whatsapp_number = clean(&s.whatsapp_number, 20);
    s.updated_at = now_ms();
    s.updated_by = actor.to_string();
    col::<SupportSettings>(SUPPORT_SETTINGS)
        .replace_one(doc! { "_id": "support" }, &s)
        .upsert(true)
        .await
        .map_err(db_err)?;
    Ok(s)
}

pub async fn find(id: &str) -> Option<Conversation> {
    col::<Conversation>(CONVERSATIONS).find_one(doc! { "_id": id }).await.ok()?
}

pub async fn find_by_token(token: &str) -> Option<Conversation> {
    if token.len() < 16 {
        return None;
    }
    col::<Conversation>(CONVERSATIONS).find_one(doc! { "guest_token": token, "kind": "chat" }).await.ok()?
}

pub async fn messages_of(conversation_id: &str) -> Vec<ChatMessage> {
    find_vec(&col::<ChatMessage>(MESSAGES), doc! { "conversation_id": conversation_id }, Some(doc! { "at": 1, "_id": 1 }), Some(500))
        .await
        .unwrap_or_default()
}

pub async fn save_conversation(c: &Conversation) -> Result<(), ServerFnError> {
    col::<Conversation>(CONVERSATIONS).replace_one(doc! { "_id": &c.id }, c).await.map_err(db_err)?;
    Ok(())
}

/// Inserts a message and folds it into the conversation counters/preview.
/// Returns true when this is the first unread staff message (bell-worthy).
pub async fn add_message(c: &mut Conversation, from: &str, author_name: &str, text: &str, unsent: bool) -> Result<bool, ServerFnError> {
    let now = now_ms();
    let msg = ChatMessage {
        id: new_id(),
        conversation_id: c.id.clone(),
        from: from.into(),
        author_name: clean(author_name, 100),
        text: clean(text, 2000),
        at: now,
        read: from == "system",
        unsent,
    };
    col::<ChatMessage>(MESSAGES).insert_one(&msg).await.map_err(db_err)?;
    let first_unread = from == "customer" && c.unread_staff == 0;
    match from {
        "customer" => c.unread_staff += 1,
        "staff" => c.unread_customer += 1,
        _ => {}
    }
    c.last_message = msg.text.chars().take(120).collect();
    c.last_message_at = now;
    c.updated_at = now;
    save_conversation(c).await?;
    Ok(first_unread)
}

/// Lazy sweep: end live chats idle for more than 24h. Runs on inbox/widget loads.
pub async fn sweep_idle() {
    let now = now_ms();
    let cutoff = now - 24 * 3600 * 1000;
    let _ = col::<Conversation>(CONVERSATIONS)
        .update_many(
            doc! { "kind": "chat", "status": { "$in": ["waiting", "active"] }, "last_message_at": { "$gt": 0, "$lt": cutoff } },
            doc! { "$set": { "status": "ended", "updated_at": now } },
        )
        .await;
}

/// Simple per-guest-token cooldown for message sends (in-process).
pub fn guest_cooldown_ok(token: &str) -> bool {
    static LAST: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);
    let now = now_ms();
    let mut guard = LAST.lock().unwrap_or_else(|p| p.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if map.len() > 5000 {
        map.retain(|_, at| now - *at < 60_000);
    }
    match map.get(token) {
        Some(at) if now - at < 1200 => false,
        _ => {
            map.insert(token.to_string(), now);
            true
        }
    }
}

/// The guest token never reaches the admin panel.
pub fn admin_view(mut c: Conversation) -> Conversation {
    c.guest_token = String::new();
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_blocks_burst() {
        assert!(guest_cooldown_ok("token-aaa-test"));
        assert!(!guest_cooldown_ok("token-aaa-test"));
        assert!(guest_cooldown_ok("token-bbb-test"));
    }

    #[test]
    fn admin_view_hides_token() {
        let c = Conversation { guest_token: "secret".into(), ..Default::default() };
        assert!(admin_view(c).guest_token.is_empty());
    }
}
