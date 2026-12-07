//! `/games` — lifecycle, ownership guards and the frozen configuration.

use axum::http::{StatusCode, header};
use serde_json::json;

use crate::harness::{case, fixture_json};

fn update_body(status: Option<&str>) -> serde_json::Value {
    let mut body = json!({
        "name": "Game 1",
        "numberOfRounds": 1,
        "teamSize": 4,
        "tableSize": 4,
    });

    if let Some(status) = status {
        body["status"] = json!(status);
    }

    body
}

#[tokio::test]
async fn find_games_empty() {
    let case = case().await;
    let response = case.get("/games", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), json!({ "games": [] }));
}

#[tokio::test]
async fn find_games() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("games_setup.json"));
}

#[tokio::test]
async fn find_game_by_id() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("games_setup_by_id.json"));
}

#[tokio::test]
async fn find_game_by_id_returns_round_skeletons_without_tables() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;

    let response = case.get("/games/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        fixture_json("games_setup_by_id_tables_scores.json")
    );
}

#[tokio::test]
async fn find_game_by_id_orders_teams_and_players_by_id_after_rows_are_rewritten() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;
    case.sql("reorder_heap.sql").await;

    let response = case.get("/games/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        fixture_json("games_setup_by_id_tables_scores.json")
    );
}

#[tokio::test]
async fn find_game_by_id_not_found() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games/2", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(response.json(), json!({ "error": "Game not found" }));
}

/// Go answered with its own `strconv` message here; the contract is the 400, not the wording.
#[tokio::test]
async fn find_game_by_id_invalid_game_id() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games/invalid", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn find_game_by_id_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games/1", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn find_game_by_id_not_owner_but_super_admin() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games/1", "sub-3").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("games_setup_by_id.json"));
}

#[tokio::test]
async fn create_game() {
    let case = case().await;

    let response = case
        .post(
            "/games",
            "sub-1",
            json!({ "name": "Game 1", "numberOfRounds": 2, "teamSize": 4, "tableSize": 4 }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CREATED);
    assert_eq!(response.header(header::LOCATION), "/games/1");
    assert_eq!(
        response.json(),
        json!({
            "game": {
                "id": 1,
                "name": "Game 1",
                "teamSize": 4,
                "tableSize": 4,
                "numberOfRounds": 2,
                "status": "setup",
                "owners": [ { "gameId": 1, "ownerSub": "sub-1", "email": "sub-1@example.org" } ],
            }
        })
    );
}

#[tokio::test]
async fn create_game_invalid_request() {
    let case = case().await;

    let response = case.post("/games", "sub-1", json!({})).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_game() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .put(
            "/games/1",
            "sub-1",
            json!({
                "name": "Game 1 updated",
                "numberOfRounds": 3,
                "teamSize": 4,
                "tableSize": 4,
            }),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        json!({
            "game": {
                "id": 1,
                "name": "Game 1 updated",
                "teamSize": 4,
                "tableSize": 4,
                "numberOfRounds": 3,
                "status": "setup",
                "owners": [ { "gameId": 1, "ownerSub": "sub-1", "email": "sub-1@example.org" } ],
            }
        })
    );
}

#[tokio::test]
async fn update_game_status_to_in_progress() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let mut body = update_body(Some("in_progress"));
    body["numberOfRounds"] = json!(2);

    let response = case.put("/games/1", "sub-1", body).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["game"]["status"], json!("in_progress"));
    assert_eq!(case.game_status().await, "in_progress");
}

#[tokio::test]
async fn update_game_status_to_in_progress_without_setup() {
    let case = case().await;
    case.sql("games_setup_assignable.sql").await;

    let mut body = update_body(Some("in_progress"));
    body["numberOfRounds"] = json!(2);

    let response = case.put("/games/1", "sub-1", body).await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(case.game_status().await, "setup");
}

#[tokio::test]
async fn update_game_status_to_completed_with_incomplete_scores() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put("/games/1", "sub-1", update_body(Some("completed")))
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(case.game_status().await, "in_progress");
}

