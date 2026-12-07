//! Games, their graph and their owners.

use std::collections::BTreeMap;

use sqlx::{PgConnection, Row};

use crate::{
    api::dto,
    model::{Counts, Game, Owner, Player, Round, Score, Status, Table, Team},
};

fn status(value: &str) -> Status {
    Status::from_db(value).unwrap_or(Status::Setup)
}

fn game_from_row(row: &sqlx::postgres::PgRow) -> Result<Game, sqlx::Error> {
    let raw: String = row.try_get("status")?;

    Ok(Game {
        id: row.try_get("id")?,
        name: row.try_get("game_name")?,
        team_size: row.try_get("team_size")?,
        table_size: row.try_get("table_size")?,
        number_of_rounds: row.try_get("number_of_rounds")?,
        status: status(&raw),
        owners: Vec::new(),
        teams: Vec::new(),
        rounds: Vec::new(),
    })
}

pub async fn find_all_by_owner(
    conn: &mut PgConnection,
    sub: &str,
) -> Result<Vec<Game>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, game_name, team_size, table_size, number_of_rounds, status::text AS status
         FROM games
         WHERE EXISTS (SELECT 1 FROM game_owners go WHERE go.game_id = games.id AND go.owner_sub = $1)
            OR EXISTS (SELECT 1 FROM super_admins WHERE sub = $1)
         ORDER BY games.id",
    )
    .bind(sub)
    .fetch_all(&mut *conn)
    .await?;

    let mut games: Vec<Game> = rows.iter().map(game_from_row).collect::<Result<_, _>>()?;

    for game in &mut games {
        game.owners = owners(conn, game.id).await?;
    }

    Ok(games)
}

pub async fn find_by_id(
    conn: &mut PgConnection,
    game_id: i64,
) -> Result<Option<Game>, sqlx::Error> {
    let mut game = load_game(conn, game_id, false).await?;

    if let Some(game) = &mut game {
        relations(conn, game).await?;
    }

    Ok(game)
}

/// `SELECT … FOR UPDATE`: every mutation of a game or its children serialises here.
pub async fn lock_game(conn: &mut PgConnection, game_id: i64) -> Result<Option<Game>, sqlx::Error> {
    load_game(conn, game_id, true).await
}

async fn load_game(
    conn: &mut PgConnection,
    game_id: i64,
    lock: bool,
) -> Result<Option<Game>, sqlx::Error> {
    let sql = if lock {
        "SELECT id, game_name, team_size, table_size, number_of_rounds, status::text AS status
         FROM games WHERE id = $1 FOR UPDATE"
    } else {
        "SELECT id, game_name, team_size, table_size, number_of_rounds, status::text AS status
         FROM games WHERE id = $1"
    };

    let row = sqlx::query(sql)
        .bind(game_id)
        .fetch_optional(&mut *conn)
        .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let mut game = game_from_row(&row)?;

    game.owners = owners(conn, game.id).await?;

    Ok(Some(game))
}

async fn owners(conn: &mut PgConnection, game_id: i32) -> Result<Vec<Owner>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT game_id, owner_sub FROM game_owners WHERE game_id = $1 ORDER BY owner_sub",
    )
    .bind(game_id)
    .fetch_all(&mut *conn)
    .await?;

    rows.iter()
        .map(|row| {
            Ok(Owner {
                game_id: row.try_get("game_id")?,
                owner_sub: row.try_get("owner_sub")?,
            })
        })
        .collect()
}

async fn relations(conn: &mut PgConnection, game: &mut Game) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(
        "SELECT t.id, t.team_name, t.game_id, p.id AS player_id, p.player_name
         FROM teams t
         LEFT JOIN players p ON p.team_id = t.id
         WHERE t.game_id = $1
         ORDER BY t.id, p.id",
    )
    .bind(game.id)
    .fetch_all(&mut *conn)
    .await?;

    let mut teams: Vec<Team> = Vec::new();

    for row in &rows {
        let team_id: i32 = row.try_get("id")?;

        if teams.last().is_none_or(|team| team.id != team_id) {
            teams.push(Team {
                id: team_id,
                name: row.try_get("team_name")?,
                game_id: row.try_get("game_id")?,
                players: Vec::new(),
            });
        }

        let player_id: Option<i32> = row.try_get("player_id")?;

        if let (Some(player_id), Some(team)) = (player_id, teams.last_mut()) {
            team.players.push(Player {
                id: player_id,
                name: row.try_get("player_name")?,
                team_id,
            });
        }
    }

    game.teams = teams;
    game.rounds = rounds(conn, game.id).await?;

    Ok(())
}

