use crate::model::Combo;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

// ---------- storefront ----------

/// Active combos, newest first, priced against the live catalog.
#[server(input = Json)]
pub async fn list_combos() -> Result<Vec<Combo>, ServerFnError> {
    use crate::server::db::*;
    let mut combos = find_vec(
        &col::<Combo>(COMBOS),
        bson::doc! { "is_active": true },
        Some(bson::doc! { "created_at": -1 }),
        None,
    )
    .await
    .map_err(super::db_err)?;
    crate::server::combos::price_combos(&mut combos).await;
    Ok(combos.into_iter().map(crate::server::combos::public_combo).collect())
}

/// One active combo by slug (or id).
#[server(input = Json)]
pub async fn get_combo(slug: String) -> Result<Option<Combo>, ServerFnError> {
    Ok(crate::server::combos::find_combo(&slug, true).await.map(crate::server::combos::public_combo))
}

// ---------- admin ----------

/// Every combo with cost prices, hidden ones included.
#[server(input = Json)]
pub async fn admin_combos() -> Result<Vec<Combo>, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let mut combos = find_vec(&col::<Combo>(COMBOS), bson::doc! {}, Some(bson::doc! { "created_at": -1 }), None)
        .await
        .map_err(super::db_err)?;
    crate::server::combos::price_combos(&mut combos).await;
    Ok(combos)
}

#[cfg(feature = "ssr")]
async fn unique_combo_slug(base: &str, except_id: &str) -> Result<String, ServerFnError> {
    use crate::server::db::*;
    let base = if base.is_empty() { "combo".to_string() } else { base.to_string() };
    for n in 0..1000 {
        let slug = if n == 0 { base.clone() } else { format!("{base}-{n}") };
        let taken = col::<Combo>(COMBOS)
            .find_one(bson::doc! { "slug": &slug, "_id": { "$ne": except_id } })
            .await
            .map_err(super::db_err)?;
        if taken.is_none() {
            return Ok(slug);
        }
    }
    Err(super::err("Could not find a free combo address"))
}

/// Create or edit. Renaming keeps the slug unless the slug itself is edited;
/// `separately_price` and component snapshots are recomputed from the catalog.
#[server(input = Json)]
pub async fn save_combo(combo: Combo) -> Result<Combo, ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let mut c = combo;
    if !c.images.iter().all(|u| crate::server::cloudinary::is_allowed_image_url(u)) {
        return Err(super::err("Combo images must be Cloudinary uploads"));
    }
    let combos = col::<Combo>(COMBOS);
    let old = if c.id.is_empty() {
        None
    } else {
        Some(combos.find_one(bson::doc! { "_id": &c.id }).await.map_err(super::db_err)?.ok_or_else(|| super::err("Combo not found"))?)
    };
    crate::server::combos::validate_and_price(&mut c).await.map_err(super::err)?;
    let wanted = if !c.slug.trim().is_empty() {
        crate::rules::slugify(&c.slug)
    } else if let Some(old) = &old {
        old.slug.clone()
    } else {
        crate::rules::slugify(&c.name)
    };
    c.slug = unique_combo_slug(&wanted, &c.id).await?;
    let now = now_ms();
    c.updated_at = now;
    if let Some(old) = old {
        c.created_at = old.created_at;
        combos.replace_one(bson::doc! { "_id": &c.id }, &c).await.map_err(super::db_err)?;
    } else {
        c.id = new_id();
        c.created_at = now;
        combos.insert_one(&c).await.map_err(super::db_err)?;
    }
    Ok(c)
}

#[server(input = Json)]
pub async fn set_combo_active(id: String, active: bool) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let r = col::<Combo>(COMBOS)
        .update_one(bson::doc! { "_id": &id }, bson::doc! { "$set": { "is_active": active, "updated_at": now_ms() } })
        .await
        .map_err(super::db_err)?;
    if r.matched_count == 0 {
        return Err(super::err("Combo not found"));
    }
    Ok(())
}

#[server(input = Json)]
pub async fn delete_combo(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let r = col::<Combo>(COMBOS).delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    if r.deleted_count == 0 {
        return Err(super::err("Combo not found"));
    }
    Ok(())
}
