//! The audit log: Postgres triggers and actor attribution.
//!
//! One Go test is deliberately not ported: `TestAuditActorCoversAssociations` drives GORM's
//! association insert directly, which has no HTTP counterpart.

use axum::http::StatusCode;
use serde_json::json;

use crate::harness::{AuditRow, case};

#[tokio::test]
async fn insert_records_one_row_with_the_system_actor() {
    let case = case().await;

    case.run(
        "INSERT INTO games (id, game_name, team_size, table_size, number_of_rounds, status)
         VALUES (1, 'Game 1', 4, 4, 2, 'setup')",
    )
    .await;

    let rows = case.audit_rows().await;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entity, "games");
    assert_eq!(rows[0].action, "insert");
    assert_eq!(rows[0].row_id, "1");
    assert_eq!(rows[0].actor_sub, "system");
    assert_eq!(rows[0].game_id, Some(1));
    assert!(rows[0].old.is_none());
    assert!(
        rows[0]
            .new
            .as_ref()
            .is_some_and(|new| new.to_string().contains("Game 1"))
    );
}

#[tokio::test]
async fn update_records_before_and_after() {
    let case = case().await;
    case.seed_game_with_player_and_score().await;
    case.reset_audit_events().await;

    case.run("UPDATE games SET game_name = 'Game 1 updated' WHERE id = 1")
        .await;

    let rows = case.audit_rows().await;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].action, "update");
    assert_eq!(rows[0].old.as_ref().unwrap()["game_name"], json!("Game 1"));
    assert_eq!(
        rows[0].new.as_ref().unwrap()["game_name"],
        json!("Game 1 updated")
    );
}

/// What GORM's `Save` emitted for an unchanged form: every column rewritten, `updated_at` bumped.
#[tokio::test]
async fn unchanged_update_writes_nothing() {
    let case = case().await;
    case.seed_game_with_player_and_score().await;
    case.reset_audit_events().await;

    case.run(
        "UPDATE games SET game_name = game_name, status = status, updated_at = NOW() WHERE id = 1",
    )
    .await;

    assert!(case.audit_rows().await.is_empty());
}

#[tokio::test]
async fn game_id_resolves_through_parent_tables() {
    let case = case().await;
    case.seed_game_with_player_and_score().await;

    let rows = case.audit_rows().await;
    let by_entity =
        |entity: &str| -> Option<&AuditRow> { rows.iter().find(|row| row.entity == entity) };

    assert_eq!(
        by_entity("players").expect("players are audited").game_id,
        Some(1)
    );
    assert_eq!(
        by_entity("scores").expect("scores are audited").game_id,
        Some(1)
    );
}

#[tokio::test]
async fn derived_tables_are_not_audited() {
    let case = case().await;
    case.seed_game_with_player_and_score().await;

    case.run("INSERT INTO table_players (game_table_id, player_id) VALUES (1, 1)")
        .await;

    let rows = case.audit_rows().await;

    assert!(
        !rows.is_empty(),
        "the seed writes audited rows; an empty result would pass this vacuously"
    );

    for row in rows {
        assert!(
            !["rounds", "game_tables", "table_players"].contains(&row.entity.as_str()),
            "{} must not be audited",
            row.entity
        );
    }
}

#[tokio::test]
async fn direct_child_delete_is_recorded() {
    let case = case().await;
    case.seed_game_with_player_and_score().await;
    case.reset_audit_events().await;

    case.run("DELETE FROM scores WHERE id = 1").await;

    let rows = case.audit_rows().await;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entity, "scores");
    assert_eq!(rows[0].action, "delete");
    assert_eq!(rows[0].game_id, Some(1));
    assert!(rows[0].old.is_some());
    assert!(rows[0].new.is_none());
}

#[tokio::test]
async fn cascade_delete_is_suppressed() {
    let case = case().await;
    case.seed_game_with_player_and_score().await;
    case.reset_audit_events().await;

    case.run("DELETE FROM games WHERE id = 1").await;

    let rows = case.audit_rows().await;

    assert_eq!(
        rows.len(),
        1,
        "deleting a game must record one event, not one per cascaded child"
    );
    assert_eq!(rows[0].entity, "games");
    assert_eq!(rows[0].action, "delete");
}

