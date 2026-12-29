//! Team management (/admin/team): panel users only. Every function is admin-only server-side;
//! moderators never see the page and cannot call these either.

use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StaffRow {
    pub id: String,
    pub name: String,
    pub email: String,
    /// admin | moderator
    pub role: String,
    pub is_active: bool,
    pub created_at: i64,
    pub removed_at: i64,
    /// True for the signed-in admin, whose own access cannot be changed here.
    pub is_self: bool,
    /// Tasks assigned to them that are not done yet.
    pub open_tasks: i64,
}

pub const STAFF_ROLES: [&str; 2] = ["admin", "moderator"];

#[cfg(feature = "ssr")]
fn row(u: &crate::server::auth::UserDoc, me_id: &str) -> StaffRow {
    StaffRow {
        id: u.id.clone(),
        name: u.full_name.clone(),
        email: u.email.clone(),
        role: u.role.clone(),
        is_active: u.is_active,
        created_at: u.created_at,
        removed_at: u.removed_at,
        is_self: u.id == me_id,
        open_tasks: 0,
    }
}

/// Loads a staff target, refusing self-changes. Returns (me, target).
#[cfg(feature = "ssr")]
async fn target(id: &str) -> Result<(crate::server::auth::UserDoc, crate::server::auth::UserDoc), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    let me = crate::server::auth::require_admin().await?;
    if me.id == id {
        return Err(super::err("You cannot change your own access"));
    }
    let target = col::<UserDoc>(USERS)
        .find_one(bson::doc! { "_id": id })
        .await
        .map_err(super::db_err)?
        .filter(|u| u.is_staff())
        .ok_or_else(|| super::err("Team member not found"))?;
    Ok((me, target))
}

/// The shop must always keep at least one active admin.
#[cfg(feature = "ssr")]
async fn ensure_admin_remains(target: &crate::server::auth::UserDoc) -> Result<(), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    if target.role == "admin" && target.is_active {
        let others = col::<UserDoc>(USERS)
            .count_documents(bson::doc! { "role": "admin", "is_active": true, "_id": { "$ne": &target.id } })
            .await
            .map_err(super::db_err)?;
        if others == 0 {
            return Err(super::err("At least one active admin must remain"));
        }
    }
    Ok(())
}

#[server(input = Json)]
pub async fn staff_list() -> Result<Vec<StaffRow>, ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    let me = crate::server::auth::require_admin().await?;
    let staff = find_vec(
        &col::<UserDoc>(USERS),
        bson::doc! { "role": { "$in": ["admin", "moderator"] } },
        Some(bson::doc! { "created_at": 1 }),
        None,
    )
    .await
    .map_err(super::db_err)?;
    let open = crate::server::tasks::open_counts().await;
    Ok(staff
        .iter()
        .map(|u| StaffRow { open_tasks: open.get(&u.id).copied().unwrap_or(0), ..row(u, &me.id) })
        .collect())
}

/// Adds a panel user with a temporary password the admin hands over.
#[server(input = Json)]
pub async fn staff_create(full_name: String, email: String, password: String, role: String) -> Result<StaffRow, ServerFnError> {
    use crate::rules::*;
    use crate::server::auth::*;
    use crate::server::db::*;
    let me = require_admin().await?;
    if !STAFF_ROLES.contains(&role.as_str()) {
        return Err(super::err("Role must be admin or moderator"));
    }
    let email = email.trim().to_lowercase();
    if full_name.trim().is_empty() || !is_email(&email) {
        return Err(super::err("Enter a name and a valid email address"));
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(super::err(format!("Temporary password must be at least {MIN_PASSWORD} characters")));
    }
    let users = col::<UserDoc>(USERS);
    if let Some(existing) = users.find_one(bson::doc! { "email": &email }).await.map_err(super::db_err)? {
        return Err(super::err(if existing.is_staff() && !existing.is_active {
            "This email belongs to a removed team member — restore them instead"
        } else if existing.is_staff() {
            "This email is already on the team"
        } else {
            "An account with this email already exists; change its role from Customers instead"
        }));
    }
    let user = UserDoc {
        id: new_id(),
        full_name: clean(&full_name, 100),
        email,
        password_hash: hash_password(&password),
        role,
        is_active: true,
        created_at: now_ms(),
        ..Default::default()
    };
    users.insert_one(&user).await.map_err(super::db_err)?;
    Ok(row(&user, &me.id))
}

/// admin <-> moderator. Signs that account out everywhere (token version bump).
#[server(input = Json)]
pub async fn staff_set_role(id: String, role: String) -> Result<(), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    if !STAFF_ROLES.contains(&role.as_str()) {
        return Err(super::err("Role must be admin or moderator"));
    }
    let (_, target) = target(&id).await?;
    if role != "admin" {
        ensure_admin_remains(&target).await?;
    }
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &id }, bson::doc! { "$set": { "role": &role }, "$inc": { "token_version": 1 } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}

/// Removes panel access: account disabled and every session revoked. Restorable.
#[server(input = Json)]
pub async fn staff_remove(id: String) -> Result<(), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    let (_, target) = target(&id).await?;
    ensure_admin_remains(&target).await?;
    col::<UserDoc>(USERS)
        .update_one(
            bson::doc! { "_id": &id },
            bson::doc! { "$set": { "is_active": false, "removed_at": now_ms() }, "$inc": { "token_version": 1 } },
        )
        .await
        .map_err(super::db_err)?;
    Ok(())
}

/// Gives a removed team member their access back. Old sessions stay revoked.
#[server(input = Json)]
pub async fn staff_restore(id: String) -> Result<(), ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    target(&id).await?;
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &id }, bson::doc! { "$set": { "is_active": true, "removed_at": 0 } })
        .await
        .map_err(super::db_err)?;
    Ok(())
}
