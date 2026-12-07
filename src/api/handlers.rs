//! One function per operation of `openapi/openapi.yaml`: extract, delegate, wrap.

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderName, StatusCode},
};

use crate::{model::Game, service};

use super::{
    AppState,
    auth::Auth,
    dto::{
        self, AddOwnerRequest, AuditResponse, GameCreateRequest, GameResponse, GameUpdateRequest,
        GamesResponse, HealthCheckDetailedResponse, HealthCheckResponse, HealthStatus,
        PlayersRequest, PlayersResponse, ScoresRequest, Status, TableResponse, TablesResponse,
        TeamResponse, TeamsRequest,
    },
    error::ApiError,
    json::Json as Body,
};

/// `Location` header for every 201 response, e.g. `Location: /games/1`.
pub type Location = [(HeaderName, String); 1];

pub async fn liveness_check() -> Json<HealthCheckResponse> {
    Json(HealthCheckResponse {
        status: "pass".to_owned(),
    })
}

pub async fn readiness_check(
    State(state): State<AppState>,
) -> (StatusCode, Json<HealthCheckDetailedResponse>) {
    let body = service::readiness(&state.db, state.auth.as_ref()).await;

    let status = if body.status == HealthStatus::Pass {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (status, Json(body))
}

pub async fn get_games(
    State(state): State<AppState>,
    auth: Auth,
) -> Result<Json<GamesResponse>, ApiError> {
    let games = service::find_all(&state.db, &auth.0.sub).await?;
    let mut games: Vec<dto::Game> = games.into_iter().map(dto::Game::from).collect();

    service::enrich_owner_emails(state.auth.as_ref(), &mut games).await;

    Ok(Json(GamesResponse { games }))
}

pub async fn create_game(
    State(state): State<AppState>,
    auth: Auth,
    Body(body): Body<GameCreateRequest>,
) -> Result<(StatusCode, Location, Json<GameResponse>), ApiError> {
    if body.name.is_empty()
        || body.team_size == 0
        || body.table_size == 0
        || body.number_of_rounds == 0
    {
        return Err(ApiError::BadRequest("Missing required fields".to_owned()));
    }

    let game = service::create(&state.db, &auth.0, &body).await?;
    let location = [(axum::http::header::LOCATION, format!("/games/{}", game.id))];

    Ok((StatusCode::CREATED, location, respond(&state, game).await))
}

pub async fn get_game(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
) -> Result<Json<GameResponse>, ApiError> {
    let game = service::find_one(&state.db, game_id, &auth.0.sub).await?;

    Ok(respond(&state, game).await)
}

pub async fn update_game(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
    Body(body): Body<GameUpdateRequest>,
) -> Result<Json<GameResponse>, ApiError> {
    if body.name.is_empty()
        || body.team_size == 0
        || body.table_size == 0
        || body.number_of_rounds == 0
    {
        return Err(ApiError::BadRequest("Invalid request body".to_owned()));
    }

    // An unknown value is a 400, not a deserialisation failure.
    let next = body
        .status
        .as_deref()
        .map(|value| {
            Status::from_db(value).ok_or_else(|| ApiError::BadRequest("Invalid status".to_owned()))
        })
        .transpose()?;

    let game = service::update(&state.db, game_id, &auth.0, &body, next).await?;

    Ok(respond(&state, game).await)
}

pub async fn delete_game(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    service::delete(&state.db, game_id, &auth.0).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn setup_game(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    service::assign_tables(&state.db, game_id, &auth.0).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn reset_game_setup(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    service::reset_setup(&state.db, game_id, &auth.0).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_owner(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
    Body(body): Body<AddOwnerRequest>,
) -> Result<Json<GameResponse>, ApiError> {
    if body.email.is_empty() {
        return Err(ApiError::BadRequest("Missing required fields".to_owned()));
    }

    let game = service::add_owner(
        &state.db,
        game_id,
        &auth.0,
        &body.email,
        state.auth.as_ref(),
    )
    .await?;

    Ok(respond(&state, game).await)
}

pub async fn remove_owner(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, owner_sub)): Path<(i64, String)>,
) -> Result<Json<GameResponse>, ApiError> {
    let game = service::remove_owner(&state.db, game_id, &auth.0, &owner_sub).await?;

    Ok(respond(&state, game).await)
}

pub async fn create_team(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
    Body(body): Body<TeamsRequest>,
) -> Result<(StatusCode, Location, Json<TeamResponse>), ApiError> {
    if body.name.is_empty() {
        return Err(ApiError::BadRequest("Missing required fields".to_owned()));
    }

    let team = service::create_team(&state.db, game_id, &auth.0, &body).await?;
    let location = [(
        axum::http::header::LOCATION,
        format!("/games/{game_id}/teams/{}", team.id),
    )];

    Ok((
        StatusCode::CREATED,
        location,
        Json(TeamResponse {
            team: dto::Team::from(team),
        }),
    ))
}

pub async fn update_team(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, team_id)): Path<(i64, i64)>,
    Body(body): Body<TeamsRequest>,
) -> Result<Json<TeamResponse>, ApiError> {
    if body.name.is_empty() {
        return Err(ApiError::BadRequest("Missing required fields".to_owned()));
    }

    let team = service::update_team(&state.db, game_id, team_id, &auth.0, &body).await?;

    Ok(Json(TeamResponse {
        team: dto::Team::from(team),
    }))
}

