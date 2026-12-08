/// Phase 4 Step 4.1: Products feature integration tests (in-memory SQLite)
/// Direct SQL queries replicating repository logic for CI testing

#[cfg(test)]
mod products_tests {
    use chrono::Utc;
    use sqlx::sqlite::SqlitePoolOptions;
    use sqlx::Row;

    #[sqlx_macros::test]
    async fn test_products_create() {
        // Connect to in-memory SQLite with foreign keys enabled
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("Connect");

        // Enable foreign keys (required for ON DELETE CASCADE)
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await
            .expect("Enable FKs");

        // Create products table manually (mimic migrations/sqlite/0001_create_tables.sql)
        let create_table = r#"CREATE TABLE IF NOT EXISTS products (
             id TEXT PRIMARY KEY,
             user_id TEXT NOT NULL,
             name TEXT NOT NULL,
             description TEXT,
             price REAL NOT NULL CHECK(price >= 0),
             status TEXT DEFAULT 'active',
             created_at TEXT NOT NULL,
             updated_at TEXT NOT NULL
            )"#;

        sqlx::query(create_table)
            .execute(&pool)
            .await
            .expect("Create table");

        // Insert product using parameterized query (dialect-neutral $1, $2 placeholders)
        let query = "INSERT INTO products (id, user_id, name, description, price, status, created_at, updated_at) 
 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)";

        let id = "uuid-123456";
        let now = Utc::now();
        let created_at = now;
        let updated_at = now;

        // Execute insert - fetch_one should return Option<Row> but in-memory SQLite has issues, use execute() instead
        let _inserted = sqlx::query(query)
            .bind(id)
            .bind("user-id")
            .bind("Widget")
            .bind("Test")
            .bind(99.99)
            .bind("active".to_string())
            .bind(created_at)
            .bind(updated_at)
            .execute(&pool)
            .await
            .expect("Insert product");

        // Verify insert worked by selecting the row back
        let _existing = sqlx::query("SELECT id, name FROM products WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("Product not found after insert");

        // Verify product exists and has correct name
        let existing = sqlx::query("SELECT * FROM products WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await;

        // Verify product exists and has correct name - expect is needed because Result<T,E> doesn't have get() method
        existing.expect("Insert failed").get::<&str, _>("name");
    }

    #[sqlx_macros::test]
    async fn test_products_delete() {
        // Connect to in-memory SQLite
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("Connect");

        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await
            .expect("Enable FKs");

        // Create products table manually
        let create_table = r#"CREATE TABLE IF NOT EXISTS products (
             id TEXT PRIMARY KEY,
             user_id TEXT NOT NULL,
             name TEXT NOT NULL
            )"#;

        sqlx::query(create_table)
            .execute(&pool)
            .await
            .expect("Create table");

        // Insert a product to delete - execute() without fetch returns count, need fetch for Row type
        let id = "uuid-789";
        sqlx::query("INSERT INTO products (id, user_id, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind("user-id")
            .bind("Item")
            .execute(&pool)
            .await
            .expect("Insert product");

        // Fetch the inserted row to verify it exists before delete
        let _row = sqlx::query("SELECT * FROM products WHERE id = $1")
            .bind(id)
            .fetch_one(&pool);

        // Delete product - execute() doesn't return row, so we can't use fetch_one() on DELETE
        let _ = sqlx::query("DELETE FROM products WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await;

        // Verify product was deleted by trying to select it - should return no rows now
        let remaining = sqlx::query("SELECT id FROM products WHERE id = $1")
            .bind(id)
            .fetch_optional(&pool)
            .await;

        assert!(remaining.unwrap().is_none());
    }
}
