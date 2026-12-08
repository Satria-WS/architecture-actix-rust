use serde::{Deserialize, Serialize};
use validator::Validate;

/// Request DTO for creating a new product
#[derive(Debug, Serialize, Deserialize, Validate)]
pub struct CreateProductRequest {
    pub uuid: Option<String>, // Optional UUID or let service generate one
    #[validate(length(
        min = 1,
        max = 255,
        message = "Name must be between 1 and 255 characters"
    ))]
    pub name: String,
    #[validate(range(
        min = 0.0,
        max = 9999.99,
        message = "Price must be between 0 and $9999.99"
    ))]
    pub price: f64,
    #[validate(length(
        min = 1,
        max = 2000,
        message = "Description must be between 1 and 2000 characters"
    ))]
    pub description: String,
}

/// Response DTO for product creation/update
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

/// Response DTO for listing products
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
