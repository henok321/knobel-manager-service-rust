//! Game reads, lifecycle transitions and table assignment.

use std::collections::BTreeMap;

use sqlx::PgPool;

use crate::{
    api::{
        auth::{Authenticator, User},
        dto,
        error::ApiError,
    },
    db,
    model::{Counts, Game, Status},
    setup,
};

use super::{Result, begin, ensure_setup_not_assigned, find, lock};

pub async fn find_all(pool: &PgPool, sub: &str) -> Result<Vec<Game>> {
    let mut conn = pool.acquire().await?;

    Ok(db::find_all_by_owner(&mut conn, sub).await?)
}

pub async fn find_one(pool: &PgPool, game_id: i64, sub: &str) -> Result<Game> {
    find(pool, game_id, sub).await
}

pub async fn create(pool: &PgPool, user: &User, body: &dto::GameCreateRequest) -> Result<Game> {
    let mut tx = begin(pool, user).await?;

    let game_id = db::insert_game(&mut tx, body).await?;
    db::add_owner(&mut tx, game_id, &user.sub).await?;

    let game = db::find_by_id(&mut tx, i64::from(game_id))
        .await?
        .ok_or(ApiError::Internal)?;

    tx.commit().await?;

    Ok(game)
}

pub async fn update(
    pool: &PgPool,
    game_id: i64,
    user: &User,
    body: &dto::GameUpdateRequest,
    next: Option<Status>,
) -> Result<Game> {
    let mut tx = begin(pool, user).await?;

    lock(&mut tx, game_id, &user.sub).await?;

    let mut game = db::find_by_id(&mut tx, game_id)
        .await?
        .ok_or(ApiError::GameNotFound)?;

    let counts = db::count_related(&mut tx, game_id).await?;

    let config_changed = body.team_size != game.team_size
        || body.table_size != game.table_size
        || body.number_of_rounds != game.number_of_rounds;

    if config_changed {
        ensure_setup_not_assigned(game.status, counts.rounds)?;
    }

    if let Some(next) = next {
        ensure_transition_allowed(&game, counts, next)?;
        game.status = next;
    }

    game.name.clone_from(&body.name);
    game.team_size = body.team_size;
    game.table_size = body.table_size;
    game.number_of_rounds = body.number_of_rounds;

    db::update_game(&mut tx, &game).await?;

    tx.commit().await?;

    Ok(game)
}

fn ensure_transition_allowed(game: &Game, counts: Counts, next: Status) -> Result<()> {
    if game.status == next {
        return Ok(());
    }

    match (game.status, next) {
        (Status::Setup, Status::InProgress) => {
            if counts.rounds != i64::from(game.number_of_rounds) {
                return Err(ApiError::InvalidGameSetup);
            }

            if !setup::is_assignable(&teams_map(game), game.team_size, game.table_size) {
                return Err(ApiError::InvalidGameSetup);
            }

            Ok(())
        }
        (Status::InProgress, Status::Completed) => {
            if counts.scores < counts.players * i64::from(game.number_of_rounds) {
                return Err(ApiError::GameIncomplete);
            }

            Ok(())
        }
        (Status::InProgress, Status::Setup) => {
            if counts.scores > 0 {
                return Err(ApiError::InvalidStatusTransition);
            }

            Ok(())
        }
        _ => Err(ApiError::InvalidStatusTransition),
    }
}

pub async fn delete(pool: &PgPool, game_id: i64, user: &User) -> Result<()> {
    let mut tx = begin(pool, user).await?;

    lock(&mut tx, game_id, &user.sub).await?;
    db::delete_game(&mut tx, game_id).await?;

    tx.commit().await?;

    Ok(())
}

/// Idempotent at the API level: rounds, tables and seats are recreated on every call.
pub async fn assign_tables(pool: &PgPool, game_id: i64, user: &User) -> Result<()> {
    let mut tx = begin(pool, user).await?;

    lock(&mut tx, game_id, &user.sub).await?;

    let game = db::find_by_id(&mut tx, game_id)
        .await?
        .ok_or(ApiError::GameNotFound)?;

    if game.status != Status::Setup {
        return Err(ApiError::GameNotEditable);
    }

    if i32::try_from(game.teams.len()).unwrap_or(i32::MAX) < game.table_size {
        return Err(ApiError::NotEnoughTeams);
    }

    db::reset_tables(&mut tx, game.id).await?;

    let teams = teams_map(&game);
    let now = unix_seconds();

    for index in 0..game.number_of_rounds {
        let seed = now - i64::from(index) * 1_000;

        let tables = setup::assign_tables(&teams, game.team_size, game.table_size, seed)
            .ok_or(ApiError::TableAssignment)?;

        let round_id = db::insert_round(&mut tx, game.id, index + 1).await?;

        for (table, players) in tables {
            db::insert_table(&mut tx, round_id, table + 1, &players).await?;
        }
    }

    tx.commit().await?;

    Ok(())
}

pub async fn reset_setup(pool: &PgPool, game_id: i64, user: &User) -> Result<()> {
    let mut tx = begin(pool, user).await?;

    let game = lock(&mut tx, game_id, &user.sub).await?;

    if game.status != Status::Setup {
        return Err(ApiError::GameNotEditable);
    }

    db::reset_tables(&mut tx, game.id).await?;

    tx.commit().await?;

    Ok(())
}

/// Owner emails are decoration: a lookup failure drops the field, never the response.
pub async fn enrich_owner_emails(auth: &dyn Authenticator, games: &mut [dto::Game]) {
    for game in games {
        for owner in &mut game.owners {
            owner.email = auth.email_by_uid(&owner.owner_sub).await.ok().flatten();
        }
    }
}

/// Team id → player ids, in the order the graph was loaded.
fn teams_map(game: &Game) -> BTreeMap<i32, Vec<i32>> {
    game.teams
        .iter()
        .map(|team| {
            (
                team.id,
                team.players.iter().map(|player| player.id).collect(),
            )
        })
        .collect()
}

fn unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}
