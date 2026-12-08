use crate::config::db::DbPool;
use crate::features::products::model::Product;

/// Get single product by ID
pub async fn get_product(pool: &DbPool, id: &str) -> sqlx::Result<Option<Product>> {
    let query = "SELECT id, user_id, name, description, price, status, created_at, updated_at 
                 FROM products 
                 WHERE id = $1";
    
    sqlx::query_as::<_, Product>(query)
        .bind(id)
        .fetch_optional(pool)
        .await
}

/// List all products (with pagination support in production)
pub async fn list_products(pool: &DbPool) -> sqlx::Result<Vec<Product>> {
    let query = "SELECT id, user_id, name, description, price, status, created_at, updated_at 
                 FROM products 
                 ORDER BY created_at DESC";
    
    sqlx::query_as::<_, Product>(query)
        .fetch_all(pool)
        .await
}

/// Create a new product
pub async fn create_product(
    pool: &DbPool,
    user_id: &str,
    id: String,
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
    id: &str,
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
                 WHERE id = $1 RETURNING id, user_id, name, description, price, status, created_at, updated_at";
    
    let now = chrono::Utc::now();
    
    sqlx::query_as::<_, Product>(query)
        .bind(id)
        .bind(name)
        .bind(price)
        .bind(description)
        .bind("active".to_string())
        .bind(now)
        .fetch_optional(pool)
        .await
}

/// Delete a product by ID (cascades via foreign key if exists)
pub async fn delete_product(pool: &DbPool, id: &str) -> sqlx::Result<bool> {
    let query = "DELETE FROM products WHERE id = $1";
    
    // A DELETE returns no result rows, so use execute() (rows-affected count)
    // rather than fetch_one, which would fail with RowNotFound.
    let result = sqlx::query(query).bind(id).execute(pool).await?;
    
    Ok(result.rows_affected() > 0)
}

/// Count total products (for pagination metadata)
pub async fn count_products(pool: &DbPool) -> sqlx::Result<i64> {
    let query = "SELECT COUNT(*) FROM products";
    
    let result: i64 = sqlx::query_scalar(query).fetch_one(pool).await?;
    Ok(result)
}
