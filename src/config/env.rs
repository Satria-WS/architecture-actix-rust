use dotenvy::dotenv;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub api_port: u16,
    pub database_url: String,
}

impl Config {
    pub fn load() -> Result<Self, String> {
        dotenv().ok();

        let port = std::env::var("API_PORT").map_err(|_| "API_PORT not set in .env")?;
        let api_port: u16 = port
            .parse()
            .map_err(|e: std::num::ParseIntError| e.to_string())?;

        let db_url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL not set in .env")?;

        Ok(Config {
            api_port,
            database_url: db_url,
        })
    }
}
