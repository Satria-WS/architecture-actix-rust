use dotenvy::dotenv;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub api_port: u16,
    pub database_url: String,
    pub jwt_secret: String,
}

impl Config {
    pub fn load() -> Result<Self, String> {
        dotenv().ok();

        let port = std::env::var("API_PORT").map_err(|_| "API_PORT not set in .env")?;
        let api_port: u16 = port
            .parse()
            .map_err(|e: std::num::ParseIntError| e.to_string())?;

        let db_url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL not set in .env")?;
        let jwt_secret = std::env::var("JWT_SECRET").map_err(|_| "JWT_SECRET not set in .env")?;
        let jwt_secret = jwt_secret.trim().to_string();

        if jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 characters".to_string());
        }

        Ok(Config {
            api_port,
            database_url: db_url,
            jwt_secret,
        })
    }
}
