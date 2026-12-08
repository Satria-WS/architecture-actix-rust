use actix_web::{http::StatusCode, HttpResponse};
use thiserror::Error;

use super::api_response::ApiErrorResponse;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Database query failed")]
    DatabaseError(#[from] sqlx::Error),

    #[error("JSON parse error: {0}")]
    JsonError(String),

    #[error("Validation failed: {0}")]
    ValidationError(String),

    #[error("Authentication required for this endpoint")]
    AuthenticationRequired,

    #[error("Invalid JWT token")]
    InvalidJwtToken,

    #[error("Resource not found")]
    NotFound,

    #[error("Internal server error")]
    InternalError,

    #[error("Request payload too large")]
    PayloadTooLarge,

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Resource conflict: {0}")]
    Conflict(String),

    #[error("Insufficient permissions")]
    Forbidden,

    #[error("Too many requests")]
    TooManyRequests,

    #[error("Invalid UUID: {0}")]
    InvalidUuid(#[from] uuid::Error),
}

impl actix_web::ResponseError for AppError {
    fn status_code(&self) -> StatusCode {
        match self {
            AppError::DatabaseError(_) | AppError::InternalError => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::TooManyRequests => StatusCode::TOO_MANY_REQUESTS,
            AppError::JsonError(_)
            | AppError::ValidationError(_)
            | AppError::BadRequest(_)
            | AppError::InvalidUuid(_) => StatusCode::BAD_REQUEST,
            AppError::AuthenticationRequired | AppError::InvalidJwtToken => {
                StatusCode::UNAUTHORIZED
            }
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let errors = match self {
            AppError::JsonError(detail)
            | AppError::ValidationError(detail)
            | AppError::BadRequest(detail) => Some(serde_json::Value::String(detail.clone())),
            _ => None,
        };

        HttpResponse::build(self.status_code()).json(ApiErrorResponse {
            success: false,
            message: self.to_string(),
            errors,
        })
    }
}