#[tokio::test]
async fn update_game_status_to_completed() {
    let case = case().await;
    case.sql("games_setup_assigned_scores_entered.sql").await;

    let response = case
        .put("/games/1", "sub-1", update_body(Some("completed")))
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["game"]["status"], json!("completed"));
    assert_eq!(case.game_status().await, "completed");
}

#[tokio::test]
async fn update_game_status_to_in_progress_with_invalid_setup() {
    let case = case().await;
    case.sql("games_setup_not_assignable.sql").await;

    let mut body = update_body(Some("in_progress"));
    body["numberOfRounds"] = json!(2);

    let response = case.put("/games/1", "sub-1", body).await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(case.game_status().await, "setup");
}

#[tokio::test]
async fn update_game_invalid_request() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .put(
            "/games/1",
            "sub-1",
            json!({ "name": "Game 1 updated", "numberOfRounds": 3 }),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_game_not_found() {
    let case = case().await;

    let response = case
        .put(
            "/games/1",
            "sub-1",
            json!({
                "name": "Game 1 updated",
                "numberOfRounds": 3,
                "teamSize": 4,
                "tableSize": 4,
            }),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_game_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .put(
            "/games/1",
            "sub-2",
            json!({
                "name": "Game 1 updated",
                "numberOfRounds": 3,
                "teamSize": 4,
                "tableSize": 4,
            }),
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn delete_game() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn delete_game_not_found() {
    let case = case().await;

    let response = case.delete("/games/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_game_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/1", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn update_game_status_back_to_setup_while_nothing_is_scored() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put("/games/1", "sub-1", update_body(Some("setup")))
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(case.game_status().await, "setup");
}

#[tokio::test]
async fn update_game_status_back_to_setup_once_scores_exist() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;

    let response = case
        .put("/games/1", "sub-1", update_body(Some("setup")))
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Invalid status transition" })
    );
    assert_eq!(case.game_status().await, "in_progress");
    assert_eq!(
        case.count("SELECT COUNT(*) FROM scores").await,
        4,
        "scores must survive a rejected transition"
    );
}

#[tokio::test]
async fn update_game_status_from_completed_back_to_in_progress() {
    let case = case().await;
    case.sql("games_setup_assigned_scores_entered.sql").await;
    case.run("UPDATE games SET status = 'completed' WHERE id = 1")
        .await;

    let response = case
        .put("/games/1", "sub-1", update_body(Some("in_progress")))
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Invalid status transition" })
    );
    assert_eq!(case.game_status().await, "completed");
}

#[tokio::test]
async fn update_game_status_from_completed_back_to_setup() {
    let case = case().await;
    case.sql("games_setup_assigned_scores_entered.sql").await;
    case.run("UPDATE games SET status = 'completed' WHERE id = 1")
        .await;

    let response = case
        .put("/games/1", "sub-1", update_body(Some("setup")))
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Invalid status transition" })
    );
    assert_eq!(case.game_status().await, "completed");
}

#[tokio::test]
async fn update_game_status_to_an_unknown_value() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let mut body = update_body(Some("banana"));
    body["numberOfRounds"] = json!(2);

    let response = case.put("/games/1", "sub-1", body).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(response.json(), json!({ "error": "Invalid status" }));
    assert_eq!(case.game_status().await, "setup");
}

#[tokio::test]
async fn change_the_table_size_once_the_tables_are_assigned() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let mut body = update_body(Some("setup"));
    body["numberOfRounds"] = json!(2);
    body["tableSize"] = json!(2);

    let response = case.put("/games/1", "sub-1", body).await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game setup already assigned, reset the setup first" })
    );
    assert_eq!(
        case.run_get_text("SELECT table_size::text FROM games WHERE id = 1")
            .await,
        "4",
        "the assignment must keep the size it was built for"
    );
}

#[tokio::test]
async fn rename_a_game_once_the_tables_are_assigned() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let mut body = update_body(Some("setup"));
    body["numberOfRounds"] = json!(2);
    body["name"] = json!("Game 1 renamed");

    let response = case.put("/games/1", "sub-1", body).await;

    assert_eq!(response.status, StatusCode::OK);
    case.assert_tables_assigned().await;
}
