//! `/health/live` and `/health/ready`.

use crate::harness::{app, call, case, fresh_database};
use axum::http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn liveness_check_pass() {
    let case = case().await;

    let response = case.get_anonymous("/health/live").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json(), json!({ "status": "pass" }));
}

#[tokio::test]
async fn readiness_check_pass() {
    let case = case().await;

    let response = case.get_anonymous("/health/ready").await;

    assert_eq!(response.status, StatusCode::OK);

    let body = response.json();
    assert_eq!(body["status"], json!("pass"));
    assert_eq!(body["checks"]["database"]["status"], json!("pass"));
    assert_eq!(body["checks"]["firebase"]["status"], json!("pass"));
}

#[tokio::test]
async fn readiness_check_database_not_available_fail() {
    let (pool, container) = fresh_database().await;
    let router = app(&pool);

    container
        .stop_with_timeout(Some(0))
        .await
        .expect("stop the database");

    let response = call(router, axum::http::Method::GET, "/health/ready", None, None).await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.json()["status"], json!("fail"));
    assert_eq!(
        response.json()["checks"]["database"]["status"],
        json!("fail")
    );
    assert_eq!(
        response.json()["checks"]["firebase"]["status"],
        json!("pass")
    );
}
