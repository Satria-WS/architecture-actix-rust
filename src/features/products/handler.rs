use crate::common::api_response::ApiSuccessResponse;
use actix_web::{web, HttpResponse};
use uuid::Uuid;
use validator::Validate;

use super::dto::CreateProductRequest;
use super::service::ProductService;
use crate::common::error::AppError;
use crate::config::db::DbPool;
use crate::middleware::auth_guard::AuthUser;

/// POST /api/v1/products - Register a new product (authenticated required)
pub async fn register(
    pool: web::Data<DbPool>,
    payload: web::Json<CreateProductRequest>,
    user: AuthUser, // Auth guard provides sub field (UUID as String)
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;

    let service = ProductService::new(pool.get_ref().clone());
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let response = service
        .create_product(payload.into_inner(), &user_id)
        .await?;

    Ok(HttpResponse::Created().json(ApiSuccessResponse {
        success: true,
        message: "Product created successfully".to_string(),
        data: Some(response),
    }))
}

/// GET /api/v1/products - List all products (authenticated required)
pub async fn list(pool: web::Data<DbPool>, user: AuthUser) -> Result<HttpResponse, AppError> {
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let service = ProductService::new(pool.get_ref().clone());
    let response = service.list_products(&user_id).await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Products retrieved successfully".to_string(),
        data: Some(response),
    }))
}

/// GET /api/v1/products/{id} - Get single product (authenticated required)
pub async fn get(
    pool: web::Data<DbPool>,
    user: AuthUser,
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let product_id = Uuid::parse_str(&id.into_inner())?;
    let service = ProductService::new(pool.get_ref().clone());
    let response = service.get_product(&product_id, &user_id).await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Product retrieved successfully".to_string(),
        data: Some(response),
    }))
}

/// PUT /api/v1/products/{id} - Update product (authenticated required + ownership check in production)
pub async fn update(
    pool: web::Data<DbPool>,
    user: AuthUser, // Enforce authentication guard
    id: web::Path<String>,
    payload: web::Json<CreateProductRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;

    let service = ProductService::new(pool.get_ref().clone());
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let product_id = Uuid::parse_str(&id.into_inner())?;
    let response = service
        .update_product(&product_id, payload.into_inner(), &user_id)
        .await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Product updated successfully".to_string(),
        data: Some(response),
    }))
}

/// DELETE /api/v1/products/{id} - Delete product (authenticated required + ownership check)
pub async fn delete(
    pool: web::Data<DbPool>,
    user: AuthUser, // Enforce authentication guard
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let service = ProductService::new(pool.get_ref().clone());
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let product_id = Uuid::parse_str(&id.into_inner())?;
    service.delete_product(&product_id, &user_id).await?;

    Ok(HttpResponse::NoContent().finish())
}
