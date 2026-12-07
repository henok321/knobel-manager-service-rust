//! `/games/{gameId}/owners` — adding by email, removing, and never stranding a game.

use axum::http::StatusCode;
use serde_json::json;

use crate::harness::case;

#[tokio::test]
async fn add_owner_by_email() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/owners",
            "sub-1",
            json!({ "email": "sub-2@example.org" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        case.count("SELECT count(*) FROM game_owners WHERE game_id=1 AND owner_sub='sub-2'")
            .await,
        1,
        "expected sub-2 to be an owner"
    );
}

#[tokio::test]
async fn add_owner_unknown_email() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/owners",
            "sub-1",
            json!({ "email": "ghost@example.org" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn add_owner_already_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/owners",
            "sub-1",
            json!({ "email": "sub-1@example.org" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn add_owner_missing_email() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.post("/games/1/owners", "sub-1", json!({})).await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn add_owner_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/1/owners",
            "sub-2",
            json!({ "email": "sub-3@example.org" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn add_owner_game_not_found() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case
        .post(
            "/games/2/owners",
            "sub-1",
            json!({ "email": "sub-2@example.org" }),
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn remove_owner() {
    let case = case().await;
    case.sql("games_setup_two_owners.sql").await;

    let response = case.delete("/games/1/owners/sub-2", "sub-1").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        case.count("SELECT count(*) FROM game_owners WHERE game_id=1 AND owner_sub='sub-2'")
            .await,
        0,
        "expected sub-2 to be removed"
    );
}

#[tokio::test]
async fn remove_last_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/1/owners/sub-1", "sub-1").await;

    assert_eq!(response.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn remove_owner_not_present() {
    let case = case().await;
    case.sql("games_setup_two_owners.sql").await;

    let response = case.delete("/games/1/owners/sub-9", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn remove_owner_not_owner() {
    let case = case().await;
    case.sql("games_setup_two_owners.sql").await;

    let response = case.delete("/games/1/owners/sub-1", "sub-3").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

/// Two owners removing each other must not leave the game ownerless.
#[tokio::test]
async fn concurrent_owner_removal() {
    let case = case().await;
    case.sql("games_setup_two_owners.sql").await;

    let (first, second) = tokio::join!(
        case.delete("/games/1/owners/sub-2", "sub-1"),
        case.delete("/games/1/owners/sub-1", "sub-2"),
    );

    let mut statuses = [first.status, second.status];
    statuses.sort();

    assert_eq!(
        case.count("SELECT COUNT(*) FROM game_owners WHERE game_id = 1")
            .await,
        1,
        "two owners removing each other must not leave the game ownerless"
    );
    assert_eq!(
        statuses[0],
        StatusCode::OK,
        "exactly one removal must succeed"
    );
    assert!(
        [StatusCode::FORBIDDEN, StatusCode::CONFLICT].contains(&statuses[1]),
        "the loser must be refused: 403 once its own sub is gone, 409 if it would strand the last owner, got {}",
        statuses[1]
    );
}
