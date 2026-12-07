//! One variant per error the API may return, mirroring the Go service's `apperror` sentinels.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::fmt;

use super::auth::AuthError;
use super::dto::ErrorResponse;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    NotImplemented,
    Unauthorized,
    NotOwner,
    GameNotFound,
    TeamNotFound,
    PlayerNotFound,
    RoundOrTableNotFound,
    RoundNotFound,
    InvalidScore,
    InvalidTeamSize,
    InvalidGameSetup,
    GameIncomplete,
    AlreadyOwner,
    GameNotEditable,
    InvalidStatusTransition,
    GameNotInProgress,
    NotEnoughTeams,
    TableAssignment,
    GameAlreadySetUp,
    LastOwner,
    UserNotFound,
    BadRequest(String),
    Internal,
}

impl ApiError {
    /// Status and message exactly as the Go service answers, because the contract tests pin both.
    const fn parts(&self) -> (StatusCode, &str) {
        match self {
            Self::NotImplemented => (StatusCode::NOT_IMPLEMENTED, "Not implemented"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "Unauthorized"),
            Self::NotOwner => (StatusCode::FORBIDDEN, "Forbidden"),
            Self::GameNotFound => (StatusCode::NOT_FOUND, "Game not found"),
            Self::TeamNotFound => (StatusCode::NOT_FOUND, "Team not found"),
            Self::PlayerNotFound => (StatusCode::NOT_FOUND, "Player not found"),
            Self::RoundOrTableNotFound => (StatusCode::NOT_FOUND, "Round or table not found"),
            Self::RoundNotFound => (StatusCode::NOT_FOUND, "Round not found"),
            Self::InvalidScore => (StatusCode::BAD_REQUEST, "Invalid score"),
            Self::InvalidTeamSize => (StatusCode::BAD_REQUEST, "Invalid team size"),
            Self::InvalidGameSetup => (StatusCode::CONFLICT, "Invalid game setup"),
            Self::GameIncomplete => (StatusCode::CONFLICT, "Game is incomplete"),
            Self::AlreadyOwner => (StatusCode::CONFLICT, "Already an owner"),
            Self::GameNotEditable => (StatusCode::CONFLICT, "Game is not editable"),
            Self::InvalidStatusTransition => (StatusCode::CONFLICT, "Invalid status transition"),
            Self::GameNotInProgress => (StatusCode::CONFLICT, "Game is not in progress"),
            Self::NotEnoughTeams => (StatusCode::CONFLICT, "Not enough teams to assign tables"),
            Self::TableAssignment => (StatusCode::CONFLICT, "Cannot assign players to tables"),
            Self::GameAlreadySetUp => (
                StatusCode::CONFLICT,
                "Game setup already assigned, reset the setup first",
            ),
            Self::LastOwner => (StatusCode::CONFLICT, "Cannot remove the last owner"),
            Self::UserNotFound => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "No user found for the given email",
            ),
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message.as_str()),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
        }
    }
}

impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::InvalidToken => Self::Unauthorized,
            AuthError::NotFound => Self::UserNotFound,
            AuthError::Unavailable => Self::Internal,
        }
    }
}

/// A database failure the service did not anticipate is a 500: the mapper never leaks SQL.
impl From<sqlx::Error> for ApiError {
    fn from(_: sqlx::Error) -> Self {
        Self::Internal
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.parts().1)
    }
}

impl std::error::Error for ApiError {}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = self.parts();

        let body = ErrorResponse {
            error: message.to_owned(),
        };

        (status, Json(body)).into_response()
    }
}
