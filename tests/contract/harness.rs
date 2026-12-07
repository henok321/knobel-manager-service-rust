//! One Postgres container and one router for the whole contract target.
//!
//! Every case runs against the real schema (`db_migration/`) and the real router with a fake
//! authenticator, so the tests exercise SQL and HTTP together — exactly what the Go suite did.
//!
//! Cases are serialised through [`case`]: the container is shared, and a case truncates every
//! table first, which another case running in parallel would see.

use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use knobel_manager_service::api::{AppState, auth::AuthFuture, router};
use serde_json::Value;
use sqlx::{PgPool, Row};
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use tokio::sync::{Mutex, MutexGuard, OnceCell};
use tower::ServiceExt;

use knobel_manager_service::api::auth::{AuthError, Authenticator, SharedAuthenticator, User};

const HEALTH_PROBE_TOKEN: &str = "health-check-invalid-token";

/// Mirrors the Go mock: the token is the UID, the email is derived from it.
#[derive(Debug, Default)]
pub struct FakeAuth;

impl Authenticator for FakeAuth {
    fn verify_token<'a>(&'a self, token: &'a str) -> AuthFuture<'a, Result<User, AuthError>> {
        let result = if token == HEALTH_PROBE_TOKEN {
            Err(AuthError::InvalidToken)
        } else {
            Ok(user(token))
        };

        Box::pin(async move { result })
    }

    fn user_by_email<'a>(&'a self, email: &'a str) -> AuthFuture<'a, Result<User, AuthError>> {
        let result = match email.strip_suffix("@example.org") {
            Some(uid) if !uid.is_empty() && uid != "ghost" => Ok(user(uid)),
            _ => Err(AuthError::NotFound),
        };

        Box::pin(async move { result })
    }

    fn email_by_uid<'a>(
        &'a self,
        uid: &'a str,
    ) -> AuthFuture<'a, Result<Option<String>, AuthError>> {
        let result = if uid == "ghost" {
            Err(AuthError::NotFound)
        } else {
            Ok(Some(format!("{uid}@example.org")))
        };

        Box::pin(async move { result })
    }
}

fn user(uid: &str) -> User {
    User {
        sub: uid.to_owned(),
        email: Some(format!("{uid}@example.org")),
    }
}

struct Database {
    url: String,
    // Dropping the container would delete the data under every other case.
    _container: testcontainers::ContainerAsync<Postgres>,
}

static DATABASE: OnceCell<Database> = OnceCell::const_new();
static MIGRATED: OnceCell<()> = OnceCell::const_new();
static LOCK: Mutex<()> = Mutex::const_new(());

/// The pool lives as long as one test's runtime: a pool shared between runtimes breaks as soon as
/// the runtime that created it shuts down.
async fn database_url() -> &'static str {
    let database = DATABASE
        .get_or_init(|| async {
            let container = Postgres::default()
                .start()
                .await
                .expect("start postgres container");

            let host = container.get_host().await.expect("container host");
            let port = container
                .get_host_port_ipv4(5432)
                .await
                .expect("container port");

            Database {
                url: format!("postgres://postgres:postgres@{host}:{port}/postgres"),
                _container: container,
            }
        })
        .await;

    &database.url
}

async fn migrate_once(pool: &PgPool) {
    MIGRATED.get_or_init(|| async { migrate(pool).await }).await;
}