#[tokio::test]
async fn create_game_records_the_game_and_its_owner() {
    let case = case().await;

    let response = case
        .post(
            "/games",
            "sub-1",
            json!({ "name": "Game 1", "numberOfRounds": 2, "teamSize": 4, "tableSize": 4 }),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);

    let rows = case.audit_rows().await;
    assert_eq!(rows.len(), 2);

    let game = rows
        .iter()
        .find(|row| row.entity == "games")
        .expect("game event");
    assert_eq!(game.action, "insert");
    assert_eq!(game.actor_sub, "sub-1");

    let owner = rows
        .iter()
        .find(|row| row.entity == "game_owners")
        .expect("owner event");
    assert_eq!(owner.row_id, "sub-1");
    assert_eq!(owner.actor_sub, "sub-1");
    assert_eq!(owner.game_id, Some(1));
}

#[tokio::test]
async fn create_team_records_the_calling_user() {
    let case = case().await;
    case.sql("games_setup.sql").await;
    case.reset_audit_events().await;

    let response = case
        .post("/games/1/teams", "sub-1", json!({ "name": "Team 1" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED);

    let rows = case.audit_rows().await;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entity, "teams");
    assert_eq!(rows[0].action, "insert");
    assert_eq!(rows[0].actor_sub, "sub-1");
    assert_eq!(rows[0].actor_email, "sub-1@example.org");
    assert_eq!(rows[0].game_id, Some(1));
}

#[tokio::test]
async fn update_game_records_the_calling_user() {
    let case = case().await;
    case.sql("games_setup.sql").await;
    case.reset_audit_events().await;

    let response = case
        .put(
            "/games/1",
            "sub-1",
            json!({
                "name": "Game 1 updated",
                "numberOfRounds": 2,
                "teamSize": 4,
                "tableSize": 4,
                "status": "setup",
            }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK);

    let updates: Vec<AuditRow> = case
        .audit_rows()
        .await
        .into_iter()
        .filter(|row| row.entity == "games" && row.action == "update")
        .collect();

    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].actor_sub, "sub-1");
    assert_eq!(
        updates[0].new.as_ref().unwrap()["game_name"],
        json!("Game 1 updated")
    );
}

#[tokio::test]
async fn delete_team_records_one_event_not_one_per_cascaded_player() {
    let case = case().await;
    case.sql("games_setup_with_team_player.sql").await;
    case.reset_audit_events().await;

    let response = case.delete("/games/1/teams/1", "sub-1").await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);

    let rows = case.audit_rows().await;

    assert_eq!(
        rows.len(),
        1,
        "one event per user action: the cascaded player deletion is deliberately not recorded"
    );
    assert_eq!(rows[0].entity, "teams");
    assert_eq!(rows[0].action, "delete");
    assert_eq!(rows[0].actor_sub, "sub-1");
}

#[tokio::test]
async fn delete_game_records_one_event_attributed_to_the_caller() {
    let case = case().await;
    case.sql("games_setup_with_team_player.sql").await;
    case.reset_audit_events().await;

    let response = case.delete("/games/1", "sub-1").await;
    assert_eq!(response.status, StatusCode::NO_CONTENT);

    let rows = case.audit_rows().await;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entity, "games");
    assert_eq!(rows[0].action, "delete");
    assert_eq!(rows[0].actor_sub, "sub-1");
}

/// Resubmitting identical scores must record nothing: the trigger's no-op guard is the only thing
/// standing between an upsert and a phantom event.
#[tokio::test]
async fn score_writes_are_attributed_and_resubmitting_records_nothing() {
    let case = case().await;
    case.sql("games_setup_assigned.sql").await;
    case.reset_audit_events().await;

    let body = json!({ "scores": [
        { "playerId": 1, "score": 6 },
        { "playerId": 5, "score": 3 },
        { "playerId": 9, "score": 2 },
        { "playerId": 13, "score": 1 },
    ] });

    let response = case
        .put("/games/1/rounds/1/tables/1/scores", "sub-1", body.clone())
        .await;
    assert_eq!(response.status, StatusCode::OK);

    let rows = case.audit_rows().await;
    assert_eq!(rows.len(), 4, "one event per score in the submission");

    for row in &rows {
        assert_eq!(row.entity, "scores");
        assert_eq!(row.actor_sub, "sub-1");
        assert_eq!(row.actor_email, "sub-1@example.org");
        assert_eq!(row.game_id, Some(1));
    }

    case.reset_audit_events().await;

    let response = case
        .put("/games/1/rounds/1/tables/1/scores", "sub-1", body)
        .await;
    assert_eq!(response.status, StatusCode::OK);

    assert!(case.audit_rows().await.is_empty());
}
