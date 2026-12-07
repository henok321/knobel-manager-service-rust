//! Owners: add and remove.

use sqlx::PgPool;

use crate::{
    api::{
        auth::{Authenticator, User},
        error::ApiError,
    },
    db,
    model::Game,
};

use super::{Result, begin, find, lock};

pub async fn add_owner(
    pool: &PgPool,
    game_id: i64,
    user: &User,
    email: &str,
    auth: &dyn Authenticator,
) -> Result<Game> {
    // Authorize before the Firebase lookup so a stranger cannot probe which emails exist.
    find(pool, game_id, &user.sub).await?;

    let Ok(owner) = auth.user_by_email(email).await else {
        return Err(ApiError::UserNotFound);
    };

    let mut tx = begin(pool, user).await?;

    let game = lock(&mut tx, game_id, &user.sub).await?;

    if game
        .owners
        .iter()
        .any(|existing| existing.owner_sub == owner.sub)
    {
        return Err(ApiError::AlreadyOwner);
    }

    db::add_owner(&mut tx, game.id, &owner.sub).await?;

    let updated = db::find_by_id(&mut tx, game_id)
        .await?
        .ok_or(ApiError::GameNotFound)?;

    tx.commit().await?;

    Ok(updated)
}

pub async fn remove_owner(pool: &PgPool, game_id: i64, user: &User, target: &str) -> Result<Game> {
    let mut tx = begin(pool, user).await?;

    let game = lock(&mut tx, game_id, &user.sub).await?;

    if !game.owners.iter().any(|owner| owner.owner_sub == target) {
        return Err(ApiError::GameNotFound);
    }

    if game.owners.len() <= 1 {
        return Err(ApiError::LastOwner);
    }

    db::remove_owner(&mut tx, game.id, target).await?;

    let updated = db::find_by_id(&mut tx, game_id)
        .await?
        .ok_or(ApiError::GameNotFound)?;

    tx.commit().await?;

    Ok(updated)
}
