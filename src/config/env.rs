use dotenvy::dotenv;

/// JWT issuer claim. Validated on every token decode so tokens minted by a
/// different service that happens to share the signing secret are rejected.
pub const ISSUER: &str = "architecture-actix-rust";

pub const DEFAULT_ACCESS_TOKEN_TTL_SECS: i64 = 60 * 60;
pub const DEFAULT_REFRESH_TOKEN_TTL_SECS: i64 = 30 * 24 * 60 * 60;
pub const DEFAULT_RATE_LIMIT_PER_MINUTE: u32 = 20;
pub const DEFAULT_MAX_JSON_BYTES: usize = 1_048_576;
pub const MIN_JWT_SECRET_LEN: usize = 32;
pub const MIN_PASSWORD_LEN: u64 = 8;
pub const MAX_PASSWORD_LEN: u64 = 128;

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub api_port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    pub cors_origins: Vec<String>,
    pub max_json_bytes: usize,
    pub access_token_ttl_secs: i64,
    pub refresh_token_ttl_secs: i64,
    pub rate_limit_per_minute: u32,
}

impl Config {
    pub fn load() -> Result<Self, String> {
        dotenv().ok();

        let host = optional_var("API_HOST").unwrap_or_else(|| "127.0.0.1".to_string());

        let api_port = required_var("API_PORT")?
            .parse::<u16>()
            .map_err(|error| format!("API_PORT must be a valid port: {error}"))?;

        let database_url = required_var("DATABASE_URL")?;

        let jwt_secret = required_var("JWT_SECRET")?.trim().to_string();

        if jwt_secret.len() < MIN_JWT_SECRET_LEN {
            return Err(format!(
                "JWT_SECRET must be at least {MIN_JWT_SECRET_LEN} characters"
            ));
        }

        let cors_origins = optional_var("CORS_ORIGINS")
            .unwrap_or_else(|| "http://localhost:3000".to_string())
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_string)
            .collect();

        let max_json_bytes = parse_var("MAX_JSON_BYTES", DEFAULT_MAX_JSON_BYTES)?;
        let access_token_ttl_secs =
            parse_var("ACCESS_TOKEN_TTL_SECS", DEFAULT_ACCESS_TOKEN_TTL_SECS)?;
        let refresh_token_ttl_secs =
            parse_var("REFRESH_TOKEN_TTL_SECS", DEFAULT_REFRESH_TOKEN_TTL_SECS)?;
        let rate_limit_per_minute =
            parse_var("RATE_LIMIT_PER_MINUTE", DEFAULT_RATE_LIMIT_PER_MINUTE)?;

        if access_token_ttl_secs <= 0 || refresh_token_ttl_secs <= 0 {
            return Err("Token lifetimes must be positive".to_string());
        }

        if refresh_token_ttl_secs <= access_token_ttl_secs {
            return Err("REFRESH_TOKEN_TTL_SECS must exceed ACCESS_TOKEN_TTL_SECS".to_string());
        }

        if rate_limit_per_minute == 0 {
            return Err("RATE_LIMIT_PER_MINUTE must be at least 1".to_string());
        }

        Ok(Config {
            host,
            api_port,
            database_url,
            jwt_secret,
            cors_origins,
            max_json_bytes,
            access_token_ttl_secs,
            refresh_token_ttl_secs,
            rate_limit_per_minute,
        })
    }

    pub fn jwt_secret_bytes(&self) -> &[u8] {
        self.jwt_secret.as_bytes()
    }
}

fn required_var(key: &str) -> Result<String, String> {
    std::env::var(key).map_err(|_| format!("{key} is not set; copy .env.example to .env"))
}

fn optional_var(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn parse_var<T>(key: &str, default: T) -> Result<T, String>
where
    T: std::str::FromStr + Copy,
{
    match optional_var(key) {
        None => Ok(default),
        Some(raw) => raw
            .parse::<T>()
            .map_err(|_| format!("{key} has an invalid value: {raw}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_secret_byte_view_matches_config() {
        let config = Config {
            host: "127.0.0.1".to_string(),
            api_port: 8080,
            database_url: "sqlite::memory:".to_string(),
            jwt_secret: "a".repeat(MIN_JWT_SECRET_LEN),
            cors_origins: Vec::new(),
            max_json_bytes: DEFAULT_MAX_JSON_BYTES,
            access_token_ttl_secs: DEFAULT_ACCESS_TOKEN_TTL_SECS,
            refresh_token_ttl_secs: DEFAULT_REFRESH_TOKEN_TTL_SECS,
            rate_limit_per_minute: DEFAULT_RATE_LIMIT_PER_MINUTE,
        };

        assert_eq!(config.jwt_secret_bytes().len(), MIN_JWT_SECRET_LEN);
        assert!(!config.cors_origins.contains(&"*".to_string()));
    }
}
