use actix_web::{web, HttpRequest, HttpResponse};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use validator::Validate;

use super::dto::{CreateProductRequest, ProductFilters};
use super::service::ProductService;
use crate::common::api_response::ApiSuccessResponse;
use crate::common::error::AppError;
use crate::common::pagination::Pagination;
use crate::config::db::DbPool;
use crate::middleware::auth_guard::{AdminUser, AuthUser};

/// POST /api/v1/products - Register a new product (authenticated required)
pub async fn register(
    pool: web::Data<DbPool>,
    request: HttpRequest,
    payload: web::Json<CreateProductRequest>,
    user: AuthUser,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|e| AppError::ValidationError(e.to_string()))?;

    let service = ProductService::new(pool.get_ref().clone());
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let request_hash =
        hex_digest(&serde_json::to_vec(&payload.0).map_err(|_| AppError::InternalError)?);
    let idempotency_key = request
        .headers()
        .get("Idempotency-Key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());

    if let Some(key) = idempotency_key {
        if let Some(existing) =
            super::repository::find_idempotency(pool.get_ref(), &user_id, key).await?
        {
            if existing.request_hash != request_hash {
                return Err(AppError::Conflict(
                    "Idempotency-Key was reused with a different payload".to_string(),
                ));
            }
            let status = actix_web::http::StatusCode::from_u16(existing.status_code as u16)
                .map_err(|_| AppError::InternalError)?;
            let body: serde_json::Value = serde_json::from_str(&existing.response_body)
                .map_err(|_| AppError::InternalError)?;
            return Ok(HttpResponse::build(status).json(body));
        }
    }

    let response = service
        .create_product(payload.into_inner(), &user_id)
        .await?;
    let body = ApiSuccessResponse {
        success: true,
        message: "Product created successfully".to_string(),
        data: Some(response),
    };
    let response_body = serde_json::to_string(&body).map_err(|_| AppError::InternalError)?;

    if let Some(key) = idempotency_key {
        super::repository::save_idempotency(
            pool.get_ref(),
            &user_id,
            key,
            &request_hash,
            201,
            &response_body,
        )
        .await?;
    }

    Ok(HttpResponse::Created().json(body))
}

fn hex_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// GET /api/v1/products - List all products (authenticated required)
pub async fn list(
    pool: web::Data<DbPool>,
    user: AuthUser,
    pagination: web::Query<Pagination>,
    filters: web::Query<ProductFilters>,
) -> Result<HttpResponse, AppError> {
    let user_id = Uuid::parse_str(&user.sub).map_err(|_| AppError::InvalidJwtToken)?;
    let service = ProductService::new(pool.get_ref().clone());
    let response = service
        .list_products(&user_id, pagination.into_inner(), filters.into_inner())
        .await?;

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

/// DELETE /api/v1/admin/products/{id} - Admin delete
pub async fn admin_delete(
    pool: web::Data<DbPool>,
    admin: AdminUser,
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let product_id = Uuid::parse_str(&id.into_inner())?;
    let deleted = super::repository::delete_product_as_admin(pool.get_ref(), &product_id).await?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    let admin_id = Uuid::parse_str(&admin.sub).map_err(|_| AppError::InvalidJwtToken)?;
    super::repository::insert_audit_log(
        pool.get_ref(),
        &admin_id,
        "ADMIN_DELETE",
        "product",
        &product_id,
        None,
    )
    .await?;
    Ok(HttpResponse::NoContent().finish())
}
