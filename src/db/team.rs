//! Teams of a game.

use sqlx::{PgConnection, Row};

pub async fn insert_team(
    conn: &mut PgConnection,
    game_id: i32,
    name: &str,
) -> Result<i32, sqlx::Error> {
    let row = sqlx::query("INSERT INTO teams (team_name, game_id) VALUES ($1, $2) RETURNING id")
        .bind(name)
        .bind(game_id)
        .fetch_one(conn)
        .await?;

    row.try_get("id")
}

pub async fn rename_team(
    conn: &mut PgConnection,
    team_id: i32,
    name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE teams SET team_name = $2, updated_at = NOW() WHERE id = $1")
        .bind(team_id)
        .bind(name)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn delete_team(conn: &mut PgConnection, team_id: i32) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM teams WHERE id = $1")
        .bind(team_id)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn team_game(conn: &mut PgConnection, team_id: i64) -> Result<Option<i32>, sqlx::Error> {
    let row = sqlx::query("SELECT game_id FROM teams WHERE id = $1")
        .bind(team_id)
        .fetch_optional(conn)
        .await?;

    row.map(|row| row.try_get("game_id")).transpose()
}
