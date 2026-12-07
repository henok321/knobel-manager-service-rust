//! Scores: only in a running game, only for the players seated at the table, only by an owner.

use std::collections::HashSet;

use sqlx::PgPool;

use crate::{
    api::{auth::User, dto, error::ApiError},
    db,
    model::{Status, Table},
};

use super::{Result, as_id, begin};

pub async fn update_scores(
    pool: &PgPool,
    table: (i64, i32, i32),
    user: &User,
    body: &dto::ScoresRequest,
) -> Result<Table> {
    let (game_id, round_number, table_number) = table;
    let mut conn = pool.acquire().await?;

    // A stranger gets the same 404 as a missing table: ownership is part of the lookup.
    let table = db::find_table(&mut conn, &user.sub, game_id, round_number, table_number)
        .await?
        .ok_or(ApiError::RoundOrTableNotFound)?;

    let status = db::game_status(&mut conn, game_id)
        .await?
        .ok_or(ApiError::GameNotFound)?;

    if status != Status::InProgress {
        return Err(ApiError::GameNotInProgress);
    }

    let seated: HashSet<i64> = table
        .players
        .iter()
        .map(|player| i64::from(player.id))
        .collect();

    if body.scores.len() != table.players.len()
        || body
            .scores
            .iter()
            .any(|score| !seated.contains(&score.player_id))
    {
        return Err(ApiError::InvalidScore);
    }

    drop(conn);

    let mut tx = begin(pool, user).await?;

    for score in &body.scores {
        db::upsert_score(&mut tx, table.id, as_id(score.player_id), score.score).await?;
    }

    let updated = db::table_by_id(&mut tx, table.id)
        .await?
        .ok_or(ApiError::RoundOrTableNotFound)?;

    tx.commit().await?;

    Ok(updated)
}
