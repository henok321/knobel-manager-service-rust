//! Rounds, tables and scores.

use sqlx::{PgConnection, Row};

use crate::model::{Player, Score, Table};

/// Deletes scores explicitly before their tables so the audit trigger still resolves a game for
/// them; the rest is not audited.
pub async fn reset_tables(conn: &mut PgConnection, game_id: i32) -> Result<(), sqlx::Error> {
    for sql in [
        "DELETE FROM scores WHERE table_id IN (
             SELECT gt.id FROM game_tables gt JOIN rounds r ON r.id = gt.round_id WHERE r.game_id = $1)",
        "DELETE FROM table_players WHERE game_table_id IN (
             SELECT gt.id FROM game_tables gt JOIN rounds r ON r.id = gt.round_id WHERE r.game_id = $1)",
        "DELETE FROM game_tables WHERE round_id IN (SELECT id FROM rounds WHERE game_id = $1)",
        "DELETE FROM rounds WHERE game_id = $1",
    ] {
        sqlx::query(sql)
            .bind(game_id)
            .execute(&mut *conn)
            .await?;
    }

    Ok(())
}

pub async fn insert_round(
    conn: &mut PgConnection,
    game_id: i32,
    round_number: i32,
) -> Result<i32, sqlx::Error> {
    let row =
        sqlx::query("INSERT INTO rounds (round_number, game_id) VALUES ($1, $2) RETURNING id")
            .bind(round_number)
            .bind(game_id)
            .fetch_one(conn)
            .await?;

    row.try_get("id")
}

pub async fn insert_table(
    conn: &mut PgConnection,
    round_id: i32,
    table_number: i32,
    player_ids: &[i32],
) -> Result<(), sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO game_tables (table_number, round_id) VALUES ($1, $2) RETURNING id",
    )
    .bind(table_number)
    .bind(round_id)
    .fetch_one(&mut *conn)
    .await?;

    let table_id: i32 = row.try_get("id")?;

    sqlx::query(
        "INSERT INTO table_players (game_table_id, player_id)
         SELECT $1, UNNEST($2::integer[])",
    )
    .bind(table_id)
    .bind(player_ids)
    .execute(conn)
    .await
    .map(|_| ())
}

/// The table if the caller owns its game (or is a super admin) — the Go service answers 404, not
/// 403, for everyone else.
pub async fn find_table(
    conn: &mut PgConnection,
    sub: &str,
    game_id: i64,
    round_number: i32,
    table_number: i32,
) -> Result<Option<Table>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT gt.id
         FROM game_tables gt
         JOIN rounds r ON r.id = gt.round_id
         WHERE (EXISTS (SELECT 1 FROM game_owners go WHERE go.game_id = r.game_id AND go.owner_sub = $1)
                OR EXISTS (SELECT 1 FROM super_admins WHERE sub = $1))
           AND r.game_id = $2 AND r.round_number = $3 AND gt.table_number = $4",
    )
    .bind(sub)
    .bind(game_id)
    .bind(round_number)
    .bind(table_number)
    .fetch_optional(&mut *conn)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    table_by_id(conn, row.try_get("id")?).await
}

pub async fn table_by_id(
    conn: &mut PgConnection,
    table_id: i32,
) -> Result<Option<Table>, sqlx::Error> {
    let row = sqlx::query("SELECT id, table_number, round_id FROM game_tables WHERE id = $1")
        .bind(table_id)
        .fetch_optional(&mut *conn)
        .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let mut table = Table {
        id: row.try_get("id")?,
        table_number: row.try_get("table_number")?,
        round_id: row.try_get("round_id")?,
        players: Vec::new(),
        scores: Vec::new(),
    };

    let players = sqlx::query(
        "SELECT p.id, p.player_name, p.team_id
         FROM table_players tp JOIN players p ON p.id = tp.player_id
         WHERE tp.game_table_id = $1 ORDER BY p.id",
    )
    .bind(table.id)
    .fetch_all(&mut *conn)
    .await?;

    table.players = players
        .iter()
        .map(|row| {
            Ok(Player {
                id: row.try_get("id")?,
                name: row.try_get("player_name")?,
                team_id: row.try_get("team_id")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;

    let scores = sqlx::query(
        "SELECT id, player_id, table_id, score FROM scores WHERE table_id = $1 ORDER BY id",
    )
    .bind(table.id)
    .fetch_all(conn)
    .await?;

    table.scores = scores
        .iter()
        .map(|row| {
            Ok(Score {
                id: row.try_get("id")?,
                player_id: row.try_get("player_id")?,
                table_id: row.try_get("table_id")?,
                score: row.try_get("score")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;

    Ok(Some(table))
}

pub async fn upsert_score(
    conn: &mut PgConnection,
    table_id: i32,
    player_id: i32,
    score: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO scores (player_id, table_id, score) VALUES ($1, $2, $3)
         ON CONFLICT (player_id, table_id) DO UPDATE SET score = EXCLUDED.score, updated_at = NOW()",
    )
    .bind(player_id)
    .bind(table_id)
    .bind(score)
    .execute(conn)
    .await
    .map(|_| ())
}
