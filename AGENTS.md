# AGENTS.md

Rust port of `knobel-manager-service` (the Go service in `../knobel-manager-service`): Knobeln/Schocken
tournaments over a REST API. `openapi/openapi.yaml` is the interface; the Go integration tests are the
contract and live on in `tests/contract/`. When the two disagree, the spec wins, the Go code decides.

## Commands

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked                  # needs a running Docker daemon (testcontainers)
cargo deny --all-features check
docker build --platform linux/amd64 -t app .
```

`cargo test --locked` starts one shared Postgres container per test binary. A single case:
`cargo test --locked -p knobel-manager-service --test contract <name>`.

Run locally:

```sh
ENVIRONMENT=local DATABASE_URL=postgres://... FIREBASE_SECRET=<base64 service account> \
  DB_MIGRATION_DIR=db_migration cargo run
```

## Layout

- `src/api/` — HTTP only: `mod.rs` (router, CORS, security headers, request log), `handlers.rs`
  (one per operation), `dto.rs` (JSON shapes), `error.rs` (status + body mapping), `auth.rs`
  (`Authenticator` trait and the `Auth` extractor), `json.rs` (the 400-on-malformed-body extractor).
- `src/service/` — business rules and authorization, one module per aggregate. Handlers translate
  HTTP, repositories only touch SQL.
- `src/db/` — free functions over `&mut PgConnection`, no repository structs.
- `src/model.rs` — storage shapes and `From` conversions to/from `api::dto`.
- `src/setup.rs` — the table-assignment algorithm (pure, unit-tested).
- `src/migrations.rs` — applies `db_migration/` and records versions in goose's own table, so either
  service can take the database over.
- `src/firebase.rs` — production `Authenticator` over the service account JSON in `FIREBASE_SECRET`.
- `db_migration/`, `openapi/`, `tests/test_data/` — taken over from the Go service unchanged.

## Gates

1. Clippy is the contract. `Cargo.toml [workspace.lints]` denies `all`, `pedantic`, `nursery`,
   `cargo`, Cargo's own lints (an unused dependency fails the build) plus panic, silent-failure and
   lifetime tripwires. Fix the code; never relax a lint, a threshold or a CLI flag.
2. A suppression is `#[expect(clippy::lint, reason = "...")]` at the narrowest item. `#[allow]` does
   not compile.
3. `unsafe` is forbidden, `unwrap()` is denied outside tests.
4. Every touched `.rs` file stays at or below 500 lines. CI enforces this.
5. "Done" requires passing gate output from the current turn.

## Invariants (each one prevented a real bug in the Go service)

- Every mutation of a game or its children takes the game row lock (`SELECT … FOR UPDATE`) and checks
  ownership **after** the lock.
- The locked game carries only `Owners`; `Teams` and `Rounds` are empty, which looks exactly like
  "none". Never infer counts from the loaded associations — query them.
- Team and player writes run through the setup guard: 409 unless the game is `setup` with no rounds
  assigned. The row lock is what keeps a concurrent team insert out of an already-assigned game.
- Lifecycle: `setup → in_progress → completed`, plus `in_progress → setup` only while no score
  exists. Everything else is 409; unknown enum values are 400.
- Scores are writable only while the game is `in_progress`. `teamSize`, `tableSize` and
  `numberOfRounds` freeze once tables are assigned; renaming stays allowed in every status.
- Round status is derived, never stored.
- Team/player create and rename are separate SQL statements: a full-row update would cascade.
- Nothing happens implicitly: the way back is `DELETE /setup → change teams → POST /setup`.
- Audit rows come from Postgres triggers, one event per user action; the actor is set per request and
  cascade deletes are ordered so the deletion is still attributed. The read path is
  `handler → service → db/audit.rs`.
- Error statuses and messages are pinned by `tests/contract/`; the message is part of the API.

## Deviations from the Go service

- No Prometheus endpoint on `:9090`; the deployment scrapes the Go one.
- Request logs carry method, path and status; there is no per-request ID in the log context.
- Malformed JSON bodies answer with axum's message inside the usual `{"error": …}` envelope instead of
  the Go wording.
- Migrations are applied by `src/migrations.rs`, not goose (Go-only) and not `sqlx::migrate!` or
  `refinery`: those keep their own history table and would re-run everything on a Go-migrated
  database. Only Up files are supported.

## Conventions

- Comments: only a non-obvious *why*, one line. Never narrate the change.
- New error: variant with its status in `src/api/error.rs`, and a message that matches the Go service.
- No interfaces: concrete types, free functions, `dyn` only where the state needs it (`Authenticator`).
- Conventional Commits. The working tree is not committed per change; the user decides.
