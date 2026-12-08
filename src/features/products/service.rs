use crate::common::error::AppError;
use chrono::Utc;
use uuid::Uuid;

use crate::config::db::DbPool;
use crate::middleware::auth_guard::AuthUser;
use crate::features::products::dto::{CreateProductRequest, ProductDto};
use crate::features::products::repository as product_repo;

pub struct ProductService {
    pool: DbPool,
}

impl ProductService {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Get single product by ID (authenticated endpoint)
    pub async fn get_product(&self, id: &str) -> Result<ProductDto, AppError> {
        let opt = product_repo::get_product(&self.pool, id).await?;
        
        match opt {
            Some(product) => Ok(ProductDto {
                id: product.id,
                user_id: product.user_id,
                name: product.name,
                description: product.description,
                price: product.price,
                status: product.status,
                created_at: product.created_at,
                updated_at: product.updated_at,
            }),
            None => Err(AppError::NotFound.into()),
        }
    }

    /// Create new product (requires user_id for authorization)
    pub async fn create_product(
        &self,
        request: CreateProductRequest,
        user_id: &Uuid,
    ) -> Result<ProductDto, AppError> {
        let id = Uuid::new_v4().to_string();

        let product = product_repo::create_product(&self.pool, &id, user_id.to_string(), 
            &request.name, request.price, Some(request.description.as_str())).await?;

        Ok(ProductDto {
            id: product.id,
            user_id: product.user_id,
            name: product.name,
            description: product.description,
            price: product.price,
            status: product.status,
            created_at: product.created_at,
            updated_at: product.updated_at,
        })
    }

    /// List all products (for authenticated user)
    pub async fn list_products(&self) -> Result<Vec<ProductDto>, AppError> {
        let products = product_repo::list_products(&self.pool).await?;
        
        Ok(products.into_iter().map(|p| ProductDto {
            id: p.id,
            user_id: p.user_id,
            name: p.name,
            description: p.description,
            price: p.price,
            status: p.status,
            created_at: p.created_at,
            updated_at: p.updated_at,
        }).collect())
    }

    /// Update product (must be called with proper auth guard checking ownership)
    pub async fn update_product(
        &self,
        id: &str,
        request: CreateProductRequest,
        _user_id: &Uuid,
    ) -> Result<ProductDto, AppError> {
        let updated = product_repo::update_product(&self.pool, id, 
            Some(&request.name), Some(request.price), Some(request.description.as_str()))
            .await?;

        match updated {
            Some(product) => Ok(ProductDto {
                id: product.id,
                user_id: product.user_id,
                name: product.name,
                description: product.description,
                price: product.price,
                status: product.status,
                created_at: product.created_at,
                updated_at: product.updated_at,
            }),
            None => Err(AppError::NotFound.into()),
        }
    }

    /// Delete product by ID (enforce auth guard first for ownership check)
    pub async fn delete_product(&self, id: &str, _user_id: &Uuid) -> Result<(), AppError> {
        let deleted = product_repo::delete_product(&self.pool, id).await?;

        if deleted {
            Ok(())
        } else {
            Err(AppError::NotFound.into())
        }
    }
}
