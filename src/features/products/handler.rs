use actix_web::{web, HttpRequest, HttpResponse};
use uuid::Uuid;
use validator::Validate;

use super::dto::{CreateProductRequest, ProductFilters, UpdateProductRequest};
use super::service::ProductService;
use crate::common::api_response::ApiSuccessResponse;
use crate::common::error::AppError;
use crate::common::hashing::sha256_hex;
use crate::common::pagination::Pagination;
use crate::config::AppState;
use crate::middleware::auth_guard::{AdminUser, AuthUser};

const IDEMPOTENCY_KEY_HEADER: &str = "Idempotency-Key";
const IDEMPOTENCY_KEY_MAX_LEN: usize = 128;

/// POST /api/v1/products — create a product for the authenticated caller.
pub async fn register(
    state: web::Data<AppState>,
    request: HttpRequest,
    user: AuthUser,
    payload: web::Json<CreateProductRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|error| AppError::ValidationError(error.to_string()))?;

    let idempotency_key = request
        .headers()
        .get(IDEMPOTENCY_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());

    if let Some(key) = idempotency_key {
        if key.len() > IDEMPOTENCY_KEY_MAX_LEN {
            return Err(AppError::BadRequest(format!(
                "{IDEMPOTENCY_KEY_HEADER} must be at most {IDEMPOTENCY_KEY_MAX_LEN} characters"
            )));
        }
    }

    let request_hash =
        sha256_hex(&serde_json::to_vec(&payload.0).map_err(|_| AppError::InternalError)?);

    if let Some(key) = idempotency_key {
        if let Some(existing) =
            super::repository::find_idempotency(&state.pool, &user.sub, key).await?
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

    let response = ProductService::new(state.pool.clone())
        .create_product(payload.into_inner(), &user.sub)
        .await?;

    let body = ApiSuccessResponse {
        success: true,
        message: "Product created successfully".to_string(),
        data: Some(response),
    };
    let response_body = serde_json::to_string(&body).map_err(|_| AppError::InternalError)?;

    if let Some(key) = idempotency_key {
        super::repository::save_idempotency(
            &state.pool,
            &super::repository::NewIdempotencyRecord {
                user_id: &user.sub,
                key,
                method: "POST",
                path: "/api/v1/products",
                request_hash: &request_hash,
                status_code: 201,
                response_body: &response_body,
            },
        )
        .await?;
    }

    Ok(HttpResponse::Created().json(body))
}

/// GET /api/v1/products — list the caller's products.
pub async fn list(
    state: web::Data<AppState>,
    user: AuthUser,
    pagination: web::Query<Pagination>,
    filters: web::Query<ProductFilters>,
) -> Result<HttpResponse, AppError> {
    let response = ProductService::new(state.pool.clone())
        .list_products(&user.sub, pagination.into_inner(), filters.into_inner())
        .await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Products retrieved successfully".to_string(),
        data: Some(response),
    }))
}

/// GET /api/v1/products/{id} — fetch one owned product.
pub async fn get(
    state: web::Data<AppState>,
    user: AuthUser,
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let product_id = Uuid::parse_str(&id.into_inner())?;
    let response = ProductService::new(state.pool.clone())
        .get_product(&product_id, &user.sub)
        .await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Product retrieved successfully".to_string(),
        data: Some(response),
    }))
}

/// PUT /api/v1/products/{id} — partially update an owned product.
pub async fn update(
    state: web::Data<AppState>,
    user: AuthUser,
    id: web::Path<String>,
    payload: web::Json<UpdateProductRequest>,
) -> Result<HttpResponse, AppError> {
    payload
        .validate()
        .map_err(|error| AppError::ValidationError(error.to_string()))?;

    let product_id = Uuid::parse_str(&id.into_inner())?;
    let response = ProductService::new(state.pool.clone())
        .update_product(&product_id, payload.into_inner(), &user.sub)
        .await?;

    Ok(HttpResponse::Ok().json(ApiSuccessResponse {
        success: true,
        message: "Product updated successfully".to_string(),
        data: Some(response),
    }))
}

/// DELETE /api/v1/products/{id} — delete an owned product.
pub async fn delete(
    state: web::Data<AppState>,
    user: AuthUser,
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let product_id = Uuid::parse_str(&id.into_inner())?;

    ProductService::new(state.pool.clone())
        .delete_product(&product_id, &user.sub)
        .await?;

    Ok(HttpResponse::NoContent().finish())
}

/// DELETE /api/v1/admin/products/{id} — delete any product as an administrator.
pub async fn admin_delete(
    state: web::Data<AppState>,
    admin: AdminUser,
    id: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let product_id = Uuid::parse_str(&id.into_inner())?;

    ProductService::new(state.pool.clone())
        .admin_delete_product(&product_id, &admin.sub)
        .await?;

    Ok(HttpResponse::NoContent().finish())
}
