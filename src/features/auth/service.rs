use std::sync::{Arc, OnceLock};

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::common::hashing::sha256_hex;
use crate::common::jwt::encode_access_token;
use crate::config::db::DbPool;
use crate::config::Config;
use crate::features::auth::repository::{self, NewRefreshToken, NewUser, UserEntity};
use crate::middleware::auth_guard::AuthUser;

use super::dto::{AuthResponse, LoginRequest, RefreshRequest, RegisterRequest, UserDTO};

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);

    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| AppError::InternalError)
}

pub fn verify_password(password: &str, stored_hash: &str) -> Result<(), AppError> {
    let parsed = PasswordHash::new(stored_hash).map_err(|_| AppError::InternalError)?;

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .map_err(|_| AppError::InvalidCredentials)
}

/// A valid Argon2 hash verified when the account does not exist, so login
/// latency does not reveal which email addresses are registered.
fn dummy_password_hash() -> Option<&'static str> {
    static DUMMY: OnceLock<Option<String>> = OnceLock::new();

    DUMMY
        .get_or_init(|| hash_password("dummy-password-for-timing-equalisation").ok())
        .as_deref()
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Database(database_error) => database_error.is_unique_violation(),
        _ => false,
    }
}

/// 256 bits of opaque randomness. Only its SHA-256 hash is persisted.
fn generate_refresh_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub struct AuthService {
    pool: DbPool,
    config: Arc<Config>,
}

impl AuthService {
    pub fn new(pool: DbPool, config: Arc<Config>) -> Self {
        Self { pool, config }
    }

    pub async fn register(&self, req: RegisterRequest) -> Result<AuthResponse, AppError> {
        let name = req.name.trim().to_string();
        let email = normalize_email(&req.email);

        if name.chars().count() < 3 {
            return Err(AppError::ValidationError(
                "name must be at least 3 characters".to_string(),
            ));
        }

        // Check before hashing: Argon2 is deliberately expensive, so duplicate
        // registrations must not be able to buy CPU time.
        if repository::find_by_email(&self.pool, &email)
            .await?
            .is_some()
        {
            return Err(AppError::Conflict(
                "Email is already registered".to_string(),
            ));
        }

        let now = Utc::now();
        let new_user = NewUser {
            id: Uuid::new_v4(),
            name,
            email,
            password_hash: hash_password(&req.password)?,
            created_at: now,
            updated_at: now,
        };

        let entity = repository::create_user(&self.pool, &new_user)
            .await
            .map_err(|error| {
                if is_unique_violation(&error) {
                    AppError::Conflict("Email is already registered".to_string())
                } else {
                    AppError::DatabaseError(error)
                }
            })?;

        self.issue_session(&entity).await
    }

    pub async fn login(&self, req: LoginRequest) -> Result<AuthResponse, AppError> {
        let email = normalize_email(&req.email);

        let entity = match repository::find_by_email(&self.pool, &email).await? {
            Some(entity) => entity,
            None => {
                if let Some(dummy) = dummy_password_hash() {
                    let _ = verify_password(&req.password, dummy);
                }
                return Err(AppError::InvalidCredentials);
            }
        };

        verify_password(&req.password, &entity.password_hash)?;

        self.issue_session(&entity).await
    }

    /// Exchange a refresh token for a new session, rotating the token.
    pub async fn refresh(&self, req: RefreshRequest) -> Result<AuthResponse, AppError> {
        let presented_hash = sha256_hex(req.refresh_token.as_bytes());

        let record = repository::find_refresh_token(&self.pool, &presented_hash)
            .await?
            .ok_or(AppError::InvalidJwtToken)?;

        if record.revoked_at.is_some() || record.expires_at <= Utc::now() {
            return Err(AppError::InvalidJwtToken);
        }

        let entity = repository::find_by_id(&self.pool, record.user_id)
            .await?
            .ok_or(AppError::InvalidJwtToken)?;

        let replacement = generate_refresh_token();
        let replacement_hash = sha256_hex(replacement.as_bytes());
        let now = Utc::now();

        let rotated = repository::rotate_refresh_token(
            &self.pool,
            &presented_hash,
            &NewRefreshToken {
                id: Uuid::new_v4(),
                user_id: entity.id,
                token_hash: &replacement_hash,
                expires_at: now + Duration::seconds(self.config.refresh_token_ttl_secs),
                created_at: now,
            },
        )
        .await?;

        if !rotated {
            return Err(AppError::InvalidJwtToken);
        }

        let token = encode_access_token(
            self.config.jwt_secret_bytes(),
            &entity.id,
            &entity.role,
            self.config.access_token_ttl_secs,
        )?;

        Ok(AuthResponse {
            token,
            refresh_token: replacement,
            expires_in: self.config.access_token_ttl_secs,
            user: (&entity).into(),
        })
    }

    /// Revoke a refresh token. Idempotent and free of account oracles.
    pub async fn logout(&self, req: RefreshRequest) -> Result<(), AppError> {
        let token_hash = sha256_hex(req.refresh_token.as_bytes());
        repository::revoke_refresh_token(&self.pool, &token_hash, Utc::now()).await?;

        Ok(())
    }

    pub async fn validate_user(&self, auth_user: &AuthUser) -> Result<UserDTO, AppError> {
        let entity = repository::find_by_id(&self.pool, auth_user.sub)
            .await?
            .ok_or(AppError::AuthenticationRequired)?;

        Ok((&entity).into())
    }

    async fn issue_session(&self, entity: &UserEntity) -> Result<AuthResponse, AppError> {
        let token = encode_access_token(
            self.config.jwt_secret_bytes(),
            &entity.id,
            &entity.role,
            self.config.access_token_ttl_secs,
        )?;

        let refresh_token = generate_refresh_token();
        let refresh_hash = sha256_hex(refresh_token.as_bytes());
        let now = Utc::now();

        repository::insert_refresh_token(
            &self.pool,
            &NewRefreshToken {
                id: Uuid::new_v4(),
                user_id: entity.id,
                token_hash: &refresh_hash,
                expires_at: now + Duration::seconds(self.config.refresh_token_ttl_secs),
                created_at: now,
            },
        )
        .await?;

        Ok(AuthResponse {
            token,
            refresh_token,
            expires_in: self.config.access_token_ttl_secs,
            user: entity.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_is_argon2id_phc_string() {
        let hash = hash_password("TestPassword123").expect("hashing should succeed");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("TestPassword123", &hash).is_ok());
        assert!(matches!(
            verify_password("wrong-password", &hash),
            Err(AppError::InvalidCredentials)
        ));
    }

    #[test]
    fn email_normalization_is_case_and_whitespace_insensitive() {
        assert_eq!(normalize_email("  Ada@Example.COM "), "ada@example.com");
    }

    #[test]
    fn refresh_tokens_are_long_random_and_not_reused() {
        let first = generate_refresh_token();
        let second = generate_refresh_token();

        assert_eq!(first.len(), 64);
        assert_ne!(first, second);
        assert_eq!(sha256_hex(first.as_bytes()).len(), 64);
    }
}
