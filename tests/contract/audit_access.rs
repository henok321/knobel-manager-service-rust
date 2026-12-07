//! The audit read endpoint: who may read a trail, what it publishes and what it hides.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::harness::{AuditRow, case};

/// Fails when an audited table gains a column: that column reaches every owner with no code change.
fn assert_published_columns(events: &[Value], entity: &str, expected: &[&str]) {
    let event = events
        .iter()
        .find(|event| event["entity"] == entity && event["new"].is_object())
        .unwrap_or_else(|| {
            panic!("no {entity} event with a new row found; the pin asserts nothing")
        });

    let mut keys: Vec<&str> = event["new"]
        .as_object()
        .expect("new is an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();

    let mut expected = expected.to_vec();
    expected.sort_unstable();

    assert_eq!(keys, expected, "published column set for {entity} changed");
}

/// Why `audit_events.game_id` has no foreign key: the trail outlives the game it describes.
#[tokio::test]
async fn a_deleted_games_trail_stays_readable_to_its_former_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/1", "sub-1").await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);

    let events = case.audit_log(1, "sub-1").await.expect("readable");
    assert!(
        !events.is_empty(),
        "the deleted game must still have a trail"
    );

    let deletions: Vec<&Value> = events
        .iter()
        .filter(|event| event["entity"] == "games" && event["action"] == "delete")
        .collect();

    assert_eq!(
        deletions.len(),
        1,
        "the deletion must be readable after the game is gone"
    );
    assert_eq!(deletions[0]["actorSub"], json!("sub-1"));
}

/// 404 rather than 403: a non-owner learns nothing about whether the game existed.
#[tokio::test]
async fn a_deleted_games_trail_is_not_readable_to_anyone_else() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.delete("/games/1", "sub-1").await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);

    let response = case.get("/games/1/audit", "sub-2").await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

/// Deleting the game must not hand access back: matching any `game_owners` event and not the latest
/// would.
#[tokio::test]
async fn a_revoked_owner_cannot_read_the_trail_after_the_game_is_deleted() {
    let case = case().await;
    case.sql("games_setup_two_owners.sql").await;

    let response = case.delete("/games/1/owners/sub-2", "sub-1").await;
    assert_eq!(response.status, StatusCode::OK);

    let response = case.get("/games/1/audit", "sub-2").await;
    assert_eq!(response.status, StatusCode::FORBIDDEN);

    let response = case.delete("/games/1", "sub-1").await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);

    let response = case.get("/games/1/audit", "sub-2").await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);

    let events = case.audit_log(1, "sub-1").await.expect("readable");
    assert!(!events.is_empty(), "the remaining owner must still read it");
}

/// Reset deletes scores before their parents, so they resolve a game and escape cascade suppression.
#[tokio::test]
async fn setup_re_run_records_the_scores_it_destroys() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;
    case.run("UPDATE games SET status = 'setup' WHERE id = 1")
        .await;
    case.reset_audit_events().await;

    let response = case
        .request(
            axum::http::Method::POST,
            "/games/1/setup",
            Some("sub-1"),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);

    let score_deletes: Vec<AuditRow> = case
        .audit_rows()
        .await
        .into_iter()
        .filter(|row| row.entity == "scores" && row.action == "delete")
        .collect();

    assert_eq!(score_deletes.len(), 4, "every wiped score must be recorded");
    assert!(score_deletes.iter().all(|row| row.actor_sub == "sub-1"));
}

#[tokio::test]
async fn the_actor_does_not_persist_across_requests() {
    let case = case().await;
    case.sql("games_setup_two_owners.sql").await;
    case.reset_audit_events().await;

    for sub in ["sub-1", "sub-2"] {
        let response = case
            .post(
                "/games/1/teams",
                sub,
                json!({ "name": format!("Team {sub}") }),
            )
            .await;
        assert_eq!(response.status, StatusCode::CREATED);
    }

    let rows = case.audit_rows().await;

    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].actor_sub, "sub-1");
    assert_eq!(
        rows[1].actor_sub, "sub-2",
        "the second request must not inherit the first actor from the connection pool"
    );
}

