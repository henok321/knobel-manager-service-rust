//! Business logic: authorization, lifecycle and the setup freeze. Handlers only translate HTTP.
//!
//! Every mutation runs in one transaction: the audit triggers attribute it to the caller, and the
//! row lock taken by [`lock`] serialises concurrent mutations of the same game.

use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::{
    api::{auth::User, dto::Status, error::ApiError},
    db,
    model::Game,
};

mod audit;
mod game;
mod health;
mod owner;
mod player;
mod table;
mod team;

pub use self::{
    audit::audit_log,
    game::{
        assign_tables, create, delete, enrich_owner_emails, find_all, find_one, reset_setup, update,
    },
    health::readiness,
    owner::{add_owner, remove_owner},
    player::{create_player, delete_player, update_player},
    table::update_scores,
    team::{create_team, delete_team, update_team},
};

type Result<T> = std::result::Result<T, ApiError>;

async fn begin(pool: &PgPool, user: &User) -> Result<Transaction<'static, Postgres>> {
    let mut tx = pool.begin().await?;

    db::set_actor(&mut tx, user).await?;

    Ok(tx)
}

/// The graph of a game the caller may read.
async fn find(pool: &PgPool, game_id: i64, sub: &str) -> Result<Game> {
    let mut conn = pool.acquire().await?;

    let game = db::find_by_id(&mut conn, game_id).await?;

    require_access(&mut conn, game, sub).await
}

/// `SELECT … FOR UPDATE` plus the ownership check: every mutation of a game starts here.
async fn lock(conn: &mut PgConnection, game_id: i64, sub: &str) -> Result<Game> {
    let game = db::lock_game(conn, game_id).await?;

    require_access(conn, game, sub).await
}

/// The lock and the setup freeze: teams and players are only writable before tables are assigned.
async fn within_setup(conn: &mut PgConnection, game_id: i64, sub: &str) -> Result<Game> {
    let game = lock(conn, game_id, sub).await?;
    let counts = db::count_related(conn, game_id).await?;

    ensure_setup_not_assigned(game.status, counts.rounds)?;

    Ok(game)
}

async fn require_access(conn: &mut PgConnection, game: Option<Game>, sub: &str) -> Result<Game> {
    let Some(game) = game else {
        return Err(ApiError::GameNotFound);
    };

    if game.owners.iter().any(|owner| owner.owner_sub == sub)
        || db::is_super_admin(conn, sub).await?
    {
        return Ok(game);
    }

    Err(ApiError::NotOwner)
}

fn ensure_setup_not_assigned(status: Status, rounds: i64) -> Result<()> {
    if status != Status::Setup {
        return Err(ApiError::GameNotEditable);
    }

    if rounds > 0 {
        return Err(ApiError::GameAlreadySetUp);
    }

    Ok(())
}

/// A path parameter wider than the database column simply matches no row.
fn as_id(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
