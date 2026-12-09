use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::features::products::model::Product;

pub const MAX_PRODUCT_NAME_LEN: usize = 255;
pub const MAX_PRODUCT_DESCRIPTION_LEN: usize = 2000;
pub const MAX_PRODUCT_PRICE: f64 = 9999.99;

/// Sort keys accepted by `GET /api/v1/products?sort=...`.
pub const SORT_KEYS: [&str; 6] = [
    "newest",
    "oldest",
    "name",
    "name_desc",
    "price",
    "price_desc",
];
pub const STATUS_VALUES: [&str; 3] = ["active", "archived", "draft"];

#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct CreateProductRequest {
    #[validate(length(
        min = 1,
        max = 255,
        message = "name must be between 1 and 255 characters"
    ))]
    pub name: String,

    #[validate(range(
        min = 0.0,
        max = 9999.99,
        message = "price must be between 0 and 9999.99"
    ))]
    pub price: f64,

    #[validate(length(
        min = 1,
        max = 2000,
        message = "description must be between 1 and 2000 characters"
    ))]
    pub description: Option<String>,
}

/// Partial update: omitted fields keep their stored value.
#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct UpdateProductRequest {
    #[validate(length(
        min = 1,
        max = 255,
        message = "name must be between 1 and 255 characters"
    ))]
    pub name: Option<String>,

    #[validate(range(
        min = 0.0,
        max = 9999.99,
        message = "price must be between 0 and 9999.99"
    ))]
    pub price: Option<f64>,

    #[validate(length(
        min = 1,
        max = 2000,
        message = "description must be between 1 and 2000 characters"
    ))]
    pub description: Option<String>,

    pub status: Option<ProductStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProductStatus {
    Active,
    Archived,
    Draft,
}

impl ProductStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::Draft => "draft",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            "draft" => Some(Self::Draft),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProductDto {
    pub id: String,
    pub user_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub price: f64,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<Product> for ProductDto {
    fn from(product: Product) -> Self {
        Self {
            id: product.id.to_string(),
            user_id: product.user_id.to_string(),
            name: product.name,
            description: product.description,
            price: product.price,
            status: product.status,
            created_at: product.created_at,
            updated_at: product.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProductListResponse {
    pub items: Vec<ProductDto>,
    pub count: i64,
    pub page: u32,
    pub limit: usize,
    pub total_pages: u32,
}

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct ProductFilters {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub sort: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_status_round_trips_through_serde() {
        let status: ProductStatus = serde_json::from_str("\"archived\"").expect("status");
        assert_eq!(status, ProductStatus::Archived);
        assert_eq!(status.as_str(), "archived");
        assert_eq!(ProductStatus::parse("draft"), Some(ProductStatus::Draft));
        assert_eq!(ProductStatus::parse("bogus"), None);
    }

    #[test]
    fn create_request_requires_a_name_and_a_sane_price() {
        let request = CreateProductRequest {
            name: "Widget".to_string(),
            price: 10.0,
            description: Some("ok".to_string()),
        };
        assert!(request.validate().is_ok());

        let negative = CreateProductRequest {
            name: "Widget".to_string(),
            price: -1.0,
            description: None,
        };
        assert!(negative.validate().is_err());
    }
}
