use actix_web::error::{JsonPayloadError, PathError, QueryPayloadError};
use actix_web::{web, HttpRequest, HttpResponse, ResponseError};

use crate::common::error::AppError;
use crate::common::ApiSuccessResponse;
use crate::config::{AppState, Config};
use crate::features;

#[derive(serde::Serialize)]
struct HealthBody {
    status: &'static str,
}

pub fn configure(cfg: &mut web::ServiceConfig, config: &Config) {
    cfg.app_data(
        web::JsonConfig::default()
            .limit(config.max_json_bytes)
            .error_handler(json_error_handler),
    );
    cfg.app_data(web::QueryConfig::default().error_handler(query_error_handler));
    cfg.app_data(web::PathConfig::default().error_handler(path_error_handler));

    cfg.route("/api/v1/health", web::get().to(health));
    cfg.route("/api/v1/ready", web::get().to(ready));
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

async fn ready(state: web::Data<AppState>) -> HttpResponse {
    match sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.pool)
        .await
    {
        Ok(_) => HttpResponse::Ok().json(ApiSuccessResponse {
            success: true,
            message: "Service is ready".to_string(),
            data: Some(HealthBody { status: "ready" }),
        }),
        Err(error) => {
            tracing::error!(%error, "readiness probe failed");
            AppError::InternalError.error_response()
        }
    }
}

fn json_error_handler(err: JsonPayloadError, _req: &HttpRequest) -> actix_web::Error {
    let app_error = match &err {
        JsonPayloadError::Overflow { .. } => AppError::PayloadTooLarge,
        _ => AppError::JsonError(err.to_string()),
    };

    app_error.into()
}

fn query_error_handler(err: QueryPayloadError, _req: &HttpRequest) -> actix_web::Error {
    AppError::BadRequest(format!("invalid query parameters: {err}")).into()
}

fn path_error_handler(err: PathError, _req: &HttpRequest) -> actix_web::Error {
    AppError::BadRequest(format!("invalid path parameters: {err}")).into()
}

/// Fallback for unknown routes: always the JSON error envelope.
pub async fn not_found() -> HttpResponse {
    AppError::NotFound.error_response()
}

/// Fallback for a known path reached with an unsupported method.
pub async fn method_not_allowed() -> HttpResponse {
    AppError::MethodNotAllowed.error_response()
}
