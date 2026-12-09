//! Shared helpers for the integration tests.
//!
//! Every test drives a real `actix_web` service backed by an in-memory SQLite
//! database with the production migrations applied.

#![allow(dead_code)]

use std::sync::Arc;

use architecture_actix_rust::config::Config;

pub const TEST_JWT_SECRET: &str = "integration-test-secret-that-is-at-least-32-chars";

pub fn test_config() -> Arc<Config> {
    Arc::new(Config {
        host: "127.0.0.1".to_string(),
        api_port: 8080,
        database_url: "sqlite::memory:".to_string(),
        jwt_secret: TEST_JWT_SECRET.to_string(),
        cors_origins: vec!["http://localhost:3000".to_string()],
        max_json_bytes: 1_048_576,
        access_token_ttl_secs: 3600,
        refresh_token_ttl_secs: 30 * 24 * 60 * 60,
        // High enough that unrelated tests never trip the limiter; the
        // dedicated rate-limit test builds its own config.
        rate_limit_per_minute: 10_000,
    })
}

pub fn test_config_with_rate_limit(rate_limit_per_minute: u32) -> Arc<Config> {
    let mut config = (*test_config()).clone();
    config.rate_limit_per_minute = rate_limit_per_minute;
    Arc::new(config)
}
