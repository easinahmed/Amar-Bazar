use crate::model::PublicUser;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

/// The signed-in account, if any.
#[server(input = Json)]
pub async fn me() -> Result<Option<PublicUser>, ServerFnError> {
    Ok(crate::server::auth::current_user().await.map(|u| u.public()))
}

#[server(input = Json)]
pub async fn login(email: String, password: String) -> Result<PublicUser, ServerFnError> {
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let user = col::<UserDoc>(USERS)
        .find_one(bson::doc! { "email": email.trim().to_lowercase() })
        .await
        .map_err(super::db_err)?;
    let Some(user) = user.filter(|u| verify_password(&password, &u.password_hash)) else {
        return Err(super::err("Invalid email or password"));
    };
    if !user.is_active {
        return Err(super::err("Your account has been disabled. Please contact support."));
    }
    start_session(&user);
    Ok(user.public())
}

#[server(input = Json)]
pub async fn logout() -> Result<(), ServerFnError> {
    crate::server::auth::end_session();
    Ok(())
}

#[server(input = Json)]
pub async fn register(full_name: String, email: String, password: String, phone: String) -> Result<PublicUser, ServerFnError> {
    use crate::rules::*;
    use crate::server::auth::*;
    use crate::server::db::{col, new_id, now_ms, USERS};
    let email = email.trim().to_lowercase();
    if full_name.trim().is_empty() || !is_email(&email) {
        return Err(super::err("Enter your name and a valid email address"));
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(super::err(format!("Password must be at least {MIN_PASSWORD} characters")));
    }
    let users = col::<UserDoc>(USERS);
    if users.find_one(bson::doc! { "email": &email }).await.map_err(super::db_err)?.is_some() {
        return Err(super::err("An account with this email already exists"));
    }
    let user = UserDoc {
        id: new_id(),
        full_name: clean(&full_name, 100),
        email,
        password_hash: hash_password(&password),
        phone: clean(&phone, 20),
        role: "customer".into(),
        is_active: true,
        created_at: now_ms(),
        ..Default::default()
    };
    users.insert_one(&user).await.map_err(super::db_err)?;
    start_session(&user);
    Ok(user.public())
}

#[server(input = Json)]
pub async fn update_profile(full_name: String, phone: String, address: String) -> Result<PublicUser, ServerFnError> {
    use crate::rules::clean;
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let mut u = require_user().await?;
    if !full_name.trim().is_empty() {
        u.full_name = clean(&full_name, 100);
    }
    u.phone = clean(&phone, 20);
    u.address = clean(&address, 300);
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &u.id }, bson::doc! { "$set": { "full_name": &u.full_name, "phone": &u.phone, "address": &u.address } })
        .await
        .map_err(super::db_err)?;
    Ok(u.public())
}

/// Changing the password ends every other session (token version bump) and renews this one.
#[server(input = Json)]
pub async fn change_password(current: String, new_password: String) -> Result<(), ServerFnError> {
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let mut u = require_user().await?;
    if !verify_password(&current, &u.password_hash) {
        return Err(super::err("Your current password is wrong"));
    }
    if new_password.chars().count() < crate::rules::MIN_PASSWORD {
        return Err(super::err("Password must be at least 8 characters"));
    }
    u.password_hash = hash_password(&new_password);
    u.token_version += 1;
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &u.id }, bson::doc! { "$set": { "password_hash": &u.password_hash, "token_version": u.token_version } })
        .await
        .map_err(super::db_err)?;
    start_session(&u);
    Ok(())
}

/// Renames the signed-in account only (Settings account card); phone/address untouched.
#[server(input = Json)]
pub async fn update_name(full_name: String) -> Result<PublicUser, ServerFnError> {
    use crate::rules::clean;
    use crate::server::auth::*;
    use crate::server::db::{col, USERS};
    let mut u = require_user().await?;
    if full_name.trim().is_empty() {
        return Err(super::err("Name is required"));
    }
    u.full_name = clean(&full_name, 100);
    col::<UserDoc>(USERS)
        .update_one(bson::doc! { "_id": &u.id }, bson::doc! { "$set": { "full_name": &u.full_name } })
        .await
        .map_err(super::db_err)?;
    Ok(u.public())
}
