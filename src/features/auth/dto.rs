use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

use crate::features::auth::repository::UserEntity;

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    #[serde(skip_serializing)]
    pub id_token: Option<String>,
    pub user: UserDTO,
}

#[derive(Debug, Serialize)]
pub struct UserDTO {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
}

impl From<UserEntity> for UserDTO {
    fn from(entity: UserEntity) -> Self {
        UserDTO {
            id: entity.id,
            email: entity.email,
            name: entity.name,
            role: entity.role,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(length(min = 3))]
    pub name: String,

    #[validate(email)]
    pub email: String,

    #[validate(length(min = 8))]
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(email)]
    pub email: String,

    #[validate(length(min = 8))]
    pub password: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_request_validation() {
        let invalid_req = RegisterRequest {
            name: String::from("ab"),
            email: String::from("invalid-email"),
            password: String::from("weakpassword"),
        };
        assert!(invalid_req.validate().is_err());
    }

    #[test]
    fn test_login_request_validation() {
        let invalid_req = LoginRequest {
            email: String::from("invalid"),
            password: String::from("short"),
        };
        assert!(invalid_req.validate().is_err());
    }
}
