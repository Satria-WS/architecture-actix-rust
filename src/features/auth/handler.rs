use actix_web::{web, HttpResponse};
use validator::Validate;

use crate::common::error::AppError;
use crate::common::ApiSuccessResponse;
use crate::config::AppState;
use crate::middleware::auth_guard::AuthUser;
use crate::middleware::rate_limit::RateLimitGuard;

use super::dto::{LoginRequest, RefreshRequest, RegisterRequest};
use super::service::AuthService;

fn service(state: &AppState) -> AuthService {
    AuthService::new(state.pool.clone(), state.config.clone())
}

pub async fn register(
    state: web::Data<AppState>,
    _rate_limit: RateLimitGuard,
    payload: web::Json<RegisterRequest>,
) -> Result<HttpResponse, AppError> {
    // Normalize before validating so padded input is judged on its real value.
    let mut request = payload.into_inner();
    request.name = request.name.trim().to_string();
    request.email = request.email.trim().to_string();

    request
        .validate()
        .map_err(|error| AppError::ValidationError(error.to_string()))?;

    let response = service(state.get_ref()).register(request).await?;

    Ok(HttpResponse::Created().json(ApiSuccessResponse {
        success: true,
        message: "User registered successfully".to_string(),
        data: Some(response),
    }))
}

pub async fn login(
    state: web::Data<AppState>,
    _rate_limit: RateLimitGuard,
    payload: web::Json<LoginRequest>,
) -> Result<HttpResponse, AppError> {
    let mut request = payload.into_inner();
    request.email = request.email.trim().to_string();

    request
        .validate()
        .map_err(|error| AppError::ValidationError(error.to_string()))?;

    let response = service(state.get_ref()).login(request).await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Login successful".to_string(),
        data: Some(response),
    }))
}

pub async fn refresh(
    state: web::Data<AppState>,
    _rate_limit: RateLimitGuard,
    payload: web::Json<RefreshRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|error| AppError::ValidationError(error.to_string()))?;

    let response = service(state.get_ref())
        .refresh(payload.into_inner())
        .await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Session refreshed successfully".to_string(),
        data: Some(response),
    }))
}

pub async fn logout(
    state: web::Data<AppState>,
    _rate_limit: RateLimitGuard,
    payload: web::Json<RefreshRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|error| AppError::ValidationError(error.to_string()))?;

    service(state.get_ref())
        .logout(payload.into_inner())
        .await?;

    Ok(HttpResponse::NoContent().finish())
}

pub async fn get_me(state: web::Data<AppState>, user: AuthUser) -> Result<HttpResponse, AppError> {
    let dto = service(state.get_ref()).validate_user(&user).await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "User retrieved successfully".to_string(),
        data: Some(dto),
    }))
}
