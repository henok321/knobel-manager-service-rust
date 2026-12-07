//! The audit log: actor context and the read path.

use sqlx::{PgConnection, Row};

use crate::api::{
    auth::User,
    dto::{self, AuditAction},
};

/// The audit trigger reads these settings; `true` keeps them transaction-local so the actor of one
/// request cannot leak into the next one through a pooled connection.
pub async fn set_actor(conn: &mut PgConnection, user: &User) -> Result<(), sqlx::Error> {
    sqlx::query(
        "SELECT set_config('app.actor_sub', $1, true), set_config('app.actor_email', $2, true)",
    )
    .bind(&user.sub)
    .bind(user.email.as_deref().unwrap_or_default())
    .execute(conn)
    .await
    .map(|_| ())
}

pub async fn audit_events(
    conn: &mut PgConnection,
    game_id: i64,
) -> Result<Vec<dto::AuditEvent>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, table_name, row_id, action, actor_sub, actor_email,
                old_row::text AS old_row, new_row::text AS new_row,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
                    AS created_at
         FROM audit_events WHERE game_id = $1 ORDER BY id DESC",
    )
    .bind(game_id)
    .fetch_all(conn)
    .await?;

    rows.iter()
        .map(|row| {
            let old: Option<String> = row.try_get("old_row")?;
            let new: Option<String> = row.try_get("new_row")?;
            let action: String = row.try_get("action")?;

            Ok(dto::AuditEvent {
                id: row.try_get("id")?,
                entity: row.try_get("table_name")?,
                entity_id: row.try_get("row_id")?,
                action: match action.as_str() {
                    "update" => AuditAction::Update,
                    "delete" => AuditAction::Delete,
                    _ => AuditAction::Insert,
                },
                actor_sub: row.try_get("actor_sub")?,
                actor_email: row.try_get("actor_email")?,
                created_at: row.try_get("created_at")?,
                old: old
                    .map(|raw| serde_json::from_str(&raw))
                    .transpose()
                    .ok()
                    .flatten(),
                new: new
                    .map(|raw| serde_json::from_str(&raw))
                    .transpose()
                    .ok()
                    .flatten(),
            })
        })
        .collect()
}

/// Whether the caller was an owner when the game was deleted: the latest `game_owners` event for
/// that sub must not be a removal.
pub async fn was_owner(
    conn: &mut PgConnection,
    game_id: i64,
    sub: &str,
) -> Result<bool, sqlx::Error> {
    let row = sqlx::query(
        "SELECT action FROM audit_events
         WHERE game_id = $1 AND table_name = 'game_owners' AND row_id = $2
         ORDER BY id DESC LIMIT 1",
    )
    .bind(game_id)
    .bind(sub)
    .fetch_optional(conn)
    .await?;

    Ok(row.is_some_and(|row| {
        row.try_get::<String, _>("action")
            .is_ok_and(|action| action != "delete")
    }))
}
