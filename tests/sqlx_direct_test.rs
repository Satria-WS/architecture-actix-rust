use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::Row;

async fn setup_pool() -> sqlx::SqlitePool {
    let options = SqliteConnectOptions::new().foreign_keys(true);
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("create in-memory pool")
}

#[tokio::test]
async fn insert_returning_returns_the_inserted_row() {
    let pool = setup_pool().await;

    sqlx::query("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT NOT NULL)")
        .execute(&pool)
        .await
        .expect("create users table");
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            name TEXT NOT NULL,
            FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
        )",
    )
    .execute(&pool)
    .await
    .expect("create products table");

    sqlx::query("INSERT INTO users (id, name) VALUES ('u123', 'Test User')")
        .execute(&pool)
        .await
        .expect("insert user");

    let row = sqlx::query(
        "INSERT INTO products (id, user_id, name)
         VALUES ($1, $2, $3)
         RETURNING id, user_id, name",
    )
    .bind("p456")
    .bind("u123")
    .bind("Widget")
    .fetch_one(&pool)
    .await
    .expect("insert product with RETURNING");

    assert_eq!(row.get::<String, _>("id"), "p456");
    assert_eq!(row.get::<String, _>("user_id"), "u123");
    assert_eq!(row.get::<String, _>("name"), "Widget");
}

#[tokio::test]
async fn delete_execute_reports_affected_rows() {
    let pool = setup_pool().await;

    sqlx::query("CREATE TABLE items (id TEXT PRIMARY KEY, name TEXT NOT NULL)")
        .execute(&pool)
        .await
        .expect("create items table");
    sqlx::query("INSERT INTO items (id, name) VALUES ('item1', 'Test')")
        .execute(&pool)
        .await
        .expect("insert item");

    let deleted = sqlx::query("DELETE FROM items WHERE id = $1")
        .bind("item1")
        .execute(&pool)
        .await
        .expect("delete item");
    assert_eq!(deleted.rows_affected(), 1);

    let deleted_again = sqlx::query("DELETE FROM items WHERE id = $1")
        .bind("item1")
        .execute(&pool)
        .await
        .expect("delete missing item");
    assert_eq!(deleted_again.rows_affected(), 0);
}
