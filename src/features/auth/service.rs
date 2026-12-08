use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::Utc;
use jsonwebtoken::{encode, EncodingKey, Header};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::common::jwt::{jwt_secret, Claims, TOKEN_TTL_SECS};
use crate::config::db::DbPool;
use crate::features::auth::repository::{self, NewUser};
use crate::middleware::auth_guard::AuthUser;

use super::dto::{AuthResponse, LoginRequest, RegisterRequest, UserDTO};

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
        .map_err(|_| AppError::BadRequest("Invalid credentials".to_string()))
}

pub fn generate_token(user_id: &Uuid, role: &str) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        iat: now as usize,
        exp: (now + TOKEN_TTL_SECS) as usize,
        role: role.to_string(),
    };
    let secret = jwt_secret().map_err(|_| AppError::InternalError)?;

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(&secret),
    )
    .map_err(|_| AppError::InternalError)
}

pub struct AuthService {
    pool: DbPool,
}

impl AuthService {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    pub async fn register(&self, req: RegisterRequest) -> Result<AuthResponse, AppError> {
        let name = req.name.trim().to_string();
        let email = req.email.trim().to_string();

        if name.is_empty() || email.is_empty() {
            return Err(AppError::ValidationError(
                "Name and email are required".to_string(),
            ));
        }

        let user_id = Uuid::new_v4();
        let now = Utc::now();
        let password_hash = hash_password(&req.password)?;
        if repository::find_by_email(&self.pool, &email)
            .await?
            .is_some()
        {
            return Err(AppError::Conflict(
                "Email is already registered".to_string(),
            ));
        }

        let new_user = NewUser {
            id: user_id,
            name,
            email,
            password_hash,
            created_at: now,
            updated_at: now,
        };

        let entity = repository::create_user(&self.pool, &new_user).await?;
        let token = generate_token(&entity.id, &entity.role)?;

        Ok(AuthResponse {
            token,
            id_token: Some(entity.id.to_string()),
            user: entity.into(),
        })
    }

    pub async fn login(&self, req: LoginRequest) -> Result<AuthResponse, AppError> {
        let email = req.email.trim().to_string();

        if email.is_empty() {
            return Err(AppError::ValidationError("Email is required".to_string()));
        }

        let entity = repository::find_by_email(&self.pool, &email)
            .await?
            .ok_or_else(|| AppError::BadRequest("Invalid credentials".to_string()))?;

        verify_password(req.password.trim(), &entity.password_hash)?;

        let token = generate_token(&entity.id, &entity.role)?;

        Ok(AuthResponse {
            token,
            id_token: Some(entity.id.to_string()),
            user: entity.into(),
        })
    }

    pub async fn validate_user(&self, auth_user: &AuthUser) -> Result<UserDTO, AppError> {
        let id = Uuid::parse_str(&auth_user.sub)?;

        let entity = repository::find_by_id(&self.pool, id)
            .await?
            .ok_or(AppError::NotFound)?;

        Ok(entity.into())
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
        assert!(verify_password("wrong-password", &hash).is_err());
    }

    #[test]
    fn jwt_token_starts_with_eyj() {
        std::env::set_var(
            "JWT_SECRET",
            "unit-test-secret-that-is-at-least-32-characters",
        );
        let id = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").expect("valid uuid");
        let token = generate_token(&id, "user").expect("token");
        assert!(token.starts_with("eyJ"));
    }
}
