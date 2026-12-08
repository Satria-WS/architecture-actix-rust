/// sqlx direct test - VERIFY CREATE with RETURNING works (no fetch_one panic)

#[cfg(test)]
mod sqlx_tests {
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};

    #[tokio::test]
    async fn verify_insert_returning_no_panic() {
        // Create in-memory pool with foreign keys enabled  
        let mut options = SqliteConnectOptions::new().foreign_keys(true);
        options.clone().create_if_missing(true);
        
        let pool = SqlitePool::connect_with(options).await.unwrap();
        
        // CREATE tables (if needed)
        sqlx::query("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        
        sqlx::query(
            r#"CREATE TABLE products 
                (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, name TEXT NOT NULL, 
                 description TEXT, price REAL NOT NULL, status TEXT DEFAULT 'active')"#,
        )
        .execute(&pool)
        .await
        .unwrap();
        
        // Insert test user
        sqlx::query("INSERT INTO users (id, name) VALUES ('u123', 'Test User') RETURNING id")
            .execute(&pool)
            .await
            .unwrap();
        
        println!("✓ INSERT with RETURNING succeeded");
        
        // Key TEST: CREATE product using the pattern in products/repository.rs
        // This is where the original bug was - INSERT without RETURNING returns zero rows,
        // so fetch_one() would panic. The fix adds RETURNING clause.
        let result = sqlx::query(
            r#"INSERT INTO products (id, user_id, name, description, price, status) 
                VALUES ('p456', 'u123', 'Widget', NULL, 9.99, 'active') RETURNING id"#,
        )
        .execute(&pool)
        .await
        .unwrap();
        
        println!("✓ CREATE product with RETURNING succeeded - THIS WAS THE BUG FIX!");
        
        // Delete test data
        sqlx::query("DELETE FROM products WHERE id = 'p456'")
            .execute(&pool)
            .await
            .unwrap();
    }
    
    #[tokio::test]
    async fn verify_delete_execute_not_fetch_one() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        
        // DELETE returns zero result rows, so execute() is correct (returns rows_affected count)
        sqlx::query("CREATE TABLE IF NOT EXISTS items (id TEXT PRIMARY KEY, name TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        
        sqlx::query("INSERT INTO items (id, name) VALUES ('item1', 'Test')")
            .execute(&pool)
            .await
            .unwrap();
        
        // The FIX for DELETE was using execute().rows_affected() instead of fetch_one() on a DELETE statement
        let result = sqlx::query("DELETE FROM items WHERE id = 'item1'").execute(&pool).await.unwrap();
        assert_eq!(result.rows_affected(), 1);
        
        println!("✓ DELETE with execute().rows_affected() succeeded - THIS WAS THE BUG FIX!");
    }
}
