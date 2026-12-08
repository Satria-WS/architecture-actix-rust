use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct ApiErrorResponse {
    pub success: bool,
    pub message: String,
    pub errors: Option<Value>,
}

impl Default for ApiErrorResponse {
    fn default() -> Self {
        Self {
            success: false,
            message: "Error".to_string(),
            errors: None,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ApiSuccessResponse<T> {
    pub success: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
}

impl<T> Default for ApiSuccessResponse<T> {
    fn default() -> Self {
        Self {
            success: true,
            message: "OK".to_string(),
            data: None,
        }
    }
}

#[allow(dead_code)]
pub fn create_error_response(message: &str) -> ApiErrorResponse {
    ApiErrorResponse {
        success: false,
        message: message.to_string(),
        errors: None,
    }
}

#[allow(dead_code)]
pub fn create_success_response<T>(
    message: impl Into<String>,
    data: Option<T>,
) -> ApiSuccessResponse<T> {
    ApiSuccessResponse {
        success: true,
        message: message.into(),
        data,
    }
}
