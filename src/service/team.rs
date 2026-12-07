//! Teams: create, rename, delete — only while the setup is unassigned.

use sqlx::PgPool;

use crate::{
    api::{auth::User, dto, error::ApiError},
    db,
    model::Team,
};

use super::{Result, as_id, begin, find, within_setup};

pub async fn create_team(
    pool: &PgPool,
    game_id: i64,
    user: &User,
    body: &dto::TeamsRequest,
) -> Result<Team> {
    let mut tx = begin(pool, user).await?;

    let game = within_setup(&mut tx, game_id, &user.sub).await?;

    let players = body.players.as_deref().unwrap_or_default();

    if players.len() > usize::try_from(game.team_size).unwrap_or_default() {
        return Err(ApiError::InvalidTeamSize);
    }

    let team_id = db::insert_team(&mut tx, game.id, &body.name).await?;
    let mut created = Vec::with_capacity(players.len());

    for player in players {
        created.push(db::insert_player(&mut tx, team_id, &player.name).await?);
    }

    tx.commit().await?;

    Ok(Team {
        id: team_id,
        name: body.name.clone(),
        game_id: game.id,
        players: created,
    })
}

pub async fn update_team(
    pool: &PgPool,
    game_id: i64,
    team_id: i64,
    user: &User,
    body: &dto::TeamsRequest,
) -> Result<Team> {
    let game = find(pool, game_id, &user.sub).await?;

    let Some(team) = game
        .teams
        .into_iter()
        .find(|team| i64::from(team.id) == team_id)
    else {
        return Err(ApiError::TeamNotFound);
    };

    let mut tx = begin(pool, user).await?;

    db::rename_team(&mut tx, team.id, &body.name).await?;

    tx.commit().await?;

    Ok(Team {
        name: body.name.clone(),
        ..team
    })
}

pub async fn delete_team(pool: &PgPool, game_id: i64, team_id: i64, user: &User) -> Result<()> {
    let mut tx = begin(pool, user).await?;

    within_setup(&mut tx, game_id, &user.sub).await?;

    match db::team_game(&mut tx, team_id).await? {
        Some(team_game_id) if i64::from(team_game_id) == game_id => {}
        _ => return Err(ApiError::TeamNotFound),
    }

    db::delete_team(&mut tx, as_id(team_id)).await?;

    tx.commit().await?;

    Ok(())
}
