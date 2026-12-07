//! `/games/{gameId}/teams/{teamId}/players` — CRUD plus the setup freeze.

use axum::http::StatusCode;
use serde_json::json;

use crate::harness::case;

#[tokio::test]
async fn create_player() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .post(
            "/games/1/teams/1/players",
            "sub-1",
            json!({ "name": "Player 1" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED);
    assert_eq!(
        response.json(),
        json!({ "player": { "id": 1, "name": "Player 1", "teamId": 1 } })
    );
}

#[tokio::test]
async fn create_player_invalid_body() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .post(
            "/games/1/teams/1/players",
            "sub-1",
            json!({ "invalid": "Player 1" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn create_player_not_found() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/teams/1/players",
            "sub-1",
            json!({ "name": "Player 1" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_player_not_the_owner() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .post(
            "/games/1/teams/1/players",
            "sub-2",
            json!({ "name": "Player 1" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn update_player() {
    let case = case().await;
    case.sql("games_setup_with_team_player.sql").await;

    let response = case
        .put(
            "/games/1/teams/1/players/1",
            "sub-1",
            json!({ "name": "Player 1 Updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        json!({ "player": { "id": 1, "name": "Player 1 Updated", "teamId": 1 } })
    );
}

#[tokio::test]
async fn update_player_not_found() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .put(
            "/games/1/teams/1/players/1",
            "sub-1",
            json!({ "name": "Player 1 Updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_player_forbidden() {
    let case = case().await;
    case.sql("games_setup_with_team_player.sql").await;

    let response = case
        .put(
            "/games/1/teams/1/players/1",
            "sub-2",
            json!({ "name": "Player 1 Updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn delete_player() {
    let case = case().await;
    case.sql("games_setup_with_team_player.sql").await;

    let response = case.delete("/games/1/teams/1/players/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn delete_player_not_found() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case.delete("/games/1/teams/1/players/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_player_forbidden() {
    let case = case().await;
    case.sql("games_setup_with_team_player.sql").await;

    let response = case.delete("/games/1/teams/1/players/1", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(
        case.count("SELECT COUNT(*) FROM players WHERE id = 1")
            .await,
        1,
        "player must not be deleted by a non-owner"
    );
}

#[tokio::test]
async fn create_player_while_the_tables_are_assigned() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;
    case.advance_sequences().await;

    let response = case
        .post(
            "/games/1/teams/1/players",
            "sub-1",
            json!({ "name": "Player 33" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game setup already assigned, reset the setup first" })
    );
    assert_eq!(
        case.count("SELECT COUNT(*) FROM players").await,
        32,
        "player must not be created"
    );
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn create_player_in_a_running_game() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;
    case.advance_sequences().await;

    let response = case
        .post(
            "/games/1/teams/1/players",
            "sub-1",
            json!({ "name": "Player 33" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.json(), json!({ "error": "Game is not editable" }));
    assert_eq!(
        case.count("SELECT COUNT(*) FROM players").await,
        32,
        "player must not be created"
    );
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn delete_player_while_the_tables_are_assigned() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.delete("/games/1/teams/1/players/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game setup already assigned, reset the setup first" })
    );
    assert_eq!(
        case.count("SELECT COUNT(*) FROM players").await,
        32,
        "player must not be deleted"
    );
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn delete_player_in_a_running_game() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case.delete("/games/1/teams/1/players/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.json(), json!({ "error": "Game is not editable" }));
    assert_eq!(
        case.count("SELECT COUNT(*) FROM players").await,
        32,
        "player must not be deleted"
    );
    case.assert_tables_assigned().await;
}
