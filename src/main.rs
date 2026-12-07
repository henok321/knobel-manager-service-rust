//! Process entry point: environment, migrations, server.

use std::{env, error::Error, sync::Arc, time::Duration};

use knobel_manager_service::{
    api::{AppState, auth::SharedAuthenticator, router},
    firebase::Firebase,
    migrations,
};
use sqlx::postgres::PgPoolOptions;
use tokio::{net::TcpListener, signal};
use tracing::Level;

type Failure = Box<dyn Error + Send + Sync>;

/// `ENVIRONMENT=local` switches to human-readable debug logs, everything else to JSON at info.
fn init_logging() -> Result<(), Failure> {
    let local = env::var("ENVIRONMENT").is_ok_and(|value| value == "local");
    let builder = tracing_subscriber::fmt().with_ansi(local);

    let initialized = if local {
        builder.with_max_level(Level::DEBUG).try_init()
    } else {
        builder.json().with_max_level(Level::INFO).try_init()
    };

    initialized.map_err(|error| format!("logging setup failed: {error}"))?;

    Ok(())
}

/// `env::var`'s own error is just `NotPresent`; start-up failures have to name the variable.
fn variable(name: &str) -> Result<String, Failure> {
    env::var(name).map_err(|error| format!("{name} is not set: {error}").into())
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    init_logging()?;
    tracing::info!("Initializing application");

    let auth: SharedAuthenticator = Arc::new(Firebase::new(&variable("FIREBASE_SECRET")?)?);

    let pool = PgPoolOptions::new()
        .max_connections(25)
        .min_connections(5)
        .max_lifetime(Duration::from_mins(5))
        .idle_timeout(Duration::from_mins(10))
        .connect(&variable("DATABASE_URL")?)
        .await?;

    tracing::info!("Running database migrations");
    let directory = variable("DB_MIGRATION_DIR")?;
    let applied = migrations::apply(&pool, &directory).await?;
    tracing::info!("Database migrations completed successfully ({applied} applied)");

    let state = AppState { db: pool, auth };
    let listener = TcpListener::bind("0.0.0.0:8080").await?;

    tracing::info!("Starting server on port 8080");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown_requested())
        .await?;

    Ok(())
}

async fn shutdown_requested() {
    let interrupt = async {
        if let Err(error) = signal::ctrl_c().await {
            tracing::error!(%error, "Ctrl-C handler failed");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match signal::unix::signal(signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => tracing::error!(%error, "SIGTERM handler failed"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }

    tracing::info!("Shutting down");
}
