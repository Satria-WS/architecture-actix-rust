use crate::common::error::AppError;
use uuid::Uuid;

use crate::common::pagination::Pagination;
use crate::config::db::DbPool;
use crate::features::products::dto::{
    CreateProductRequest, ProductDto, ProductFilters, ProductListResponse,
};
use crate::features::products::repository as product_repo;

pub struct ProductService {
    pool: DbPool,
}

impl ProductService {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Get single product by ID (authenticated endpoint)
    pub async fn get_product(&self, id: &Uuid, user_id: &Uuid) -> Result<ProductDto, AppError> {
        let opt = product_repo::get_product(&self.pool, id, user_id).await?;

        match opt {
            Some(product) => Ok(ProductDto {
                id: product.id.to_string(),
                user_id: product.user_id.to_string(),
                name: product.name,
                description: product.description,
                price: product.price,
                status: product.status,
                created_at: product.created_at,
                updated_at: product.updated_at,
            }),
            None => Err(AppError::NotFound),
        }
    }

    /// Create new product (requires user_id for authorization)
    pub async fn create_product(
        &self,
        request: CreateProductRequest,
        user_id: &Uuid,
    ) -> Result<ProductDto, AppError> {
        let id = Uuid::new_v4();

        let product = product_repo::create_product(
            &self.pool,
            &id,
            user_id,
            &request.name,
            request.price,
            Some(request.description.as_str()),
        )
        .await?;
        product_repo::insert_audit_log(
            &self.pool,
            user_id,
            "CREATE",
            "product",
            &product.id,
            Some(&request.name),
        )
        .await?;

        Ok(ProductDto {
            id: product.id.to_string(),
            user_id: product.user_id.to_string(),
            name: product.name,
            description: product.description,
            price: product.price,
            status: product.status,
            created_at: product.created_at,
            updated_at: product.updated_at,
        })
    }

    /// List all products (for authenticated user)
    pub async fn list_products(
        &self,
        user_id: &Uuid,
        pagination: Pagination,
        filters: ProductFilters,
    ) -> Result<ProductListResponse, AppError> {
        let page = pagination.page.max(1);
        let limit = pagination.limit as i64;
        let offset = (page - 1) as i64 * limit;
        let sort = filters.sort.as_deref().unwrap_or("newest");
        let search = filters.search.as_deref();
        let status = filters.status.as_deref();

        let products =
            product_repo::list_products(&self.pool, user_id, search, status, sort, limit, offset)
                .await?;
        let count = product_repo::count_products(&self.pool, user_id, search, status).await?;
        let items = products
            .into_iter()
            .map(|p| ProductDto {
                id: p.id.to_string(),
                user_id: p.user_id.to_string(),
                name: p.name,
                description: p.description,
                price: p.price,
                status: p.status,
                created_at: p.created_at,
                updated_at: p.updated_at,
            })
            .collect();
        let total_pages =
            ((count as u32).saturating_add(pagination.limit as u32 - 1)) / pagination.limit as u32;

        Ok(ProductListResponse {
            items,
            count,
            page,
            limit: pagination.limit,
            total_pages,
        })
    }

    /// Update product (must be called with proper auth guard checking ownership)
    pub async fn update_product(
        &self,
        id: &Uuid,
        request: CreateProductRequest,
        user_id: &Uuid,
    ) -> Result<ProductDto, AppError> {
        let updated = product_repo::update_product(
            &self.pool,
            id,
            user_id,
            Some(&request.name),
            Some(request.price),
            Some(request.description.as_str()),
        )
        .await?;

        match updated {
            Some(product) => {
                product_repo::insert_audit_log(
                    &self.pool,
                    user_id,
                    "UPDATE",
                    "product",
                    &product.id,
                    Some(&request.name),
                )
                .await?;
                Ok(ProductDto {
                    id: product.id.to_string(),
                    user_id: product.user_id.to_string(),
                    name: product.name,
                    description: product.description,
                    price: product.price,
                    status: product.status,
                    created_at: product.created_at,
                    updated_at: product.updated_at,
                })
            }
            None => Err(AppError::NotFound),
        }
    }

    /// Delete product by ID (enforce auth guard first for ownership check)
    pub async fn delete_product(&self, id: &Uuid, user_id: &Uuid) -> Result<(), AppError> {
        let deleted = product_repo::delete_product(&self.pool, id, user_id).await?;

        if deleted {
            product_repo::insert_audit_log(&self.pool, user_id, "DELETE", "product", id, None)
                .await?;
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }
}