#[tokio::test]
async fn read_audit_log_not_owner() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    let response = case.get("/games/1/audit", "sub-2").await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn read_audit_log_game_not_found() {
    let case = case().await;

    let response = case.get("/games/999/audit", "sub-1").await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn read_audit_log_invalid_game_id() {
    let case = case().await;

    let response = case.get("/games/invalid/audit", "sub-1").await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn read_audit_log_newest_first() {
    let case = case().await;
    case.sql("games_setup.sql").await;
    case.reset_audit_events().await;

    case.run("INSERT INTO teams (id, team_name, game_id) VALUES (1, 'Team 1', 1)")
        .await;
    case.run("UPDATE games SET game_name = 'Game 1 updated' WHERE id = 1")
        .await;

    let events = case.audit_log(1, "sub-1").await.expect("readable");

    assert_eq!(events.len(), 2);

    assert_eq!(events[0]["entity"], json!("games"));
    assert_eq!(events[0]["action"], json!("update"));
    assert_eq!(events[0]["entityId"], json!("1"));
    assert_eq!(events[0]["actorSub"], json!("system"));
    assert_eq!(events[0]["new"]["game_name"], json!("Game 1 updated"));
    assert_eq!(events[0]["old"]["game_name"], json!("Game 1"));

    assert_eq!(events[1]["entity"], json!("teams"));
    assert_eq!(events[1]["action"], json!("insert"));
    assert!(events[1]["old"].is_null());

    // Whole rows are published, so pinning the key set turns a widened API into a failing test.
    assert_published_columns(
        &events,
        "games",
        &[
            "id",
            "game_name",
            "team_size",
            "table_size",
            "number_of_rounds",
            "status",
            "created_at",
            "updated_at",
        ],
    );
    assert_published_columns(
        &events,
        "teams",
        &["id", "team_name", "game_id", "created_at", "updated_at"],
    );
}

#[tokio::test]
async fn published_columns_are_pinned_for_every_audited_table() {
    let case = case().await;
    case.sql("games_setup_assigned_with_scores.sql").await;

    let events = case.audit_log(1, "sub-1").await.expect("readable");
    assert!(!events.is_empty(), "the seed writes audited rows");

    assert_published_columns(&events, "game_owners", &["game_id", "owner_sub"]);
    assert_published_columns(
        &events,
        "players",
        &["id", "player_name", "team_id", "created_at", "updated_at"],
    );
    assert_published_columns(
        &events,
        "scores",
        &[
            "id",
            "player_id",
            "table_id",
            "score",
            "created_at",
            "updated_at",
        ],
    );
}

#[tokio::test]
async fn a_games_log_excludes_another_games_events() {
    let case = case().await;
    case.sql("games_setup.sql").await;

    case.run(
        "INSERT INTO games (id, game_name, team_size, table_size, number_of_rounds, status)
         VALUES (2, 'Game 2', 4, 4, 2, 'setup')",
    )
    .await;
    case.run("INSERT INTO game_owners (game_id, owner_sub) VALUES (2, 'sub-1')")
        .await;

    let game_one = case.audit_log(1, "sub-1").await.expect("readable");
    assert!(!game_one.is_empty(), "the seed writes audited rows");

    for event in &game_one {
        assert!(
            event["new"].is_object(),
            "every event here is an insert or update"
        );
        assert_ne!(
            event["new"]["game_name"],
            json!("Game 2"),
            "game 1's log must not contain game 2's events"
        );
    }

    let game_two = case.audit_log(2, "sub-1").await.expect("readable");
    assert_eq!(
        game_two.len(),
        2,
        "game 2 has exactly its own insert plus its owner"
    );

    for event in &game_two {
        assert_ne!(event["new"]["game_name"], json!("Game 1"));
    }
}
