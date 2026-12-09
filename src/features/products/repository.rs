use uuid::Uuid;

use crate::config::db::DbPool;
use crate::features::products::model::Product;

const PRODUCT_COLUMNS: &str =
    "id, user_id, name, description, price, status, created_at, updated_at";

/// Whitelisted `ORDER BY` fragments. Values are constants, so interpolating
/// them is not an injection risk; the caller validates against `SORT_KEYS`.
fn order_by(sort: &str) -> &'static str {
    match sort {
        "name" => "name ASC",
        "name_desc" => "name DESC",
        "price" => "price ASC",
        "price_desc" => "price DESC",
        "oldest" => "created_at ASC",
        _ => "created_at DESC",
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct IdempotencyRecord {
    pub request_hash: String,
    pub status_code: i64,
    pub response_body: String,
}

/// Get single product by ID, scoped to its owner.
pub async fn get_product(
    pool: &DbPool,
    id: &Uuid,
    user_id: &Uuid,
) -> sqlx::Result<Option<Product>> {
    let query = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE id = $1 AND user_id = $2");

    sqlx::query_as::<_, Product>(&query)
        .bind(id)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/// List the caller's products with search, status filter, sorting and paging.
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

    let query = format!(
        "SELECT {PRODUCT_COLUMNS}
         FROM products
         WHERE user_id = $1
           AND LOWER(name) LIKE LOWER($2)
           AND status = COALESCE($3, status)
         ORDER BY {}
         LIMIT $4 OFFSET $5",
        order_by(sort)
    );

    sqlx::query_as::<_, Product>(&query)
        .bind(user_id)
        .bind(search_pattern)
        .bind(status)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
}

/// Create a new product.
pub async fn create_product(
    pool: &DbPool,
    id: &Uuid,
    user_id: &Uuid,
    name: &str,
    price: f64,
    description: Option<&str>,
) -> sqlx::Result<Product> {
    let query = format!(
        "INSERT INTO products ({PRODUCT_COLUMNS})
         VALUES ($1, $2, $3, $4, $5, 'active', $6, $7)
         RETURNING {PRODUCT_COLUMNS}"
    );

    let now = chrono::Utc::now();

    sqlx::query_as::<_, Product>(&query)
        .bind(id)
        .bind(user_id)
        .bind(name)
        .bind(description)
        .bind(price)
        .bind(now)
        .bind(now)
        .fetch_one(pool)
        .await
}

/// Update an owned product. `None` fields keep their stored value.
pub async fn update_product(
    pool: &DbPool,
    id: &Uuid,
    user_id: &Uuid,
    name: Option<&str>,
    price: Option<f64>,
    description: Option<&str>,
    status: Option<&str>,
) -> sqlx::Result<Option<Product>> {
    let query = format!(
        "UPDATE products
         SET name = COALESCE($2, name),
             price = COALESCE($3, price),
             description = COALESCE($4, description),
             status = COALESCE($5, status),
             updated_at = $6
         WHERE id = $1 AND user_id = $7
         RETURNING {PRODUCT_COLUMNS}"
    );

    let now = chrono::Utc::now();

    sqlx::query_as::<_, Product>(&query)
        .bind(id)
        .bind(name)
        .bind(price)
        .bind(description)
        .bind(status)
        .bind(now)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

/// Delete an owned product. Returns whether a row was removed.
pub async fn delete_product(pool: &DbPool, id: &Uuid, user_id: &Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM products WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

/// Administrative delete that intentionally ignores ownership.
pub async fn delete_product_as_admin(pool: &DbPool, id: &Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM products WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

/// Count the caller's products for pagination metadata.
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

    sqlx::query_scalar(query)
        .bind(user_id)
        .bind(search_pattern)
        .bind(status)
        .fetch_one(pool)
        .await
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

/// A response that may be replayed for a repeated `Idempotency-Key`.
pub struct NewIdempotencyRecord<'a> {
    pub user_id: &'a Uuid,
    pub key: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub request_hash: &'a str,
    pub status_code: i64,
    pub response_body: &'a str,
}

/// Persist a replayable response. `ON CONFLICT DO NOTHING` is portable across
/// SQLite and PostgreSQL and makes concurrent retries harmless.
pub async fn save_idempotency(
    pool: &DbPool,
    record: &NewIdempotencyRecord<'_>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO idempotency_keys
             (user_id, key, method, path, request_hash, status_code, response_body, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (user_id, key) DO NOTHING",
    )
    .bind(record.user_id)
    .bind(record.key)
    .bind(record.method)
    .bind(record.path)
    .bind(record.request_hash)
    .bind(record.status_code)
    .bind(record.response_body)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorting_is_whitelisted_and_defaults_safely() {
        assert_eq!(order_by("name"), "name ASC");
        assert_eq!(order_by("price_desc"), "price DESC");
        assert_eq!(order_by("oldest"), "created_at ASC");
        assert_eq!(order_by("newest"), "created_at DESC");
        assert_eq!(order_by("; DROP TABLE products"), "created_at DESC");
    }
}
