use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// SQL model for Products table (matches migrations/sqlite schema)
#[derive(Debug, FromRow)]
pub struct Product {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub price: f64,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Type alias for SQLx query results
pub type SqlResult<T> = Result<T, sqlx::Error>;
