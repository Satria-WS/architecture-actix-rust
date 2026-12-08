use std::str::FromStr;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

pub type DbPool = sqlx::SqlitePool;

pub async fn init_db(database_url: &str) -> Result<DbPool, sqlx::Error> {
    let is_memory = database_url.contains("memory");
    let mut options = SqliteConnectOptions::from_str(database_url)?.foreign_keys(true);
    
    if !is_memory {
        options = options.create_if_missing(true);
    }

    let max_connections = if is_memory { 1 } else { 5 };

    SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await
}

pub async fn run_migrations(pool: &DbPool) -> Result<(), sqlx::migrate::MigrateError> {
    // SQLite memory database automatically enables foreign keys.
    // For production (NeonDB), foreign keys are enabled by default too.
    sqlx::migrate!("./migrations/sqlite").run(pool).await
}
