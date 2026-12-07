//! Audit log: owners of a live game, former owners of a deleted one.

use sqlx::PgPool;

use crate::{
    api::{auth::User, dto, error::ApiError},
    db,
};

use super::Result;

pub async fn audit_log(pool: &PgPool, game_id: i64, user: &User) -> Result<Vec<dto::AuditEvent>> {
    let mut conn = pool.acquire().await?;

    if db::game_exists(&mut conn, game_id).await? {
        if !db::is_owner(&mut conn, game_id, &user.sub).await?
            && !db::is_super_admin(&mut conn, &user.sub).await?
        {
            return Err(ApiError::NotOwner);
        }
    } else if !db::was_owner(&mut conn, game_id, &user.sub).await? {
        return Err(ApiError::GameNotFound);
    }

    Ok(db::audit_events(&mut conn, game_id).await?)
}
