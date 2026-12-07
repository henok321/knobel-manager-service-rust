//! Readiness: the database answers and the token endpoint is reachable.

use std::collections::BTreeMap;

use sqlx::PgPool;

use crate::api::{
    auth::{AuthError, Authenticator},
    dto::{self, HealthCheck, HealthStatus},
};

pub async fn readiness(
    pool: &PgPool,
    auth: &dyn Authenticator,
) -> dto::HealthCheckDetailedResponse {
    let mut checks = BTreeMap::new();

    checks.insert(
        "database".to_owned(),
        match sqlx::query("SELECT 1").execute(pool).await {
            Ok(_) => check(HealthStatus::Pass, None),
            Err(error) => check(
                HealthStatus::Fail,
                Some(format!("database ping failed: {error}")),
            ),
        },
    );

    // Any answer but a timeout means the token endpoint is reachable.
    checks.insert(
        "firebase".to_owned(),
        match auth.verify_token("health-check-invalid-token").await {
            Err(AuthError::Unavailable) => check(
                HealthStatus::Fail,
                Some("firebase jwt validation endpoint timeout".to_owned()),
            ),
            _ => check(HealthStatus::Pass, None),
        },
    );

    let status = if checks
        .values()
        .all(|check| check.status == HealthStatus::Pass)
    {
        HealthStatus::Pass
    } else {
        HealthStatus::Fail
    };

    dto::HealthCheckDetailedResponse { status, checks }
}

const fn check(status: HealthStatus, message: Option<String>) -> HealthCheck {
    HealthCheck { status, message }
}
