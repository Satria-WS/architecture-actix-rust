use std::str::FromStr;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

// Single switch point for the database driver.
// Development: sqlx::SqlitePool ; Production (NeonDB): sqlx::PgPool
pub type DbPool = sqlx::SqlitePool;

pub async fn init_db(database_url: &str) -> Result<DbPool, sqlx::Error> {
    let is_memory = database_url.contains("memory");
    let mut options = SqliteConnectOptions::from_str(database_url)?.foreign_keys(true);

    if !is_memory {
        options = options.create_if_missing(true);
    }

    // A pooled in-memory database needs one connection so every query sees the same schema.
    let max_connections = if is_memory { 1 } else { 5 };

    SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await
}

pub async fn run_migrations(pool: &DbPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations/sqlite").run(pool).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pool_enables_foreign_keys() {
        let pool = init_db("sqlite::memory:").await.expect("pool");
        let enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&pool)
            .await
            .expect("pragma");
        assert_eq!(enabled, 1);
    }
}
