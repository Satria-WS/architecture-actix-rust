use actix_web::{web, HttpResponse};
use validator::Validate;

use crate::common::error::AppError;
use crate::common::ApiSuccessResponse;
use crate::config::db::DbPool;
use crate::middleware::auth_guard::AuthUser;
use crate::middleware::rate_limit::RateLimitGuard;

use super::dto::{LoginRequest, RegisterRequest};
use super::service::AuthService;

pub async fn register(
    pool: web::Data<DbPool>,
    _rate_limit: RateLimitGuard,
    payload: web::Json<RegisterRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;

    let service = AuthService::new(pool.get_ref().clone());
    let response = service.register(payload.into_inner()).await?;

    Ok(HttpResponse::Created().json(ApiSuccessResponse {
        success: true,
        message: "User registered successfully".to_string(),
        data: Some(response),
    }))
}

pub async fn login(
    pool: web::Data<DbPool>,
    _rate_limit: RateLimitGuard,
    payload: web::Json<LoginRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;

    let service = AuthService::new(pool.get_ref().clone());
    let response = service.login(payload.into_inner()).await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Login successful".to_string(),
        data: Some(response),
    }))
}

pub async fn get_me(pool: web::Data<DbPool>, user: AuthUser) -> Result<HttpResponse, AppError> {
    let service = AuthService::new(pool.get_ref().clone());
    let dto = service.validate_user(&user).await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "User retrieved successfully".to_string(),
        data: Some(dto),
    }))
}
