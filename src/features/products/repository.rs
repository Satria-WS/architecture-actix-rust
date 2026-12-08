use crate::config::db::DbPool;
use crate::features::products::model::Product;
use uuid::Uuid;

/// Get single product by ID
pub async fn get_product(
    pool: &DbPool,
    id: &Uuid,
    user_id: &Uuid,
) -> sqlx::Result<Option<Product>> {
    let query = "SELECT id, user_id, name, description, price, status, created_at, updated_at 
                 FROM products 
                 WHERE id = $1 AND user_id = $2";

    sqlx::query_as::<_, Product>(query)
        .bind(id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/// List all products (with pagination support in production)
pub async fn list_products(pool: &DbPool, user_id: &Uuid) -> sqlx::Result<Vec<Product>> {
    let query = "SELECT id, user_id, name, description, price, status, created_at, updated_at 
                 FROM products 
                 WHERE user_id = $1
                 ORDER BY created_at DESC";

    sqlx::query_as::<_, Product>(query)
        .bind(user_id)
        .fetch_all(pool)
        .await
}

/// Create a new product
pub async fn create_product(
    pool: &DbPool,
    id: &Uuid,
    user_id: &Uuid,
    name: &str,
    price: f64,
    description: Option<&str>,
) -> sqlx::Result<Product> {
    // RETURNING is required so fetch_one has a row to decode (INSERT alone
    // returns zero rows, which would make fetch_one fail with RowNotFound).
    let query = "INSERT INTO products (id, user_id, name, description, price, status, created_at, updated_at) 
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                 RETURNING id, user_id, name, description, price, status, created_at, updated_at";

    let now = chrono::Utc::now();

    sqlx::query_as::<_, Product>(query)
        .bind(id)
        .bind(user_id)
        .bind(name)
        .bind(description)
        .bind(price)
        .bind("active".to_string())
        .bind(now)
        .bind(now)
        .fetch_one(pool)
        .await
}

/// Update an existing product
pub async fn update_product(
    pool: &DbPool,
    id: &Uuid,
    user_id: &Uuid,
    name: Option<&str>,
    price: Option<f64>,
    description: Option<&str>,
) -> sqlx::Result<Option<Product>> {
    let query = "UPDATE products 
                 SET name = COALESCE($2, name), 
                     price = COALESCE($3, price), 
                     description = COALESCE($4, description),
                     status = COALESCE($5, status),
                     updated_at = $6
                 WHERE id = $1 AND user_id = $7
                 RETURNING id, user_id, name, description, price, status, created_at, updated_at";

    let now = chrono::Utc::now();

    sqlx::query_as::<_, Product>(query)
        .bind(id)
        .bind(name)
        .bind(price)
        .bind(description)
        .bind("active".to_string())
        .bind(now)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/// Delete a product by ID (cascades via foreign key if exists)
pub async fn delete_product(pool: &DbPool, id: &Uuid, user_id: &Uuid) -> sqlx::Result<bool> {
    let query = "DELETE FROM products WHERE id = $1 AND user_id = $2";

    // A DELETE returns no result rows, so use execute() (rows-affected count)
    // rather than fetch_one, which would fail with RowNotFound.
    let result = sqlx::query(query)
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

/// Count total products (for pagination metadata)
pub async fn count_products(pool: &DbPool, user_id: &Uuid) -> sqlx::Result<i64> {
    let query = "SELECT COUNT(*) FROM products WHERE user_id = $1";

    let result: i64 = sqlx::query_scalar(query)
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    Ok(result)
}
