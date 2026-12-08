use crate::common::api_response::ApiSuccessResponse;
use actix_web::{web, HttpResponse};
use validator::Validate;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::config::db::DbPool;
use crate::middleware::auth_guard::AuthUser;
use super::dto::CreateProductRequest;
use super::service::ProductService;

/// POST /api/v1/products - Register a new product (authenticated required)
pub async fn register(
    pool: web::Data<DbPool>,
    payload: web::Json<CreateProductRequest>,
    user: AuthUser, // Auth guard provides sub field (UUID as String)
) -> Result<HttpResponse, AppError> {
    payload.validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;

    let service = ProductService::new(pool.get_ref().clone());
    let user_id = Uuid::parse_str(&user.sub)
        .map_err(|_| AppError::InvalidJwtToken)?;
    let response = service.create_product(payload.into_inner(), &user_id).await?;

    // Debug logging for CREATE endpoint - simple print without tracing config
    println!("DEBUG CREATE SUCCESS: id={}, user_id={}, name={}", 
             response.id, response.user_id, response.name);

    Ok(HttpResponse::Created().json(ApiSuccessResponse {
        success: true,
        message: "Product created successfully".to_string(),
        data: Some(response),
    }))
}

/// GET /api/v1/products - List all products (authenticated required)
pub async fn list(
    pool: web::Data<DbPool>,
    _user: AuthUser, // Enforce authentication guard
) -> Result<HttpResponse, AppError> {
    let service = ProductService::new(pool.get_ref().clone());
    let response = service.list_products().await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Products retrieved successfully".to_string(),
        data: Some(response),
    }))
}

/// GET /api/v1/products/{id} - Get single product (authenticated required)
pub async fn get(
    pool: web::Data<DbPool>,
    _user: AuthUser, // Enforce authentication guard
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let service = ProductService::new(pool.get_ref().clone());
    let response = service.get_product(&id.into_inner()).await?;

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
    let service = ProductService::new(pool.get_ref().clone());
    let user_id = Uuid::parse_str(&user.sub)
        .map_err(|_| AppError::InvalidJwtToken)?;
    let response = service.update_product(&id.into_inner(), payload.into_inner(), &user_id).await?;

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
    let user_id = Uuid::parse_str(&user.sub)
        .map_err(|_| AppError::InvalidJwtToken)?;
    service.delete_product(&id.into_inner(), &user_id).await?;

    Ok(HttpResponse::NoContent().finish())
}
