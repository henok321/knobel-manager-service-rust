//! Wire types of `openapi/openapi.yaml`. Names and nullability follow the spec, not the database.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Setup,
    InProgress,
    Completed,
}

impl Status {
    /// The `game_status` enum of the database uses the same names as the wire format.
    pub const fn from_db(value: &str) -> Option<Self> {
        match value.as_bytes() {
            b"setup" => Some(Self::Setup),
            b"in_progress" => Some(Self::InProgress),
            b"completed" => Some(Self::Completed),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Setup => "setup",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameOwner {
    pub game_id: i64,
    pub owner_sub: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: i64,
    pub name: String,
    pub team_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: i64,
    pub name: String,
    pub game_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<Vec<Player>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub id: i64,
    pub player_id: i64,
    pub table_id: i64,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub id: i64,
    pub table_number: i32,
    pub round_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<Vec<Player>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scores: Option<Vec<Score>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameRound {
    pub id: i64,
    pub game_id: i64,
    pub round_number: i32,
    pub status: Status,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub name: String,
    pub team_size: i32,
    pub table_size: i32,
    pub number_of_rounds: i32,
    pub status: Status,
    pub owners: Vec<GameOwner>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub teams: Option<Vec<Team>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounds: Option<Vec<GameRound>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameCreateRequest {
    pub name: String,
    pub number_of_rounds: i32,
    pub team_size: i32,
    pub table_size: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameUpdateRequest {
    pub name: String,
    pub number_of_rounds: i32,
    pub team_size: i32,
    pub table_size: i32,
    /// Validated by the handler: an unknown value is a 400, not a deserialisation failure.
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamsRequest {
    pub name: String,
    pub players: Option<Vec<PlayersRequest>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayersRequest {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScoresRequest {
    pub scores: Vec<ScoreInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreInput {
    pub player_id: i64,
    pub score: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddOwnerRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GamesResponse {
    pub games: Vec<Game>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameResponse {
    pub game: Game,
}

#[derive(Debug, Clone, Serialize)]
pub struct TeamResponse {
    pub team: Team,
}

#[derive(Debug, Clone, Serialize)]
pub struct TablesResponse {
    pub tables: Vec<Table>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableResponse {
    pub table: Table,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayersResponse {
    pub player: Player,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthCheckResponse {
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Pass,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthCheck {
    pub status: HealthStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthCheckDetailedResponse {
    pub status: HealthStatus,
    pub checks: BTreeMap<String, HealthCheck>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AuditAction {
    Insert,
    Update,
    Delete,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: i64,
    pub entity: String,
    pub entity_id: String,
    pub action: AuditAction,
    pub actor_sub: String,
    pub actor_email: String,
    pub created_at: String,
    pub old: Option<serde_json::Value>,
    pub new: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditResponse {
    pub events: Vec<AuditEvent>,
}
