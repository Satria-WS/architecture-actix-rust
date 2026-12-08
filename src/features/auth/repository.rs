use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::config::db::DbPool;

pub const INSERT_USER_SQL: &str = r#"
INSERT INTO users (id, name, email, password_hash, role, created_at, updated_at)
VALUES ($1, $2, $3, $4, 'user', $5, $6)
RETURNING *
"#;

pub const SELECT_USER_BY_EMAIL_SQL: &str = r#"
SELECT * FROM users WHERE LOWER(email) LIKE LOWER($1) LIMIT 1
"#;

pub const SELECT_USER_BY_ID_SQL: &str = r#"
SELECT * FROM users WHERE id = $1 LIMIT 1
"#;

pub const DELETE_USER_SQL: &str = "DELETE FROM users WHERE id = $1";

#[derive(Debug, FromRow)]
pub struct UserEntity {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct NewUser {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub async fn create_user(pool: &DbPool, user: &NewUser) -> Result<UserEntity, sqlx::Error> {
    tracing::info!("Creating user with id={:?}, email={}", user.id, user.email);
    sqlx::query_as::<_, UserEntity>(INSERT_USER_SQL)
        .bind(user.id)
        .bind(user.name.as_str())
        .bind(user.email.as_str())
        .bind(user.password_hash.as_str())
        .bind(user.created_at)
        .bind(user.updated_at)
        .fetch_one(pool)
        .await
}

pub async fn find_by_email(pool: &DbPool, email: &str) -> Result<Option<UserEntity>, sqlx::Error> {
    sqlx::query_as::<_, UserEntity>(SELECT_USER_BY_EMAIL_SQL)
        .bind(email)
        .fetch_optional(pool)
        .await
}

pub async fn find_by_id(pool: &DbPool, id: Uuid) -> Result<Option<UserEntity>, sqlx::Error> {
    sqlx::query_as::<_, UserEntity>(SELECT_USER_BY_ID_SQL)
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn delete_user(pool: &DbPool, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(DELETE_USER_SQL).bind(id).execute(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_uses_portable_placeholders_and_returning() {
        assert!(INSERT_USER_SQL.contains("$1"));
        assert!(INSERT_USER_SQL.contains("RETURNING *"));
        assert!(!INSERT_USER_SQL.to_lowercase().contains("autoincrement"));
    }

    #[test]
    fn email_lookup_is_case_insensitive() {
        assert!(SELECT_USER_BY_EMAIL_SQL.contains("LOWER(email)"));
        assert!(SELECT_USER_BY_EMAIL_SQL.contains("LOWER($1)"));
    }
}