async fn rounds(conn: &mut PgConnection, game_id: i32) -> Result<Vec<Round>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT r.id AS round_id, r.game_id, r.round_number,
                gt.id AS table_id, gt.table_number,
                p.id AS player_id, p.player_name, p.team_id
         FROM rounds r
         LEFT JOIN game_tables gt ON gt.round_id = r.id
         LEFT JOIN table_players tp ON tp.game_table_id = gt.id
         LEFT JOIN players p ON p.id = tp.player_id
         WHERE r.game_id = $1
         ORDER BY r.round_number, gt.table_number, p.id",
    )
    .bind(game_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut rounds: Vec<Round> = Vec::new();

    for row in &rows {
        let round_id: i32 = row.try_get("round_id")?;

        if rounds.last().is_none_or(|round| round.id != round_id) {
            rounds.push(Round {
                id: round_id,
                game_id: row.try_get("game_id")?,
                round_number: row.try_get("round_number")?,
                tables: Vec::new(),
            });
        }

        let table_id: Option<i32> = row.try_get("table_id")?;

        let (Some(table_id), Some(round)) = (table_id, rounds.last_mut()) else {
            continue;
        };

        if round.tables.last().is_none_or(|table| table.id != table_id) {
            round.tables.push(Table {
                id: table_id,
                table_number: row.try_get("table_number")?,
                round_id,
                players: Vec::new(),
                scores: Vec::new(),
            });
        }

        let player_id: Option<i32> = row.try_get("player_id")?;

        if let (Some(player_id), Some(table)) = (player_id, round.tables.last_mut()) {
            table.players.push(Player {
                id: player_id,
                name: row.try_get("player_name")?,
                team_id: row.try_get("team_id")?,
            });
        }
    }

    let scores = sqlx::query(
        "SELECT s.id, s.player_id, s.table_id, s.score
         FROM scores s
         JOIN game_tables gt ON gt.id = s.table_id
         JOIN rounds r ON r.id = gt.round_id
         WHERE r.game_id = $1
         ORDER BY s.id",
    )
    .bind(game_id)
    .fetch_all(&mut *conn)
    .await?;

    let mut by_table: BTreeMap<i32, Vec<Score>> = BTreeMap::new();

    for row in &scores {
        by_table
            .entry(row.try_get("table_id")?)
            .or_default()
            .push(Score {
                id: row.try_get("id")?,
                player_id: row.try_get("player_id")?,
                table_id: row.try_get("table_id")?,
                score: row.try_get("score")?,
            });
    }

    for round in &mut rounds {
        for table in &mut round.tables {
            table.scores = by_table.remove(&table.id).unwrap_or_default();
        }
    }

    Ok(rounds)
}

pub async fn count_related(conn: &mut PgConnection, game_id: i64) -> Result<Counts, sqlx::Error> {
    let row = sqlx::query(
        "SELECT
            (SELECT COUNT(*) FROM rounds WHERE game_id = $1) AS rounds,
            (SELECT COUNT(*) FROM players p JOIN teams t ON t.id = p.team_id WHERE t.game_id = $1) AS players,
            (SELECT COUNT(*) FROM scores s
                JOIN game_tables gt ON gt.id = s.table_id
                JOIN rounds r ON r.id = gt.round_id WHERE r.game_id = $1) AS scores",
    )
    .bind(game_id)
    .fetch_one(&mut *conn)
    .await?;

    Ok(Counts {
        rounds: row.try_get("rounds")?,
        players: row.try_get("players")?,
        scores: row.try_get("scores")?,
    })
}

pub async fn is_super_admin(conn: &mut PgConnection, sub: &str) -> Result<bool, sqlx::Error> {
    exists(conn, "SELECT 1 FROM super_admins WHERE sub = $1", sub).await
}

pub async fn game_exists(conn: &mut PgConnection, game_id: i64) -> Result<bool, sqlx::Error> {
    exists(conn, "SELECT 1 FROM games WHERE id = $1", game_id).await
}

async fn exists<T>(
    conn: &mut PgConnection,
    sql: &'static str,
    value: T,
) -> Result<bool, sqlx::Error>
where
    T: sqlx::Encode<'static, sqlx::Postgres> + sqlx::Type<sqlx::Postgres> + Send,
{
    let row = sqlx::query(sql)
        .bind(value)
        .fetch_optional(&mut *conn)
        .await?;

    Ok(row.is_some())
}

pub async fn insert_game(
    conn: &mut PgConnection,
    body: &dto::GameCreateRequest,
) -> Result<i32, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO games (game_name, team_size, table_size, number_of_rounds, status)
         VALUES ($1, $2, $3, $4, 'setup')
         RETURNING id",
    )
    .bind(&body.name)
    .bind(body.team_size)
    .bind(body.table_size)
    .bind(body.number_of_rounds)
    .fetch_one(conn)
    .await?;

    row.try_get("id")
}

pub async fn update_game(conn: &mut PgConnection, game: &Game) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE games
         SET game_name = $2, team_size = $3, table_size = $4, number_of_rounds = $5,
             status = $6::game_status, updated_at = NOW()
         WHERE id = $1",
    )
    .bind(game.id)
    .bind(&game.name)
    .bind(game.team_size)
    .bind(game.table_size)
    .bind(game.number_of_rounds)
    .bind(game.status.as_str())
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn delete_game(conn: &mut PgConnection, game_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM games WHERE id = $1")
        .bind(game_id)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn game_status(
    conn: &mut PgConnection,
    game_id: i64,
) -> Result<Option<Status>, sqlx::Error> {
    let row = sqlx::query("SELECT status::text AS status FROM games WHERE id = $1")
        .bind(game_id)
        .fetch_optional(conn)
        .await?;

    row.map(|row| {
        let raw: String = row.try_get("status")?;
        Ok(status(&raw))
    })
    .transpose()
}

pub async fn add_owner(
    conn: &mut PgConnection,
    game_id: i32,
    owner_sub: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO game_owners (game_id, owner_sub) VALUES ($1, $2)")
        .bind(game_id)
        .bind(owner_sub)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn remove_owner(
    conn: &mut PgConnection,
    game_id: i32,
    owner_sub: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM game_owners WHERE game_id = $1 AND owner_sub = $2")
        .bind(game_id)
        .bind(owner_sub)
        .execute(conn)
        .await
        .map(|_| ())
}

pub async fn is_owner(
    conn: &mut PgConnection,
    game_id: i64,
    sub: &str,
) -> Result<bool, sqlx::Error> {
    let row = sqlx::query("SELECT 1 FROM game_owners WHERE game_id = $1 AND owner_sub = $2")
        .bind(i32::try_from(game_id).unwrap_or_default())
        .bind(sub)
        .fetch_optional(&mut *conn)
        .await?;

    Ok(row.is_some())
}
