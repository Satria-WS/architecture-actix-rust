use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

use crate::config::env::MAX_PASSWORD_LEN;
use crate::features::auth::repository::UserEntity;

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub refresh_token: String,
    /// Access-token lifetime in seconds, so clients can refresh ahead of expiry.
    pub expires_in: i64,
    pub user: UserDTO,
}

#[derive(Debug, Serialize)]
pub struct UserDTO {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
}

impl From<&UserEntity> for UserDTO {
    fn from(entity: &UserEntity) -> Self {
        UserDTO {
            id: entity.id,
            email: entity.email.clone(),
            name: entity.name.clone(),
            role: entity.role.clone(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(length(min = 3, max = 100, message = "name must be 3-100 characters"))]
    pub name: String,

    #[validate(email(message = "email must be a valid address"))]
    #[validate(length(max = 254, message = "email must be at most 254 characters"))]
    pub email: String,

    #[validate(length(
        min = 8,
        max = MAX_PASSWORD_LEN,
        message = "password must be 8-128 characters"
    ))]
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(email(message = "email must be a valid address"))]
    pub email: String,

    // Deliberately permissive: a wrong password must be a 401, not a 400 that
    // leaks the password policy.
    #[validate(length(min = 1, max = MAX_PASSWORD_LEN))]
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct RefreshRequest {
    #[validate(length(min = 1, max = 256, message = "refresh_token is required"))]
    pub refresh_token: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_rejects_short_fields_and_bad_email() {
        let invalid = RegisterRequest {
            name: "ab".to_string(),
            email: "invalid-email".to_string(),
            password: "short".to_string(),
        };
        assert!(invalid.validate().is_err());

        let valid = RegisterRequest {
            name: "Ada Lovelace".to_string(),
            email: "ada@example.com".to_string(),
            password: "TestPassword123".to_string(),
        };
        assert!(valid.validate().is_ok());
    }

    #[test]
    fn register_rejects_overlong_passwords() {
        let too_long = RegisterRequest {
            name: "Ada Lovelace".to_string(),
            email: "ada@example.com".to_string(),
            password: "a".repeat(MAX_PASSWORD_LEN as usize + 1),
        };
        assert!(too_long.validate().is_err());
    }

    #[test]
    fn login_does_not_enforce_the_password_policy() {
        let short = LoginRequest {
            email: "ada@example.com".to_string(),
            password: "x".to_string(),
        };
        assert!(short.validate().is_ok());
    }
}
