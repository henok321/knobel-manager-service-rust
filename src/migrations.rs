//! Migrations: `db_migration/` stays the directory the Go service ships, so the applied versions are
//! recorded in goose's own table and either service can take over the database.

use std::{error::Error, ffi::OsStr, fs, path::Path};

use sqlx::{AssertSqlSafe, PgPool};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

const GOOSE_TABLE: &str = "CREATE TABLE IF NOT EXISTS goose_db_version (
        id serial PRIMARY KEY,
        version_id bigint NOT NULL,
        is_applied boolean NOT NULL,
        tstamp timestamp NOT NULL DEFAULT NOW()
    )";

/// Applies every `NNNN_*.sql` in `dir` goose has not recorded yet, one transaction per file.
/// Returns how many ran.
pub async fn apply(pool: &PgPool, dir: impl AsRef<Path>) -> Result<usize> {
    sqlx::raw_sql(GOOSE_TABLE).execute(pool).await?;

    // goose writes version 0 once when it creates the table.
    sqlx::query(
        "INSERT INTO goose_db_version (version_id, is_applied)
         SELECT 0, true WHERE NOT EXISTS (SELECT 1 FROM goose_db_version)",
    )
    .execute(pool)
    .await?;

    let applied: Vec<i64> =
        sqlx::query_scalar("SELECT version_id FROM goose_db_version WHERE is_applied")
            .fetch_all(pool)
            .await?;

    let pending = pending(dir.as_ref(), &applied)?;

    for (version, sql) in &pending {
        let mut tx = pool.begin().await?;

        // The whole file in one statement: dollar-quoted trigger bodies stay intact.
        sqlx::raw_sql(AssertSqlSafe(sql.as_str()))
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO goose_db_version (version_id, is_applied) VALUES ($1, true)")
            .bind(version)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
    }

    Ok(pending.len())
}

fn pending(dir: &Path, applied: &[i64]) -> Result<Vec<(i64, String)>> {
    let mut paths: Vec<_> = fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension() == Some(OsStr::new("sql")))
        .collect();
    paths.sort();

    let mut migrations = Vec::new();

    for path in paths {
        let version = version_of(&path)?;

        if applied.contains(&version) {
            continue;
        }

        let sql = fs::read_to_string(&path)?;
        let sql = sql
            .lines()
            .filter(|line| !line.trim_start().starts_with("-- +goose"))
            .collect::<Vec<_>>()
            .join("\n");

        migrations.push((version, sql));
    }

    Ok(migrations)
}

fn version_of(path: &Path) -> Result<i64> {
    let name = path.file_name().map_or_default(OsStr::to_string_lossy);

    Ok(name.split('_').next().unwrap_or_default().parse()?)
}
