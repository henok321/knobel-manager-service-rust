//! The two public documents: the served spec must equal the file in `openapi/`, `/docs` is Swagger UI.

use axum::http::StatusCode;

use crate::harness::case;

#[tokio::test]
async fn openapi_yaml_is_served_byte_identical() {
    let case = case().await;

    let response = case.get_anonymous("/openapi.yaml").await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.body,
        include_str!("../../openapi/openapi.yaml"),
        "the served spec must be the file the handlers are written against"
    );
}

#[tokio::test]
async fn swagger_docs_are_served() {
    let case = case().await;

    let response = case.get_anonymous("/docs").await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(
        response
            .header(axum::http::header::CONTENT_TYPE)
            .contains("text/html"),
        "swagger docs must be served as HTML, got {}",
        response.header(axum::http::header::CONTENT_TYPE)
    );
    assert!(response.body.contains("Knobel Manager API Docs"));
}
