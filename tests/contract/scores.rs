//! `PUT /games/{gameId}/rounds/{n}/tables/{n}/scores` — only in a running game, only for seated
//! players, only by an owner.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::harness::{case, fixture_json};

const TABLE_ONE: &str = "/games/1/rounds/1/tables/1/scores";

fn scores(player_ids: [i64; 4]) -> Value {
    let values: Vec<Value> = player_ids
        .iter()
        .zip([6, 3, 2, 1])
        .map(|(player_id, score)| json!({ "playerId": player_id, "score": score }))
        .collect();

    json!({ "scores": values })
}

#[tokio::test]
async fn add_new_score_for_game() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case.put(TABLE_ONE, "sub-1", scores([1, 5, 9, 13])).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        fixture_json("game_update_score_response.json")
    );
}

#[tokio::test]
async fn update_existing_score_for_game() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;
    case.sql("reorder_heap.sql").await;

    let response = case.put(TABLE_ONE, "sub-1", scores([1, 5, 9, 13])).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.json(),
        fixture_json("game_update_score_response.json")
    );
}

/// Go answers 404 here, not 403: the table lookup runs before the ownership check.
#[tokio::test]
async fn update_score_not_game_owner() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case.put(TABLE_ONE, "sub-2", scores([1, 5, 9, 13])).await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_score_game_not_found() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            "/games/2/rounds/1/tables/1/scores",
            "sub-1",
            scores([1, 5, 9, 13]),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_score_round_not_found() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            "/games/1/rounds/2/tables/1/scores",
            "sub-1",
            scores([1, 5, 9, 13]),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_score_table_not_found() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            "/games/1/rounds/1/tables/35/scores",
            "sub-1",
            scores([1, 5, 9, 13]),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_score_invalid_game_id() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            "/games/invalid/rounds/1/tables/1/scores",
            "sub-1",
            scores([1, 5, 9, 13]),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_score_invalid_round_number() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            "/games/1/rounds/invalid/tables/1/scores",
            "sub-1",
            scores([1, 5, 9, 13]),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_score_invalid_table_number() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            "/games/1/rounds/1/tables/invalid/scores",
            "sub-1",
            scores([1, 5, 9, 13]),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

/// Player 17 exists but is seated at table 2, not table 1 (players 1, 5, 9, 13).
#[tokio::test]
async fn reject_score_for_a_player_not_seated_at_the_table() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case.put(TABLE_ONE, "sub-1", scores([1, 5, 9, 17])).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        case.count("SELECT COUNT(*) FROM scores WHERE player_id = 17")
            .await,
        0,
        "no score row may be written for a player not seated at the table"
    );
}

#[tokio::test]
async fn update_score_invalid_request_body() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;

    let response = case
        .put(
            TABLE_ONE,
            "sub-1",
            json!({ "scores": [
                { "playerId": 1, "score": "invalid" },
                { "playerId": 5, "score": 3 },
                { "playerId": 9, "score": 2 },
                { "playerId": 13, "score": 1 },
            ] }),
        )
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn update_score_before_the_game_started() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.put(TABLE_ONE, "sub-1", scores([1, 5, 9, 13])).await;

    assert_eq!(response.status, StatusCode::CONFLICT);
    assert_eq!(
        response.json(),
        json!({ "error": "Game is not in progress" })
    );
    assert_eq!(
        case.count("SELECT COUNT(*) FROM scores").await,
        0,
        "no score may be written before the game starts"
    );
}
