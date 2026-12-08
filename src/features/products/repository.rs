use crate::config::db::DbPool;
use crate::features::products::model::Product;
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow)]
pub struct IdempotencyRecord {
    pub request_hash: String,
    pub status_code: i64,
    pub response_body: String,
}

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
pub async fn list_products(
    pool: &DbPool,
    user_id: &Uuid,
    search: Option<&str>,
    status: Option<&str>,
    sort: &str,
    limit: i64,
    offset: i64,
) -> sqlx::Result<Vec<Product>> {
    let search_pattern = search
        .map(|value| format!("%{}%", value.trim()))
        .unwrap_or_else(|| "%".to_string());
    let query = match sort {
        "name" => {
            "SELECT id, user_id, name, description, price, status, created_at, updated_at
                   FROM products
                   WHERE user_id = $1 AND LOWER(name) LIKE LOWER($2)
                     AND status = COALESCE($3, status)
                   ORDER BY name ASC LIMIT $4 OFFSET $5"
        }
        "name_desc" => {
            "SELECT id, user_id, name, description, price, status, created_at, updated_at
                        FROM products
                        WHERE user_id = $1 AND LOWER(name) LIKE LOWER($2)
                          AND status = COALESCE($3, status)
                        ORDER BY name DESC LIMIT $4 OFFSET $5"
        }
        "price" => {
            "SELECT id, user_id, name, description, price, status, created_at, updated_at
                    FROM products
                    WHERE user_id = $1 AND LOWER(name) LIKE LOWER($2)
                      AND status = COALESCE($3, status)
                    ORDER BY price ASC LIMIT $4 OFFSET $5"
        }
        "price_desc" => {
            "SELECT id, user_id, name, description, price, status, created_at, updated_at
                         FROM products
                         WHERE user_id = $1 AND LOWER(name) LIKE LOWER($2)
                           AND status = COALESCE($3, status)
                         ORDER BY price DESC LIMIT $4 OFFSET $5"
        }
        "oldest" => {
            "SELECT id, user_id, name, description, price, status, created_at, updated_at
                     FROM products
                     WHERE user_id = $1 AND LOWER(name) LIKE LOWER($2)
                       AND status = COALESCE($3, status)
                     ORDER BY created_at ASC LIMIT $4 OFFSET $5"
        }
        _ => {
            "SELECT id, user_id, name, description, price, status, created_at, updated_at
              FROM products
              WHERE user_id = $1 AND LOWER(name) LIKE LOWER($2)
                AND status = COALESCE($3, status)
              ORDER BY created_at DESC LIMIT $4 OFFSET $5"
        }
    };

    sqlx::query_as::<_, Product>(query)
        .bind(user_id)
        .bind(search_pattern)
        .bind(status)
        .bind(limit)
        .bind(offset)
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

pub async fn delete_product_as_admin(pool: &DbPool, id: &Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM products WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Count total products (for pagination metadata)
pub async fn count_products(
    pool: &DbPool,
    user_id: &Uuid,
    search: Option<&str>,
    status: Option<&str>,
) -> sqlx::Result<i64> {
    let search_pattern = search
        .map(|value| format!("%{}%", value.trim()))
        .unwrap_or_else(|| "%".to_string());
    let query = "SELECT COUNT(*) FROM products
                 WHERE user_id = $1
                   AND LOWER(name) LIKE LOWER($2)
                   AND status = COALESCE($3, status)";

    let result: i64 = sqlx::query_scalar(query)
        .bind(user_id)
        .bind(search_pattern)
        .bind(status)
        .fetch_one(pool)
        .await?;
    Ok(result)
}

pub async fn find_idempotency(
    pool: &DbPool,
    user_id: &Uuid,
    key: &str,
) -> sqlx::Result<Option<IdempotencyRecord>> {
    sqlx::query_as::<_, IdempotencyRecord>(
        "SELECT request_hash, status_code, response_body
         FROM idempotency_keys
         WHERE user_id = $1 AND key = $2",
    )
    .bind(user_id)
    .bind(key)
    .fetch_optional(pool)
    .await
}

pub async fn save_idempotency(
    pool: &DbPool,
    user_id: &Uuid,
    key: &str,
    request_hash: &str,
    status_code: i64,
    response_body: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO idempotency_keys
         (user_id, key, method, path, request_hash, status_code, response_body, created_at)
         VALUES ($1, $2, 'POST', '/api/v1/products', $3, $4, $5, $6)",
    )
    .bind(user_id)
    .bind(key)
    .bind(request_hash)
    .bind(status_code)
    .bind(response_body)
    .bind(chrono::Utc::now())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn insert_audit_log(
    pool: &DbPool,
    actor_id: &Uuid,
    action: &str,
    entity_type: &str,
    entity_id: &Uuid,
    details: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO audit_logs
         (id, actor_id, action, entity_type, entity_id, details, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::new_v4())
    .bind(actor_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(details)
    .bind(chrono::Utc::now())
    .execute(pool)
    .await?;
    Ok(())
}
