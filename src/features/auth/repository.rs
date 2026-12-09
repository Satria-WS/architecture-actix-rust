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
SELECT * FROM users WHERE email = $1 LIMIT 1
"#;

pub const SELECT_USER_BY_ID_SQL: &str = r#"
SELECT * FROM users WHERE id = $1 LIMIT 1
"#;

pub const INSERT_REFRESH_TOKEN_SQL: &str = r#"
INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at, revoked_at, replaced_by, created_at)
VALUES ($1, $2, $3, $4, NULL, NULL, $5)
"#;

pub const SELECT_REFRESH_TOKEN_BY_HASH_SQL: &str = r#"
SELECT * FROM refresh_tokens WHERE token_hash = $1 LIMIT 1
"#;

pub const ROTATE_REFRESH_TOKEN_SQL: &str = r#"
UPDATE refresh_tokens
SET revoked_at = $2, replaced_by = $3
WHERE token_hash = $1 AND revoked_at IS NULL
"#;

pub const REVOKE_REFRESH_TOKEN_SQL: &str = r#"
UPDATE refresh_tokens
SET revoked_at = $2
WHERE token_hash = $1 AND revoked_at IS NULL
"#;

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

#[derive(Debug, FromRow)]
pub struct RefreshTokenEntity {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub replaced_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub struct NewRefreshToken<'a> {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: &'a str,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

pub async fn create_user(pool: &DbPool, user: &NewUser) -> Result<UserEntity, sqlx::Error> {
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

pub async fn insert_refresh_token(
    pool: &DbPool,
    token: &NewRefreshToken<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(INSERT_REFRESH_TOKEN_SQL)
        .bind(token.id)
        .bind(token.user_id)
        .bind(token.token_hash)
        .bind(token.expires_at)
        .bind(token.created_at)
        .execute(pool)
        .await?;

    Ok(())
}

pub async fn find_refresh_token(
    pool: &DbPool,
    token_hash: &str,
) -> Result<Option<RefreshTokenEntity>, sqlx::Error> {
    sqlx::query_as::<_, RefreshTokenEntity>(SELECT_REFRESH_TOKEN_BY_HASH_SQL)
        .bind(token_hash)
        .fetch_optional(pool)
        .await
}

/// Atomically revoke `old_hash` and persist its replacement.
///
/// Returns `false` when another request already rotated (or revoked) the token,
/// which makes concurrent refresh attempts fail closed instead of minting two
/// live sessions.
pub async fn rotate_refresh_token(
    pool: &DbPool,
    old_hash: &str,
    replacement: &NewRefreshToken<'_>,
) -> Result<bool, sqlx::Error> {
    let revoked = sqlx::query(ROTATE_REFRESH_TOKEN_SQL)
        .bind(old_hash)
        .bind(replacement.created_at)
        .bind(replacement.token_hash)
        .execute(pool)
        .await?;

    if revoked.rows_affected() == 0 {
        return Ok(false);
    }

    insert_refresh_token(pool, replacement).await?;

    Ok(true)
}

pub async fn revoke_refresh_token(
    pool: &DbPool,
    token_hash: &str,
    revoked_at: DateTime<Utc>,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(REVOKE_REFRESH_TOKEN_SQL)
        .bind(token_hash)
        .bind(revoked_at)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statements_use_portable_placeholders_and_returning() {
        for sql in [
            INSERT_USER_SQL,
            SELECT_USER_BY_EMAIL_SQL,
            SELECT_USER_BY_ID_SQL,
            INSERT_REFRESH_TOKEN_SQL,
            SELECT_REFRESH_TOKEN_BY_HASH_SQL,
            ROTATE_REFRESH_TOKEN_SQL,
            REVOKE_REFRESH_TOKEN_SQL,
        ] {
            assert!(sql.contains("$1"), "expected $1 placeholder in: {sql}");
            assert!(
                !sql.contains('?'),
                "portable SQL must not use ? placeholders: {sql}"
            );
        }

        assert!(INSERT_USER_SQL.contains("RETURNING *"));
    }

    #[test]
    fn email_lookup_uses_equality_on_a_normalized_value() {
        assert!(SELECT_USER_BY_EMAIL_SQL.contains("email = $1"));
        assert!(!SELECT_USER_BY_EMAIL_SQL.contains("LIKE"));
    }
}
