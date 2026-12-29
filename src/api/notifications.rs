//! Admin bell: list for the signed-in staffer (with their unread count), mark read.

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
