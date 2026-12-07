# syntax=docker/dockerfile:1
# Static musl binary on distroless: the final image has no shell, no package manager.
FROM rust:1-trixie AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends musl-tools \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-unknown-linux-musl
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/root/.cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --target x86_64-unknown-linux-musl \
 && cp target/x86_64-unknown-linux-musl/release/knobel-manager-service /app

FROM gcr.io/distroless/static-debian12
COPY --from=build /app /app
# The server applies these itself when it starts (DB_MIGRATION_DIR).
COPY --from=build /src/db_migration /db_migration
ENV DB_MIGRATION_DIR=/db_migration
USER 65532:65532
ENTRYPOINT ["/app"]
