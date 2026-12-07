//! Who is calling. Production verifies Firebase JWTs; tests plug in a fake.

use std::{future::Future, pin::Pin, sync::Arc};

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};

use super::{AppState, error::ApiError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub sub: String,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    InvalidToken,
    NotFound,
    Unavailable,
}

pub type AuthFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Boxed futures instead of `async fn`: the state holds this as `Arc<dyn Authenticator>`,
/// and a trait with native async methods is not dyn-compatible.
pub trait Authenticator: Send + Sync + std::fmt::Debug {
    fn verify_token<'a>(&'a self, token: &'a str) -> AuthFuture<'a, Result<User, AuthError>>;

    fn user_by_email<'a>(&'a self, email: &'a str) -> AuthFuture<'a, Result<User, AuthError>>;

    /// Owner emails are decoration: a lookup failure drops the field, never the response.
    fn email_by_uid<'a>(
        &'a self,
        uid: &'a str,
    ) -> AuthFuture<'a, Result<Option<String>, AuthError>>;
}

pub type SharedAuthenticator = Arc<dyn Authenticator>;

/// The authenticated caller of the current request.
#[derive(Debug, Clone)]
pub struct Auth(pub User);

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let bearer = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());

        let Some(token) = bearer.and_then(|value| value.strip_prefix("Bearer ")) else {
            return Err(ApiError::Unauthorized);
        };

        Ok(Self(state.auth.verify_token(token).await?))
    }
}
