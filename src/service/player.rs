//! Players: create, rename, delete.

use sqlx::PgPool;

use crate::{
    api::{auth::User, dto, error::ApiError},
    db,
    model::Player,
};

use super::{Result, as_id, begin, lock, within_setup};

pub async fn create_player(
    pool: &PgPool,
    team_id: i64,
    user: &User,
    body: &dto::PlayersRequest,
) -> Result<Player> {
    let game_id = db::team_game(&mut *pool.acquire().await?, team_id)
        .await?
        .ok_or(ApiError::TeamNotFound)?;

    let mut tx = begin(pool, user).await?;

    within_setup(&mut tx, i64::from(game_id), &user.sub).await?;

    let player = db::insert_player(&mut tx, as_id(team_id), &body.name).await?;

    tx.commit().await?;

    Ok(player)
}

pub async fn update_player(
    pool: &PgPool,
    player_id: i64,
    user: &User,
    body: &dto::PlayersRequest,
) -> Result<Player> {
    let (team_id, game_id) = db::player_game(&mut *pool.acquire().await?, player_id)
        .await?
        .ok_or(ApiError::PlayerNotFound)?;

    let mut tx = begin(pool, user).await?;

    lock(&mut tx, i64::from(game_id), &user.sub).await?;
    db::rename_player(&mut tx, as_id(player_id), &body.name).await?;

    tx.commit().await?;

    Ok(Player {
        id: as_id(player_id),
        name: body.name.clone(),
        team_id,
    })
}

pub async fn delete_player(pool: &PgPool, player_id: i64, user: &User) -> Result<()> {
    let (_, game_id) = db::player_game(&mut *pool.acquire().await?, player_id)
        .await?
        .ok_or(ApiError::PlayerNotFound)?;

    let mut tx = begin(pool, user).await?;

    within_setup(&mut tx, i64::from(game_id), &user.sub).await?;
    db::delete_player(&mut tx, as_id(player_id)).await?;

    tx.commit().await?;

    Ok(())
}