pub async fn delete_team(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, team_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ApiError> {
    service::delete_team(&state.db, game_id, team_id, &auth.0).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_player(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, team_id)): Path<(i64, i64)>,
    Body(body): Body<PlayersRequest>,
) -> Result<(StatusCode, Location, Json<PlayersResponse>), ApiError> {
    if body.name.is_empty() {
        return Err(ApiError::BadRequest("Invalid request body".to_owned()));
    }

    let player = service::create_player(&state.db, team_id, &auth.0, &body).await?;
    let location = [(
        axum::http::header::LOCATION,
        format!("/games/{game_id}/teams/{team_id}/players/{}", player.id),
    )];

    Ok((
        StatusCode::CREATED,
        location,
        Json(PlayersResponse {
            player: dto::Player::from(player),
        }),
    ))
}

pub async fn update_player(
    State(state): State<AppState>,
    auth: Auth,
    Path((_game_id, _team_id, player_id)): Path<(i64, i64, i64)>,
    Body(body): Body<PlayersRequest>,
) -> Result<Json<PlayersResponse>, ApiError> {
    if body.name.is_empty() {
        return Err(ApiError::BadRequest("Invalid request body".to_owned()));
    }

    let player = service::update_player(&state.db, player_id, &auth.0, &body).await?;

    Ok(Json(PlayersResponse {
        player: dto::Player::from(player),
    }))
}

pub async fn delete_player(
    State(state): State<AppState>,
    auth: Auth,
    Path((_game_id, _team_id, player_id)): Path<(i64, i64, i64)>,
) -> Result<StatusCode, ApiError> {
    service::delete_player(&state.db, player_id, &auth.0).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_game_tables(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
) -> Result<Json<TablesResponse>, ApiError> {
    let game = service::find_one(&state.db, game_id, &auth.0.sub).await?;

    let tables = game
        .rounds
        .into_iter()
        .flat_map(|round| round.tables)
        .map(dto::Table::from)
        .collect();

    Ok(Json(TablesResponse { tables }))
}

pub async fn get_tables(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, round_number)): Path<(i64, i32)>,
) -> Result<Json<TablesResponse>, ApiError> {
    let game = service::find_one(&state.db, game_id, &auth.0.sub).await?;

    let round = game
        .rounds
        .into_iter()
        .find(|round| round.round_number == round_number)
        .ok_or(ApiError::RoundNotFound)?;

    let tables = round.tables.into_iter().map(dto::Table::from).collect();

    Ok(Json(TablesResponse { tables }))
}

pub async fn get_table(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, round_number, table_number)): Path<(i64, i32, i32)>,
) -> Result<Json<TableResponse>, ApiError> {
    let game = service::find_one(&state.db, game_id, &auth.0.sub).await?;

    let table = game
        .rounds
        .into_iter()
        .find(|round| round.round_number == round_number)
        .and_then(|round| {
            round
                .tables
                .into_iter()
                .find(|table| table.table_number == table_number)
        })
        .ok_or(ApiError::RoundOrTableNotFound)?;

    Ok(Json(TableResponse {
        table: dto::Table::from(table),
    }))
}

pub async fn update_scores(
    State(state): State<AppState>,
    auth: Auth,
    Path((game_id, round_number, table_number)): Path<(i64, i32, i32)>,
    Body(body): Body<ScoresRequest>,
) -> Result<Json<TableResponse>, ApiError> {
    if body.scores.is_empty() {
        return Err(ApiError::BadRequest("Invalid request body".to_owned()));
    }

    let table = service::update_scores(
        &state.db,
        (game_id, round_number, table_number),
        &auth.0,
        &body,
    )
    .await?;

    Ok(Json(TableResponse {
        table: dto::Table::from(table),
    }))
}

pub async fn get_audit_log(
    State(state): State<AppState>,
    auth: Auth,
    Path(game_id): Path<i64>,
) -> Result<Json<AuditResponse>, ApiError> {
    let events = service::audit_log(&state.db, game_id, &auth.0).await?;

    Ok(Json(AuditResponse { events }))
}

async fn respond(state: &AppState, game: Game) -> Json<GameResponse> {
    let mut game = dto::Game::from(game);

    service::enrich_owner_emails(state.auth.as_ref(), std::slice::from_mut(&mut game)).await;

    Json(GameResponse { game })
}