/// A database of its own: nothing migrated, nothing shared. Also for tests that kill it.
pub async fn fresh_database() -> (PgPool, testcontainers::ContainerAsync<Postgres>) {
    let container = Postgres::default()
        .start()
        .await
        .expect("start postgres container");

    let host = container.get_host().await.expect("container host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("container port");
    let url = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    let pool = PgPool::connect(&url).await.expect("connect to postgres");

    (pool, container)
}

/// The server's own migration path, so the suite fails if it drifts from `db_migration/`.
async fn migrate(pool: &PgPool) {
    knobel_manager_service::migrations::apply(pool, "db_migration")
        .await
        .expect("apply migrations");
}

/// One serialised test case: owns the lock, starts from empty tables.
pub struct Case {
    pub pool: PgPool,
    router: Router,
    _guard: MutexGuard<'static, ()>,
}

pub async fn case() -> Case {
    let guard = LOCK.lock().await;
    let pool = PgPool::connect(database_url().await)
        .await
        .expect("connect to postgres");

    migrate_once(&pool).await;
    exec(&pool, &fixture("cleanup.sql")).await;

    let router = app(&pool);

    Case {
        pool,
        router,
        _guard: guard,
    }
}

/// The real router with the fake authenticator, for tests that bring their own database.
pub fn app(pool: &PgPool) -> Router {
    let auth: SharedAuthenticator = std::sync::Arc::new(FakeAuth);

    router(AppState {
        db: pool.clone(),
        auth,
    })
}

pub fn fixture(name: &str) -> String {
    let path = Path::new("tests/test_data").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

pub fn fixture_json(name: &str) -> Value {
    serde_json::from_str(&fixture(name)).expect("fixture is valid JSON")
}

pub async fn exec(pool: &PgPool, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(pool)
        .await
        .expect("run SQL");
}

/// One HTTP call through the router. Public for cases that build their own database.
pub async fn call(
    router: Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Response {
    let mut request = Request::builder().method(method).uri(path);

    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }

    let body = match body {
        Some(body) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(body.to_string())
        }
        None => Body::empty(),
    };

    let response = router
        .oneshot(request.body(body).expect("build request"))
        .await
        .expect("call the router");

    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("read body")
        .to_bytes();

    Response {
        status,
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

pub struct Response {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Response {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("body is not JSON ({error}): {}", self.body))
    }

    pub fn header(&self, name: header::HeaderName) -> &str {
        self.headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }
}

impl Case {
    pub async fn sql(&self, name: &str) {
        exec(&self.pool, &fixture(name)).await;
    }

    pub async fn run(&self, sql: &str) {
        exec(&self.pool, sql).await;
    }

    /// `token` is the caller's UID, or `None` for an anonymous request.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Response {
        call(self.router.clone(), method, path, token, body).await
    }

    pub async fn get(&self, path: &str, token: &str) -> Response {
        self.request(Method::GET, path, Some(token), None).await
    }

    pub async fn get_anonymous(&self, path: &str) -> Response {
        self.request(Method::GET, path, None, None).await
    }

    pub async fn post(&self, path: &str, token: &str, body: Value) -> Response {
        self.request(Method::POST, path, Some(token), Some(body))
            .await
    }

    pub async fn put(&self, path: &str, token: &str, body: Value) -> Response {
        self.request(Method::PUT, path, Some(token), Some(body))
            .await
    }

    pub async fn delete(&self, path: &str, token: &str) -> Response {
        self.request(Method::DELETE, path, Some(token), None).await
    }

    pub async fn run_get_text(&self, sql: &str) -> String {
        let value: String = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&self.pool)
            .await
            .expect("query returns a text value");

        value
    }

    pub async fn count(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&self.pool)
            .await
            .expect("query returns a count")
    }

    pub async fn game_status(&self) -> String {
        self.run_get_text("SELECT status::text FROM games WHERE id = 1")
            .await
    }

    /// Fixtures insert rows with explicit ids, which leaves the sequences behind.
    pub async fn advance_sequences(&self) {
        self.run(
            "SELECT setval('teams_id_seq', COALESCE((SELECT MAX(id) FROM teams), 0) + 1, false),
                    setval('players_id_seq', COALESCE((SELECT MAX(id) FROM players), 0) + 1, false)",
        )
        .await;
    }

    /// The rounds, tables and seats of game 1 must be untouched.
    pub async fn assert_tables_assigned(&self) {
        assert!(
            self.count(ROUNDS_OF_GAME_ONE).await > 0,
            "rounds must survive"
        );
        assert!(
            self.count(TABLES_OF_GAME_ONE).await > 0,
            "tables must survive"
        );
        assert!(
            self.count(SEATS_OF_GAME_ONE).await > 0,
            "seats must survive"
        );
    }

    /// Nothing of the assignment may survive.
    pub async fn assert_no_tables_assigned(&self) {
        assert_eq!(
            self.count(ROUNDS_OF_GAME_ONE).await,
            0,
            "no round may survive"
        );
        assert_eq!(
            self.count(TABLES_OF_GAME_ONE).await,
            0,
            "no table may survive"
        );
        assert_eq!(
            self.count(SEATS_OF_GAME_ONE).await,
            0,
            "no seat may survive"
        );
        assert_eq!(
            self.count("SELECT COUNT(*) FROM scores").await,
            0,
            "scores go with the tables they belong to"
        );
    }
}

