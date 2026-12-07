# knobel-manager-service

Rust port of the Go service of the same name: REST API for Knobeln/Schocken tournaments. Games own
teams, players, rounds and scores; the API also logs every change to an audit trail.

The interface is `openapi/openapi.yaml` (served at `/openapi.yaml`, Swagger UI at `/docs`). The Go
implementation in `../knobel-manager-service` is the reference for behavior; its integration tests
were ported to `tests/contract/` and are the contract.

## Requirements

- Newest stable Rust (`rust-toolchain.toml` tracks `stable`)
- PostgreSQL; the service creates and migrates its own schema on start
- A Firebase service account for authentication

## Configuration

| Variable           | Meaning                                                             |
|--------------------|---------------------------------------------------------------------|
| `ENVIRONMENT`      | `local` → text logs at debug; anything else → JSON logs at info      |
| `DATABASE_URL`     | Postgres URL, e.g. `postgres://knobel:knobel@localhost:5432/knobel` |
| `FIREBASE_SECRET`  | Base64 of the Firebase service account JSON (padding/line breaks ok) |
| `DB_MIGRATION_DIR` | Directory with the `NNNN_*.sql` migrations                          |

## Run

```sh
export ENVIRONMENT=local
export DATABASE_URL=postgres://knobel:knobel@localhost:5432/knobel
export FIREBASE_SECRET="$(base64 < service-account.json | tr -d '\n')"
export DB_MIGRATION_DIR=db_migration

cargo run
```

The service listens on `:8080`, exposes `/health/live` and `/health/ready`, and shuts down on
SIGINT/SIGTERM. Every request needs `Authorization: Bearer <firebase id token>` except the two health
probes and the two documents.

## Test

```sh
cargo test --workspace --locked
```

The contract suite starts a Postgres container (Docker required), applies `db_migration/` through the
server's own migration code and drives the real router — only Firebase is faked. Fixtures come from
`tests/test_data/`, the same files the Go service uses.

## Build and check

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo deny --all-features check
docker build --platform linux/amd64 -t knobel-manager-service .
```

The image is a static musl binary on `gcr.io/distroless/static-debian12`, running as uid 65532 with
`db_migration/` baked in.

## Migrations

`db_migration/` is Up-only and unchanged from the Go service. `src/migrations.rs` applies pending
files in version order and records them in `goose_db_version`, so a database can move between the Go
and the Rust service without re-running anything.

No migration crate is used on purpose: goose is Go-only, and `sqlx::migrate!`, `refinery` and
`sea-orm-migration` each keep their own history table, which would re-apply every migration on a
database the Go service already migrates — and fail on the first `CREATE TYPE`.

## Differences from the Go service

- No Prometheus `/metrics` endpoint; request logs have no request ID.
- Malformed JSON bodies answer with axum's message inside the usual `{"error": …}` envelope.

Details and the full set of invariants are in `AGENTS.md`.
