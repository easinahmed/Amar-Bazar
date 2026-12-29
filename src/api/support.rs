//! Conversations: storefront support chat (guest token + polling), contact form,
//! and the admin inbox. Contact replies are stored and marked unsent until mail
//! infra lands (Phase 10); WhatsApp is the fallback channel.

use crate::model::{ChatMessage, Conversation, SupportSettings};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

/// What the storefront widget renders: settings + the guest's thread (if any).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChatState {
    pub chat_enabled: bool,
    pub whatsapp_number: String,
    pub conversation: Option<Conversation>,
    pub messages: Vec<ChatMessage>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AdminThread {
    pub conversation: Conversation,
    pub messages: Vec<ChatMessage>,
}

#[cfg(feature = "ssr")]
async fn state_for(c: Option<Conversation>) -> Result<ChatState, ServerFnError> {
    use crate::server::support as core;
    let settings = core::load_settings().await?;
    let messages = match &c {
        Some(c) => core::messages_of(&c.id).await,
        None => vec![],
    };
    Ok(ChatState { chat_enabled: settings.chat_enabled, whatsapp_number: settings.whatsapp_number, conversation: c, messages })
}

/// Public: the widget needs chat on/off + WhatsApp number before sign-in.
#[server(input = Json)]
pub async fn support_settings_get() -> Result<SupportSettings, ServerFnError> {
    crate::server::support::load_settings().await
}

#[server(input = Json)]
pub async fn support_settings_save(settings: SupportSettings) -> Result<SupportSettings, ServerFnError> {
    let me = crate::server::auth::require_staff().await?;
    crate::server::support::save_settings(settings, &me.full_name).await
}

/// Starts a chat, or resumes the guest's live one when their token still matches.
#[server(input = Json)]
pub async fn chat_start(name: String, phone: String, lang: String, token: String) -> Result<ChatState, ServerFnError> {
    use crate::rules::{clean, phone_key, valid_mobile};
    use crate::server::db::*;
    use crate::server::support as core;
    core::sweep_idle().await;
    if let Some(existing) = core::find_by_token(&token).await {
        if existing.status != "ended" {
            return state_for(Some(existing)).await;
        }
    }
    let settings = core::load_settings().await?;
    if !settings.chat_enabled {
        return Err(super::err("Live chat is off right now. Please use WhatsApp or the contact form."));
    }
    let phone = phone_key(&phone);
    if !phone.is_empty() && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX), or leave it empty"));
    }
    let now = now_ms();
    let c = Conversation {
        id: new_id(),
        kind: "chat".into(),
        customer_name: clean(&name, 100),
        phone,
        lang: if lang == "en" { "en".into() } else { "bn".into() },
        status: "waiting".into(),
        guest_token: format!("{}{}", new_id(), new_id()),
        last_message_at: now,
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    col::<Conversation>(CONVERSATIONS).insert_one(&c).await.map_err(super::db_err)?;
    crate::server::notify::notify_admins(
        "message",
        "New support chat",
        if c.customer_name.is_empty() { "A visitor started a chat" } else { &c.customer_name },
        "/admin/conversations",
    )
    .await;
    state_for(Some(c)).await
}

#[server(input = Json)]
pub async fn chat_send(token: String, text: String) -> Result<ChatState, ServerFnError> {
    use crate::rules::clean;
    use crate::server::support as core;
    let text = clean(&text, 2000);
    if text.is_empty() {
        return Err(super::err("Write a message first"));
    }
    if !core::guest_cooldown_ok(&token) {
        return Err(super::err("Please wait a moment before sending again"));
    }
    core::sweep_idle().await;
    let mut c = core::find_by_token(&token).await.ok_or_else(|| super::err("Chat not found. Start a new chat."))?;
    if c.status == "ended" {
        return Err(super::err("This chat has ended. Start a new chat."));
    }
    let who = if c.customer_name.is_empty() { "Customer".to_string() } else { c.customer_name.clone() };
    let first_unread = core::add_message(&mut c, "customer", &who, &text, false).await?;
    if first_unread {
        crate::server::notify::notify_admins("message", &format!("Message from {who}"), &text, "/admin/conversations").await;
    }
    state_for(Some(c)).await
}

