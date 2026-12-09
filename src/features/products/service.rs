use uuid::Uuid;

use crate::common::error::AppError;
use crate::common::pagination::Pagination;
use crate::config::db::DbPool;
use crate::features::products::dto::{
    CreateProductRequest, ProductDto, ProductFilters, ProductListResponse, UpdateProductRequest,
    SORT_KEYS, STATUS_VALUES,
};
use crate::features::products::repository as product_repo;

pub struct ProductService {
    pool: DbPool,
}

impl ProductService {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    /// Get one product owned by the caller.
    pub async fn get_product(&self, id: &Uuid, user_id: &Uuid) -> Result<ProductDto, AppError> {
        product_repo::get_product(&self.pool, id, user_id)
            .await?
            .map(ProductDto::from)
            .ok_or(AppError::NotFound)
    }

    /// Create a product for the caller.
    pub async fn create_product(
        &self,
        request: CreateProductRequest,
        user_id: &Uuid,
    ) -> Result<ProductDto, AppError> {
        let name = require_text(request.name.as_str(), "name")?;
        let description = optional_text(request.description.as_deref(), "description")?;

        let product = product_repo::create_product(
            &self.pool,
            &Uuid::new_v4(),
            user_id,
            name,
            request.price,
            description,
        )
        .await?;

        product_repo::insert_audit_log(
            &self.pool,
            user_id,
            "CREATE",
            "product",
            &product.id,
            Some(name),
        )
        .await?;

        Ok(ProductDto::from(product))
    }

    /// List the caller's products with validated filters and pagination.
    pub async fn list_products(
        &self,
        user_id: &Uuid,
        pagination: Pagination,
        filters: ProductFilters,
    ) -> Result<ProductListResponse, AppError> {
        let sort = filters.sort.as_deref().unwrap_or("newest");

        if !SORT_KEYS.contains(&sort) {
            return Err(AppError::BadRequest(format!(
                "sort must be one of: {}",
                SORT_KEYS.join(", ")
            )));
        }

        let status = match filters.status.as_deref() {
            Some(value) if !STATUS_VALUES.contains(&value) => {
                return Err(AppError::BadRequest(format!(
                    "status must be one of: {}",
                    STATUS_VALUES.join(", ")
                )));
            }
            other => other,
        };

        let page = pagination.page.max(1);
        let limit = pagination.limit as i64;
        let offset = i64::from(page - 1) * limit;
        let search = filters.search.as_deref();

        let products =
            product_repo::list_products(&self.pool, user_id, search, status, sort, limit, offset)
                .await?;

        let count = product_repo::count_products(&self.pool, user_id, search, status).await?;

        let total_pages = if count == 0 {
            0
        } else {
            (count as u64).div_ceil(limit as u64) as u32
        };

        Ok(ProductListResponse {
            items: products.into_iter().map(ProductDto::from).collect(),
            count,
            page,
            limit: pagination.limit,
            total_pages,
        })
    }

    /// Update an owned product. Omitted fields keep their stored values.
    pub async fn update_product(
        &self,
        id: &Uuid,
        request: UpdateProductRequest,
        user_id: &Uuid,
    ) -> Result<ProductDto, AppError> {
        let name = request
            .name
            .as_deref()
            .map(|value| require_text(value, "name"))
            .transpose()?;
        let description = request
            .description
            .as_deref()
            .map(|value| require_text(value, "description"))
            .transpose()?;
        let status = request.status.map(|status| status.as_str());

        let product = product_repo::update_product(
            &self.pool,
            id,
            user_id,
            name,
            request.price,
            description,
            status,
        )
        .await?
        .ok_or(AppError::NotFound)?;

        product_repo::insert_audit_log(
            &self.pool,
            user_id,
            "UPDATE",
            "product",
            &product.id,
            Some(product.name.as_str()),
        )
        .await?;

        Ok(ProductDto::from(product))
    }

    /// Delete an owned product.
    pub async fn delete_product(&self, id: &Uuid, user_id: &Uuid) -> Result<(), AppError> {
        if !product_repo::delete_product(&self.pool, id, user_id).await? {
            return Err(AppError::NotFound);
        }

        product_repo::insert_audit_log(&self.pool, user_id, "DELETE", "product", id, None).await?;

        Ok(())
    }

    /// Delete any product as an administrator, recording the actor.
    pub async fn admin_delete_product(&self, id: &Uuid, admin_id: &Uuid) -> Result<(), AppError> {
        if !product_repo::delete_product_as_admin(&self.pool, id).await? {
            return Err(AppError::NotFound);
        }

        product_repo::insert_audit_log(&self.pool, admin_id, "ADMIN_DELETE", "product", id, None)
            .await?;

        Ok(())
    }
}

/// Trim and reject blank user-supplied text.
fn require_text<'a>(value: &'a str, field: &str) -> Result<&'a str, AppError> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        return Err(AppError::BadRequest(format!("{field} cannot be blank")));
    }

    Ok(trimmed)
}

fn optional_text<'a>(value: Option<&'a str>, field: &str) -> Result<Option<&'a str>, AppError> {
    value.map(|value| require_text(value, field)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_text_is_rejected_after_trimming() {
        assert!(require_text("   ", "name").is_err());
        assert_eq!(require_text("  Widget  ", "name").expect("name"), "Widget");
    }

    #[test]
    fn optional_text_passes_none_through() {
        assert!(optional_text(None, "description").expect("none").is_none());
        assert_eq!(
            optional_text(Some(" Notes "), "description").expect("some"),
            Some("Notes")
        );
    }
}
