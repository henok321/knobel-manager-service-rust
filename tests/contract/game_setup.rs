//! `POST`/`DELETE /games/{gameId}/setup` — table assignment, reset, and what a reset must not touch.

use axum::http::StatusCode;
use serde_json::json;

use crate::harness::case;

#[tokio::test]
async fn setup_game_tables() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-1"),
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn setup_game_tables_without_permission() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-2"),
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn setup_game_not_in_setup_state() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;
    case.run("UPDATE games SET status = 'in_progress' WHERE id = 1")
        .await;

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-1"),
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.json(), json!({ "error": "Game is not editable" }));
}

#[tokio::test]
async fn setup_game_with_an_invalid_number_of_teams() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-1"),
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn reset_game_setup() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.delete("/games/1/setup", "sub-1").await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    case.assert_no_tables_assigned().await;
}

#[tokio::test]
async fn reset_game_setup_without_assigned_tables() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;

    let response = case.delete("/games/1/setup", "sub-1").await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
    case.assert_no_tables_assigned().await;
    assert_eq!(
        case.count("SELECT COUNT(*) FROM teams WHERE game_id = 1")
            .await,
        8,
        "resetting must leave the teams alone"
    );
    assert_eq!(
        case.count("SELECT COUNT(*) FROM players").await,
        32,
        "resetting must leave the players alone"
    );
}

#[tokio::test]
async fn reset_game_setup_without_permission() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.delete("/games/1/setup", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn reset_game_setup_not_in_setup_state() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case.delete("/games/1/setup", "sub-1").await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.json(), json!({ "error": "Game is not editable" }));
    case.assert_tables_assigned().await;
}

/// Setup is idempotent at the API level: rounds and tables are recreated on every call.
#[tokio::test]
async fn setup_game_multiple_times() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;

    for _ in 0..3 {
        let response = case
            .request(
                axum::http::Method::POST,
                "/games/1/setup",
                Some("sub-1"),
                None,
            )
            .await;

        assert_eq!(response.status, StatusCode::NO_CONTENT);
    }

    case.assert_tables_assigned().await;
}

/// The way out of an assigned setup is `DELETE /setup → change teams → POST /setup`.
#[tokio::test]
async fn add_team_after_setup() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;
    case.advance_sequences().await;

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-1"),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);
    case.assert_tables_assigned().await;

    let response = case
        .post("/games/1/teams", "sub-1", json!({ "name": "Team 9" }))
        .await;
    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game setup already assigned, reset the setup first" })
    );
    case.assert_tables_assigned().await;

    let response = case.delete("/games/1/setup", "sub-1").await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);
    case.assert_no_tables_assigned().await;

    let response = case
        .post(
            "/games/1/teams",
            "sub-1",
            json!({
                "name": "Team 9",
                "players": [
                    { "name": "Player 33" },
                    { "name": "Player 34" },
                    { "name": "Player 35" },
                    { "name": "Player 36" },
                ],
            }),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-1"),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);
    case.assert_tables_assigned().await;
    assert_eq!(
        case.count(SEATS_OF_TEAM_NINE).await,
        8,
        "every player of the added team must be seated in both rounds"
    );
}

/// The row lock decides: a team is either seated in the assignment or refused with a conflict.
#[tokio::test]
async fn concurrent_team_create_and_setup() {
    let case = case().await;
    case.sql("games_setup_ready.sql").await;
    case.advance_sequences().await;

    let team = case.post(
        "/games/1/teams",
        "sub-1",
        json!({
            "name": "Team 9",
            "players": [
                { "name": "P33" },
                { "name": "P34" },
                { "name": "P35" },
                { "name": "P36" },
            ],
        }),
    );
    let setup = case.request(
        axum::http::Method::POST,
        "/games/1/setup",
        Some("sub-1"),
        None,
    );

    let (team, _setup) = tokio::join!(team, setup);

    if team.status == StatusCode::CREATED {
        assert_eq!(
            case.count(SEATS_OF_TEAM_NINE).await,
            8,
            "a team accepted while setup ran must be seated in both rounds"
        );
    } else {
        assert_eq!(
            team.status,
            StatusCode::CONFLICT,
            "a team refused during setup must be refused with a conflict"
        );
        assert_eq!(
            case.count("SELECT COUNT(*) FROM teams WHERE game_id = 1")
                .await,
            8,
            "the refused team must not exist"
        );
    }
}

const SEATS_OF_TEAM_NINE: &str = "SELECT COUNT(*) FROM table_players tp
    JOIN players p ON p.id = tp.player_id WHERE p.team_id = 9";