/// Poll while the widget is open; also marks staff replies as seen by the guest.
#[server(input = Json)]
pub async fn chat_poll(token: String) -> Result<ChatState, ServerFnError> {
    use crate::server::db::*;
    use crate::server::support as core;
    core::sweep_idle().await;
    let Some(mut c) = core::find_by_token(&token).await else {
        return state_for(None).await;
    };
    if c.unread_customer > 0 {
        c.unread_customer = 0;
        let _ = core::save_conversation(&c).await;
        let _ = col::<ChatMessage>(MESSAGES)
            .update_many(bson::doc! { "conversation_id": &c.id, "from": "staff" }, bson::doc! { "$set": { "read": true } })
            .await;
    }
    state_for(Some(c)).await
}

/// Contact form -> a contact conversation in the same inbox.
#[server(input = Json)]
pub async fn contact_submit(name: String, phone: String, email: String, subject: String, message: String) -> Result<(), ServerFnError> {
    use crate::rules::{clean, is_email, phone_key, valid_mobile};
    use crate::server::db::*;
    use crate::server::support as core;
    let name = clean(&name, 100);
    let email = clean(&email, 254).to_lowercase();
    let phone = phone_key(&phone);
    let message = clean(&message, 4000);
    if name.is_empty() || message.is_empty() {
        return Err(super::err("Your name and message are required"));
    }
    if !is_email(&email) {
        return Err(super::err("Enter a valid email address so we can reply"));
    }
    if !phone.is_empty() && !valid_mobile(&phone) {
        return Err(super::err("Enter a valid mobile number (01XXXXXXXXX), or leave it empty"));
    }
    let now = now_ms();
    let mut c = Conversation {
        id: new_id(),
        kind: "contact".into(),
        customer_name: name.clone(),
        phone,
        email,
        lang: "bn".into(),
        subject: clean(&subject, 160),
        status: "new".into(),
        last_message_at: now,
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    col::<Conversation>(CONVERSATIONS).insert_one(&c).await.map_err(super::db_err)?;
    core::add_message(&mut c, "customer", &name, &message, false).await?;
    crate::server::notify::notify_admins(
        "contact",
        &format!("Contact message from {name}"),
        if c.subject.is_empty() { &message } else { &c.subject },
        "/admin/conversations",
    )
    .await;
    Ok(())
}

/// filter: all | waiting | active | ended | contact | unread
#[server(input = Json)]
pub async fn admin_conversations(filter: String, q: String) -> Result<Vec<Conversation>, ServerFnError> {
    use crate::server::db::*;
    use crate::server::support as core;
    crate::server::auth::require_staff().await?;
    core::sweep_idle().await;
    let mut f = bson::doc! {};
    match filter.as_str() {
        "waiting" | "active" | "ended" => {
            f.insert("kind", "chat");
            f.insert("status", &filter);
        }
        "contact" => {
            f.insert("kind", "contact");
        }
        "unread" => {
            f.insert("unread_staff", bson::doc! { "$gt": 0 });
        }
        _ => {}
    }
    let q = q.trim();
    if !q.is_empty() {
        let rx = bson::Regex { pattern: regex_escape(q), options: "i".into() };
        f.insert(
            "$or",
            vec![
                bson::doc! { "customer_name": &rx },
                bson::doc! { "phone": &rx },
                bson::doc! { "email": &rx },
                bson::doc! { "subject": &rx },
                bson::doc! { "last_message": &rx },
            ],
        );
    }
    let rows = find_vec(&col::<Conversation>(CONVERSATIONS), f, Some(bson::doc! { "last_message_at": -1 }), Some(200))
        .await
        .map_err(super::db_err)?;
    Ok(rows.into_iter().map(core::admin_view).collect())
}

/// Opens a thread and marks the customer's messages read by staff.
#[server(input = Json)]
pub async fn admin_conversation(id: String) -> Result<AdminThread, ServerFnError> {
    use crate::server::db::*;
    use crate::server::support as core;
    crate::server::auth::require_staff().await?;
    core::sweep_idle().await;
    let mut c = core::find(&id).await.ok_or_else(|| super::err("Conversation not found"))?;
    if c.unread_staff > 0 {
        c.unread_staff = 0;
        core::save_conversation(&c).await?;
        let _ = col::<ChatMessage>(MESSAGES)
            .update_many(bson::doc! { "conversation_id": &c.id, "from": "customer" }, bson::doc! { "$set": { "read": true } })
            .await;
    }
    let messages = core::messages_of(&c.id).await;
    Ok(AdminThread { conversation: core::admin_view(c), messages })
}

#[server(input = Json)]
pub async fn admin_reply(id: String, text: String) -> Result<AdminThread, ServerFnError> {
    use crate::rules::clean;
    use crate::server::support as core;
    let me = crate::server::auth::require_staff().await?;
    let text = clean(&text, 4000);
    if text.is_empty() {
        return Err(super::err("Write a reply first"));
    }
    let mut c = core::find(&id).await.ok_or_else(|| super::err("Conversation not found"))?;
    // Contact replies go by email when SMTP is configured (Phase 10); otherwise
    // the reply is stored and flagged unsent in the thread, as before.
    let mut unsent = false;
    if c.kind == "contact" {
        let settings = crate::server::notifications::load_settings().await;
        let subject = if c.subject.is_empty() { "Reply from Amar Bazar".to_string() } else { format!("Re: {}", c.subject) };
        let outcome = crate::server::email::send_email(&settings, &c.email, &subject, &text, "contact_reply").await;
        unsent = !outcome.sent();
    }
    if c.kind == "chat" {
        if c.status == "ended" {
            return Err(super::err("This chat has ended. Reopen it to reply."));
        }
        c.status = "active".into();
        if c.assigned_to.is_empty() {
            c.assigned_to = me.id.clone();
            c.assigned_name = me.full_name.clone();
        }
    } else if c.status != "closed" {
        c.status = "replied".into();
    }
    core::add_message(&mut c, "staff", &me.full_name, &text, unsent).await?;
    let messages = core::messages_of(&c.id).await;
    Ok(AdminThread { conversation: core::admin_view(c), messages })
}

/// accept | takeover | end | close | reopen
#[server(input = Json)]
pub async fn admin_conversation_action(id: String, action: String) -> Result<AdminThread, ServerFnError> {
    use crate::server::support as core;
    let me = crate::server::auth::require_staff().await?;
    let mut c = core::find(&id).await.ok_or_else(|| super::err("Conversation not found"))?;
    match (c.kind.as_str(), action.as_str()) {
        ("chat", "accept") | ("chat", "takeover") => {
            if c.status == "ended" {
                return Err(super::err("This chat has ended"));
            }
            c.status = "active".into();
            c.assigned_to = me.id.clone();
            c.assigned_name = me.full_name.clone();
            core::add_message(&mut c, "system", "", &format!("{} joined the chat", me.full_name), false).await?;
        }
        ("chat", "end") | ("chat", "close") => {
            c.status = "ended".into();
            core::add_message(&mut c, "system", "", "Chat ended by support", false).await?;
        }
        ("chat", "reopen") => {
            c.status = "waiting".into();
            c.assigned_to = String::new();
            c.assigned_name = String::new();
            core::save_conversation(&c).await?;
        }
        ("contact", "close") | ("contact", "end") => {
            c.status = "closed".into();
            core::save_conversation(&c).await?;
        }
        ("contact", "reopen") => {
            c.status = "new".into();
            core::save_conversation(&c).await?;
        }
        ("contact", "accept") | ("contact", "takeover") => {
            c.assigned_to = me.id.clone();
            c.assigned_name = me.full_name.clone();
            core::save_conversation(&c).await?;
        }
        _ => return Err(super::err("Unknown action")),
    }
    let messages = core::messages_of(&c.id).await;
    Ok(AdminThread { conversation: core::admin_view(c), messages })
}
