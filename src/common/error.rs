use std::error::Error as StdError;

use actix_web::http::{header, StatusCode};
use actix_web::HttpResponse;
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

    #[error("Invalid or expired credentials")]
    InvalidJwtToken,

    #[error("Invalid credentials")]
    InvalidCredentials,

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
    TooManyRequests { retry_after_secs: u64 },

    #[error("Method not allowed for this resource")]
    MethodNotAllowed,

    #[error("Invalid identifier format")]
    InvalidUuid(#[from] uuid::Error),
}

impl AppError {
    fn is_authentication_failure(&self) -> bool {
        matches!(
            self,
            AppError::AuthenticationRequired
                | AppError::InvalidJwtToken
                | AppError::InvalidCredentials
        )
    }

    fn is_server_error(&self) -> bool {
        matches!(self, AppError::DatabaseError(_) | AppError::InternalError)
    }
}

impl actix_web::ResponseError for AppError {
    fn status_code(&self) -> StatusCode {
        match self {
            AppError::DatabaseError(_) | AppError::InternalError => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::TooManyRequests { .. } => StatusCode::TOO_MANY_REQUESTS,
            AppError::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            AppError::JsonError(_)
            | AppError::ValidationError(_)
            | AppError::BadRequest(_)
            | AppError::InvalidUuid(_) => StatusCode::BAD_REQUEST,
            AppError::AuthenticationRequired
            | AppError::InvalidJwtToken
            | AppError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        }
    }

    fn error_response(&self) -> HttpResponse {
        if self.is_server_error() {
            // Log the underlying cause: the client-visible message never does.
            let source = self.source().map(ToString::to_string);
            tracing::error!(
                status = %self.status_code(),
                error = %self,
                source = source.as_deref().unwrap_or("none"),
                "request failed"
            );
        }

        let mut response = HttpResponse::build(self.status_code());

        if self.is_authentication_failure() {
            response.insert_header((header::WWW_AUTHENTICATE, "Bearer"));
        }

        if let AppError::TooManyRequests { retry_after_secs } = self {
            response.insert_header((header::RETRY_AFTER, retry_after_secs.to_string()));
        }

        let errors = match self {
            AppError::JsonError(detail)
            | AppError::ValidationError(detail)
            | AppError::BadRequest(detail) => Some(serde_json::Value::String(detail.clone())),
            _ => None,
        };

        response.json(ApiErrorResponse {
            success: false,
            message: self.to_string(),
            errors,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::ResponseError;

    #[test]
    fn authentication_failures_are_401_and_advertise_bearer() {
        for error in [
            AppError::AuthenticationRequired,
            AppError::InvalidJwtToken,
            AppError::InvalidCredentials,
        ] {
            assert_eq!(error.status_code(), StatusCode::UNAUTHORIZED);
            assert_eq!(
                error
                    .error_response()
                    .headers()
                    .get(header::WWW_AUTHENTICATE)
                    .and_then(|value| value.to_str().ok()),
                Some("Bearer")
            );
        }
    }

    #[test]
    fn rate_limit_errors_advertise_retry_after() {
        let error = AppError::TooManyRequests {
            retry_after_secs: 42,
        };
        assert_eq!(error.status_code(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            error
                .error_response()
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok()),
            Some("42")
        );
    }

    #[test]
    fn invalid_uuid_does_not_leak_parser_internals() {
        let error: AppError = uuid::Uuid::parse_str("nope")
            .expect_err("invalid uuid")
            .into();
        assert_eq!(error.to_string(), "Invalid identifier format");
        assert_eq!(error.status_code(), StatusCode::BAD_REQUEST);
    }
}
