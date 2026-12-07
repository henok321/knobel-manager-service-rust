//! Players of a team.

use sqlx::{PgConnection, Row};

use crate::model::Player;

pub async fn insert_player(
    conn: &mut PgConnection,
    team_id: i32,
    name: &str,
) -> Result<Player, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO players (player_name, team_id) VALUES ($1, $2) RETURNING id, player_name, team_id",
    )
    .bind(name)
    .bind(team_id)
    .fetch_one(conn)
    .await?;

    Ok(Player {
        id: row.try_get("id")?,
        name: row.try_get("player_name")?,
        team_id: row.try_get("team_id")?,
    })
}

/// `(team_id, game_id)` of a player, or `None` when the player does not exist.
pub async fn player_game(
    conn: &mut PgConnection,
    player_id: i64,
) -> Result<Option<(i32, i32)>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT p.team_id, t.game_id FROM players p JOIN teams t ON t.id = p.team_id WHERE p.id = $1",
    )
    .bind(player_id)
    .fetch_optional(conn)
    .await?;

    row.map(|row| {
        Ok((
            row.try_get::<i32, _>("team_id")?,
            row.try_get::<i32, _>("game_id")?,
        ))
    })
    .transpose()
}

pub async fn rename_player(
    conn: &mut PgConnection,
    player_id: i32,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE players SET player_name = $2, updated_at = NOW() WHERE id = $1")
        .bind(player_id)
        .bind(name)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn delete_player(conn: &mut PgConnection, player_id: i32) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM players WHERE id = $1")
        .bind(player_id)
        .execute(conn)
        .await
        .map(|_| ())
}
