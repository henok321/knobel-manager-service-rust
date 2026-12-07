//! `/games/{gameId}/tables` and `/games/{gameId}/rounds/{n}/tables[/{n}]`.

use axum::http::StatusCode;

use crate::harness::{case, fixture_json};

#[tokio::test]
async fn get_all_tables_across_rounds() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("game_1_tables.json"));
}

#[tokio::test]
async fn get_all_tables_forbidden() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/tables", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn get_all_tables_game_not_found() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/2/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_all_tables_invalid_game_id() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/invalid/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn get_tables_of_round_one() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/1/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("round_1_tables.json"));
}

#[tokio::test]
async fn get_tables_of_round_one_with_scores() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;

    let response = case.get("/games/1/rounds/1/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("round_1_tables_scores.json"));
}

#[tokio::test]
async fn get_tables_of_round_one_orders_scores_and_players_by_id_after_rows_are_rewritten() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;
    case.sql("reorder_heap.sql").await;

    let response = case.get("/games/1/rounds/1/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("round_1_tables_scores.json"));
}

#[tokio::test]
async fn get_tables_of_round_two() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/2/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("round_2_tables.json"));
}

#[tokio::test]
async fn get_tables_of_a_round_forbidden() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/1/tables", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn get_tables_game_not_found() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/2/rounds/1/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_tables_round_not_found() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/3/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_tables_invalid_round_number() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/invalid/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn get_tables_invalid_game_id() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/invalid/rounds/1/tables", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn get_table_by_number() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/1/tables/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), fixture_json("round_1_tables_1.json"));
}

#[tokio::test]
async fn get_table_by_number_forbidden() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/1/tables/1", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn get_table_by_number_game_not_found() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/2/rounds/1/tables/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_table_by_number_round_not_found() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/3/tables/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_table_by_number_table_not_found() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/1/tables/40", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_table_by_number_invalid_game_id() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case
        .get("/games/invalid/rounds/1/tables/invalid", "sub-1")
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn get_table_by_number_invalid_round_number() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/invalid/tables/1", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn get_table_by_number_invalid_table_number() {
    let case = case().await;
    case.sql("games_setup_with_tables.sql").await;

    let response = case.get("/games/1/rounds/1/tables/invalid", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}
