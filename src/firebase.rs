//! Production [`Authenticator`]: Firebase Authentication through the service account JSON the
//! deployment passes as `FIREBASE_SECRET`.

use std::{error::Error, fmt};

use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use firebase_admin::{
    auth::{AuthClient, AuthError as FirebaseError, error::TokenVerificationError},
    core::ServiceAccountKey,
};

use crate::api::auth::{AuthError, AuthFuture, Authenticator, User};

pub struct Firebase {
    client: AuthClient,
}

/// Hand-written so the service account key cannot end up in a log line.
impl fmt::Debug for Firebase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Firebase")
    }
}

impl Firebase {
    /// `secret` is the base64 of the service account JSON. Line breaks and padding are stripped
    /// first: the deployment stores it as a copy-pasted, wrapped string.
    pub fn new(secret: &str) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let encoded: String = secret
            .chars()
            .filter(|char| !matches!(char, '=' | '\n' | '\r'))
            .collect();
        if encoded.is_empty() {
            return Err("FIREBASE_SECRET is undefined or empty".into());
        }

        let json = String::from_utf8(STANDARD_NO_PAD.decode(encoded)?)?;

        let key = ServiceAccountKey::from_json(&json)?;
        let client = AuthClient::builder(key.project_id.clone())
            .service_account_key(key)
            .build()?;

        Ok(Self { client })
    }
}

impl Authenticator for Firebase {
    fn verify_token<'a>(&'a self, token: &'a str) -> AuthFuture<'a, Result<User, AuthError>> {
        Box::pin(async move {
            let claims = self
                .client
                .verify_id_token(token)
                .await
                .map_err(|error| token_error(&error))?;

            Ok(User {
                sub: claims.sub,
                email: claims.email,
            })
        })
    }

    fn user_by_email<'a>(&'a self, email: &'a str) -> AuthFuture<'a, Result<User, AuthError>> {
        Box::pin(async move {
            let user = self
                .client
                .get_user_by_email(email)
                .await
                .map_err(|error| user_error(&error))?;

            Ok(User {
                sub: user.uid,
                email: user.email,
            })
        })
    }

    fn email_by_uid<'a>(
        &'a self,
        uid: &'a str,
    ) -> AuthFuture<'a, Result<Option<String>, AuthError>> {
        Box::pin(async move {
            Ok(self
                .client
                .get_user(uid)
                .await
                .map_err(|error| user_error(&error))?
                .email)
        })
    }
}

/// A rejected token is the caller's problem; a key fetch or network failure is ours, and readiness
/// has to see that difference.
const fn token_error(error: &FirebaseError) -> AuthError {
    match error {
        FirebaseError::TokenVerification(TokenVerificationError::Jwks(_))
        | FirebaseError::Http(_) => AuthError::Unavailable,
        _ => AuthError::InvalidToken,
    }
}

const fn user_error(error: &FirebaseError) -> AuthError {
    match error {
        FirebaseError::UserNotFound => AuthError::NotFound,
        _ => AuthError::Unavailable,
    }
}
