//! The runtime migration path: once applied, a restart applies nothing.

use std::fs;

use crate::harness::fresh_database;

#[tokio::test]
async fn migrations_are_applied_once() {
    let files = fs::read_dir("db_migration")
        .expect("read db_migration")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "sql"))
        .count();

    let (pool, _container) = fresh_database().await;

    let first = knobel_manager_service::migrations::apply(&pool, "db_migration")
        .await
        .expect("apply migrations");
    let second = knobel_manager_service::migrations::apply(&pool, "db_migration")
        .await
        .expect("re-apply migrations");

    assert_eq!(first, files);
    assert_eq!(second, 0, "a restart re-runs nothing");

    let versions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM goose_db_version WHERE version_id > 0")
            .fetch_one(&pool)
            .await
            .expect("count recorded versions");

    assert_eq!(usize::try_from(versions).unwrap_or_default(), files);
}
