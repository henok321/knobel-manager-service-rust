//! HTTP layer: the router, its state and the extractors the handlers share.

pub mod auth;
pub mod dto;
pub mod error;
pub mod handlers;
pub mod json;

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::{HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};

use self::{
    auth::SharedAuthenticator,
    handlers::{
        add_owner, create_game, create_player, create_team, delete_game, delete_player,
        delete_team, get_audit_log, get_game, get_game_tables, get_games, get_table, get_tables,
        liveness_check, readiness_check, remove_owner, reset_game_setup, setup_game, update_game,
        update_player, update_scores, update_team,
    },
};

const OPENAPI: &str = include_str!("../../openapi/openapi.yaml");
const SWAGGER: &str = include_str!("../../openapi/swagger.html");

/// Swagger UI comes from unpkg, so `/docs` needs a wider policy than the API. The handler sets it
/// first and the header layer leaves an existing value alone.
const DOCS_CSP: &str = "default-src 'self'; style-src 'self' https://unpkg.com; \
                        script-src 'self' https://unpkg.com 'unsafe-inline'; img-src 'self' data:";
const API_CSP: &str = "default-src 'self'";
const MAX_REQUEST_BYTES: usize = 1 << 20;

// HSTS is missing on purpose: the Go service only sets it on a TLS connection, and this one
// always listens behind the proxy.
const SECURITY_HEADERS: [(HeaderName, &str); 6] = [
    (HeaderName::from_static("x-content-type-options"), "nosniff"),
    (HeaderName::from_static("x-frame-options"), "DENY"),
    (HeaderName::from_static("content-security-policy"), API_CSP),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        "same-origin",
    ),
    (HeaderName::from_static("referrer-policy"), "no-referrer"),
    (header::CACHE_CONTROL, "no-cache"),
];

const PREFLIGHT_METHOD_HEADER: HeaderName =
    HeaderName::from_static("access-control-request-method");

#[derive(Debug, Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub auth: SharedAuthenticator,
}

/// The whole surface of `openapi/openapi.yaml`: two public documents, the two health probes and the
/// authenticated API tree.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/openapi.yaml", get(openapi_document))
        .route("/docs", get(swagger_document))
        .route("/health/live", get(liveness_check))
        .route("/health/ready", get(readiness_check))
        .route("/games", get(get_games).post(create_game))
        .route(
            "/games/{game_id}",
            get(get_game).put(update_game).delete(delete_game),
        )
        .route(
            "/games/{game_id}/setup",
            post(setup_game).delete(reset_game_setup),
        )
        .route("/games/{game_id}/owners", post(add_owner))
        .route(
            "/games/{game_id}/owners/{owner_sub}",
            axum::routing::delete(remove_owner),
        )
        .route("/games/{game_id}/teams", post(create_team))
        .route(
            "/games/{game_id}/teams/{team_id}",
            put(update_team).delete(delete_team),
        )
        .route(
            "/games/{game_id}/teams/{team_id}/players",
            post(create_player),
        )
        .route(
            "/games/{game_id}/teams/{team_id}/players/{player_id}",
            put(update_player).delete(delete_player),
        )
        .route("/games/{game_id}/tables", get(get_game_tables))
        .route(
            "/games/{game_id}/rounds/{round_number}/tables",
            get(get_tables),
        )
        .route(
            "/games/{game_id}/rounds/{round_number}/tables/{table_number}",
            get(get_table),
        )
        .route(
            "/games/{game_id}/rounds/{round_number}/tables/{table_number}/scores",
            put(update_scores),
        )
        .route("/games/{game_id}/audit", get(get_audit_log))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
        .layer(middleware::from_fn(log_request))
        .layer(middleware::from_fn(security_headers))
        .layer(middleware::from_fn(cors))
        .with_state(state)
}

async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();

    let response = next.run(request).await;
    let status = response.status();

    tracing::info!(%method, %path, %status, "Incoming request");

    response
}

/// Same headers as the Go middleware; `entry` so a handler's own value (the `/docs` policy) wins.
async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;

    for (name, value) in SECURITY_HEADERS {
        response
            .headers_mut()
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    }

    response
}

/// Echoes the request origin instead of `*`: browsers reject `*` when credentials are allowed.
async fn cors(request: Request, next: Next) -> Response {
    let origin = request.headers().get(header::ORIGIN).cloned();
    let preflight = request.method() == Method::OPTIONS
        && request.headers().contains_key(PREFLIGHT_METHOD_HEADER);

    let mut response = if preflight {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };

    let headers = response.headers_mut();

    if preflight {
        headers
            .entry(header::ACCESS_CONTROL_ALLOW_METHODS)
            .or_insert(HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"));
        headers
            .entry(header::ACCESS_CONTROL_ALLOW_HEADERS)
            .or_insert(HeaderValue::from_static("Authorization, Content-Type"));
        headers
            .entry(header::ACCESS_CONTROL_MAX_AGE)
            .or_insert(HeaderValue::from_static("300"));
    }

    if let Some(origin) = origin {
        headers
            .entry(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .or_insert(origin);
        headers
            .entry(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            .or_insert(HeaderValue::from_static("true"));
        headers.append(header::VARY, HeaderValue::from_static("Origin"));
    }

    response
}

async fn openapi_document() -> Response {
    document("text/yaml; charset=utf-8", OPENAPI, API_CSP)
}

async fn swagger_document() -> Response {
    document("text/html; charset=utf-8", SWAGGER, DOCS_CSP)
}

/// `Content-Disposition: inline` matches the Go service: browsers render, they do not download.
fn document(content_type: &'static str, body: &'static str, csp: &'static str) -> Response {
    let mut response = (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, "inline"),
        ],
        body,
    )
        .into_response();

    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(csp),
    );

    response
}
