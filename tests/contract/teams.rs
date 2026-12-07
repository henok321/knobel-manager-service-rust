//! `/games/{gameId}/teams` — CRUD plus the setup freeze.

use axum::http::StatusCode;
use serde_json::json;

use crate::harness::case;

#[tokio::test]
async fn create_team() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post("/games/1/teams", "sub-1", json!({ "name": "Team 1" }))
        .await;

    assert_eq!(response.status, StatusCode::CREATED);
    assert_eq!(
        response.json(),
        json!({ "team": { "id": 1, "name": "Team 1", "gameId": 1 } })
    );
}

#[tokio::test]
async fn create_team_with_players() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/teams",
            "sub-1",
            json!({
                "name": "Team 1",
                "players": [
                    { "name": "Player 1" },
                    { "name": "Player 2" },
                    { "name": "Player 3" },
                    { "name": "Player 4" },
                ],
            }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED);
    assert_eq!(
        response.json(),
        json!({
            "team": {
                "id": 1,
                "name": "Team 1",
                "gameId": 1,
                "players": [
                    { "id": 1, "name": "Player 1", "teamId": 1 },
                    { "id": 2, "name": "Player 2", "teamId": 1 },
                    { "id": 3, "name": "Player 3", "teamId": 1 },
                    { "id": 4, "name": "Player 4", "teamId": 1 },
                ],
            }
        })
    );
}

#[tokio::test]
async fn create_team_with_an_invalid_player_count() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/teams",
            "sub-1",
            json!({
                "name": "Team 1",
                "players": [
                    { "name": "Player 1" },
                    { "name": "Player 2" },
                    { "name": "Player 3" },
                    { "name": "Player 4" },
                    { "name": "Player 5" },
                ],
            }),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn create_team_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post("/games/1/teams", "sub-2", json!({ "name": "Team 1" }))
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn update_team() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .put(
            "/games/1/teams/1",
            "sub-1",
            json!({ "name": "Team 1 updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        json!({ "team": { "id": 1, "name": "Team 1 updated", "gameId": 1 } })
    );
}

#[tokio::test]
async fn update_team_invalid_team_id() {
    let case = case().await;

    let response = case
        .put(
            "/games/1/teams/invalid",
            "sub-1",
            json!({ "name": "Team 1 updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_team_invalid_game_id() {
    let case = case().await;

    let response = case
        .put(
            "/games/invalid/teams/1",
            "sub-1",
            json!({ "name": "Team 1 updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_team_not_owner() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .put(
            "/games/1/teams/1",
            "sub-2",
            json!({ "name": "Team 1 updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn update_team_game_not_found() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .put(
            "/games/2/teams/1",
            "sub-1",
            json!({ "name": "Team 1 updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_team_not_found() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case
        .put(
            "/games/1/teams/2",
            "sub-1",
            json!({ "name": "Team 2 updated" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_team() {
    let case = case().await;
    case.sql("games_setup_with_team.sql").await;

    let response = case.delete("/games/1/teams/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn delete_team_game_not_found() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/2/teams/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_team_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/1/teams/1", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn delete_team_invalid_game_id() {
    let case = case().await;

    let response = case.delete("/games/invalid/teams/1", "sub-2").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn delete_team_invalid_team_id() {
    let case = case().await;

    let response = case.delete("/games/1/teams/invalid", "sub-2").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn create_team_while_the_tables_are_assigned() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;
    case.advance_sequences().await;

    let response = case
        .post("/games/1/teams", "sub-1", json!({ "name": "Team 9" }))
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game setup already assigned, reset the setup first" })
    );
    assert_eq!(
        case.count("SELECT COUNT(*) FROM teams WHERE game_id = 1")
            .await,
        8,
        "team must not be created"
    );
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn create_team_in_a_running_game() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;
    case.advance_sequences().await;

    let response = case
        .post("/games/1/teams", "sub-1", json!({ "name": "Team 9" }))
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.json(), json!({ "error": "Game is not editable" }));
    assert_eq!(
        case.count("SELECT COUNT(*) FROM teams WHERE game_id = 1")
            .await,
        8,
        "team must not be created"
    );
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn delete_team_while_the_tables_are_assigned() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.delete("/games/1/teams/8", "sub-1").await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game setup already assigned, reset the setup first" })
    );
    assert_eq!(
        case.count("SELECT COUNT(*) FROM teams WHERE game_id = 1")
            .await,
        8,
        "team must not be deleted"
    );
    case.assert_tables_assigned().await;
}

#[tokio::test]
async fn delete_team_in_a_running_game() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case.delete("/games/1/teams/8", "sub-1").await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(response.json(), json!({ "error": "Game is not editable" }));
    assert_eq!(
        case.count("SELECT COUNT(*) FROM teams WHERE game_id = 1")
            .await,
        8,
        "team must not be deleted"
    );
    case.assert_tables_assigned().await;
}