const ROUNDS_OF_GAME_ONE: &str = "SELECT COUNT(*) FROM rounds WHERE game_id = 1";
const TABLES_OF_GAME_ONE: &str =
    "SELECT COUNT(*) FROM game_tables gt JOIN rounds r ON r.id = gt.round_id WHERE r.game_id = 1";
const SEATS_OF_GAME_ONE: &str = "SELECT COUNT(*) FROM table_players tp
    JOIN game_tables gt ON gt.id = tp.game_table_id
    JOIN rounds r ON r.id = gt.round_id WHERE r.game_id = 1";

#[derive(Debug, Clone)]
pub struct AuditRow {
    pub game_id: Option<i64>,
    pub entity: String,
    pub row_id: String,
    pub action: String,
    pub actor_sub: String,
    pub actor_email: String,
    pub old: Option<Value>,
    pub new: Option<Value>,
}

impl Case {
    pub async fn audit_rows(&self) -> Vec<AuditRow> {
        let rows = sqlx::query(
            "SELECT game_id::bigint, table_name, row_id, action, actor_sub, actor_email,
                    old_row::text, new_row::text
             FROM audit_events ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .expect("read audit_events");

        rows.iter()
            .map(|row| AuditRow {
                game_id: row.get("game_id"),
                entity: row.get("table_name"),
                row_id: row.get("row_id"),
                action: row.get("action"),
                actor_sub: row.get("actor_sub"),
                actor_email: row.get("actor_email"),
                old: row
                    .get::<Option<String>, _>("old_row")
                    .as_deref()
                    .map(json_row),
                new: row
                    .get::<Option<String>, _>("new_row")
                    .as_deref()
                    .map(json_row),
            })
            .collect()
    }

    /// Seeding runs with the triggers live, so its own audit rows must go before a test asserts.
    pub async fn reset_audit_events(&self) {
        self.run("TRUNCATE TABLE audit_events RESTART IDENTITY")
            .await;
    }

    pub async fn seed_game_with_player_and_score(&self) {
        for statement in [
            "INSERT INTO games (id, game_name, team_size, table_size, number_of_rounds, status)
             VALUES (1, 'Game 1', 4, 4, 2, 'setup')",
            "INSERT INTO game_owners (game_id, owner_sub) VALUES (1, 'sub-1')",
            "INSERT INTO teams (id, team_name, game_id) VALUES (1, 'Team 1', 1)",
            "INSERT INTO players (id, player_name, team_id) VALUES (1, 'Player 1', 1)",
            "INSERT INTO rounds (id, round_number, game_id) VALUES (1, 1, 1)",
            "INSERT INTO game_tables (id, table_number, round_id) VALUES (1, 1, 1)",
            "INSERT INTO scores (id, player_id, table_id, score) VALUES (1, 1, 1, 42)",
        ] {
            self.run(statement).await;
        }
    }

    /// The audit log of a game, newest first. `None` for any status the caller may not read.
    pub async fn audit_log(&self, game_id: i64, token: &str) -> Option<Vec<Value>> {
        let response = self.get(&format!("/games/{game_id}/audit"), token).await;

        assert_eq!(response.status, StatusCode::OK, "audit log for {token}");

        let body = response.json();

        Some(
            body["events"]
                .as_array()
                .expect("events is an array")
                .clone(),
        )
    }
}

fn json_row(raw: &str) -> Value {
    serde_json::from_str(raw).expect("jsonb column is valid JSON")
}
