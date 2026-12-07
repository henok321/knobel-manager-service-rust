//! Storage shapes. A `Game` carries its whole graph, because a round's status is derived from its
//! tables and both the game endpoint and the table endpoints read the same load.

use crate::api::dto;

pub use crate::api::dto::Status;

#[derive(Debug, Clone, Copy)]
pub struct Counts {
    pub rounds: i64,
    pub players: i64,
    pub scores: i64,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub id: i32,
    pub name: String,
    pub team_size: i32,
    pub table_size: i32,
    pub number_of_rounds: i32,
    pub status: Status,
    pub owners: Vec<Owner>,
    pub teams: Vec<Team>,
    pub rounds: Vec<Round>,
}

#[derive(Debug, Clone)]
pub struct Owner {
    pub game_id: i32,
    pub owner_sub: String,
}

#[derive(Debug, Clone)]
pub struct Team {
    pub id: i32,
    pub name: String,
    pub game_id: i32,
    pub players: Vec<Player>,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: i32,
    pub name: String,
    pub team_id: i32,
}

#[derive(Debug, Clone)]
pub struct Round {
    pub id: i32,
    pub game_id: i32,
    pub round_number: i32,
    pub tables: Vec<Table>,
}

impl Round {
    /// Derived, never stored: a round with tables is done once every table has as many scores as
    /// players; a round without tables is still running.
    fn status(&self, game: Status) -> Status {
        if game == Status::Setup {
            return Status::Setup;
        }

        if self.tables.is_empty()
            || self
                .tables
                .iter()
                .any(|table| table.scores.len() < table.players.len())
        {
            Status::InProgress
        } else {
            Status::Completed
        }
    }
}

#[derive(Debug, Clone)]
pub struct Table {
    pub id: i32,
    pub table_number: i32,
    pub round_id: i32,
    pub players: Vec<Player>,
    pub scores: Vec<Score>,
}

#[derive(Debug, Clone)]
pub struct Score {
    pub id: i32,
    pub player_id: i32,
    pub table_id: i32,
    pub score: i32,
}

/// Empty associations are absent from the API, not `[]`.
fn optional<T>(values: Vec<T>) -> Option<Vec<T>> {
    (!values.is_empty()).then_some(values)
}

impl From<Game> for dto::Game {
    fn from(game: Game) -> Self {
        let status = game.status;

        Self {
            id: i64::from(game.id),
            name: game.name,
            team_size: game.team_size,
            table_size: game.table_size,
            number_of_rounds: game.number_of_rounds,
            status,
            owners: game.owners.into_iter().map(dto::GameOwner::from).collect(),
            teams: optional(game.teams.into_iter().map(dto::Team::from).collect()),
            rounds: optional(
                game.rounds
                    .into_iter()
                    .map(|round| dto::GameRound {
                        id: i64::from(round.id),
                        game_id: i64::from(round.game_id),
                        round_number: round.round_number,
                        status: round.status(status),
                    })
                    .collect(),
            ),
        }
    }
}

impl From<Owner> for dto::GameOwner {
    fn from(owner: Owner) -> Self {
        Self {
            game_id: i64::from(owner.game_id),
            owner_sub: owner.owner_sub,
            email: None,
        }
    }
}

impl From<Team> for dto::Team {
    fn from(team: Team) -> Self {
        Self {
            id: i64::from(team.id),
            name: team.name,
            game_id: i64::from(team.game_id),
            players: optional(team.players.into_iter().map(dto::Player::from).collect()),
        }
    }
}

impl From<Player> for dto::Player {
    fn from(player: Player) -> Self {
        Self {
            id: i64::from(player.id),
            name: player.name,
            team_id: i64::from(player.team_id),
        }
    }
}

impl From<Table> for dto::Table {
    fn from(table: Table) -> Self {
        Self {
            id: i64::from(table.id),
            table_number: table.table_number,
            round_id: i64::from(table.round_id),
            players: optional(table.players.into_iter().map(dto::Player::from).collect()),
            scores: optional(table.scores.into_iter().map(dto::Score::from).collect()),
        }
    }
}

impl From<Score> for dto::Score {
    fn from(score: Score) -> Self {
        Self {
            id: i64::from(score.id),
            player_id: i64::from(score.player_id),
            table_id: i64::from(score.table_id),
            score: score.score,
        }
    }
}
