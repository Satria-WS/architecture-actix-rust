use actix_web::error::JsonPayloadError;
use actix_web::{web, HttpRequest, HttpResponse, ResponseError};

use crate::common::error::AppError;
use crate::common::ApiSuccessResponse;
use crate::features;

#[derive(serde::Serialize)]
struct HealthBody {
    status: &'static str,
}

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.app_data(web::JsonConfig::default().error_handler(json_error_handler));
    cfg.route("/api/v1/health", web::get().to(health));
    cfg.configure(features::configure);
    cfg.default_service(web::to(not_found));
}

async fn health() -> HttpResponse {
    HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Service is healthy".to_string(),
        data: Some(HealthBody { status: "ok" }),
    })
}

fn json_error_handler(err: JsonPayloadError, _req: &HttpRequest) -> actix_web::Error {
    let app_error = match &err {
        JsonPayloadError::Overflow { .. } => AppError::PayloadTooLarge,
        _ => AppError::JsonError(err.to_string()),
    };
    app_error.into()
}

async fn not_found() -> HttpResponse {
    AppError::NotFound.error_response()
}
