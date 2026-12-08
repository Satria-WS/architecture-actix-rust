use serde::{Deserialize, Serialize};

pub const TOKEN_TTL_SECS: i64 = 7 * 24 * 60 * 60;

pub fn jwt_secret() -> Result<Vec<u8>, &'static str> {
    let secret = std::env::var("JWT_SECRET").map_err(|_| "JWT_SECRET not set")?;
    let secret = secret.trim();

    if secret.len() < 32 {
        return Err("JWT_SECRET must be at least 32 characters");
    }

    Ok(secret.as_bytes().to_vec())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    pub role: String,
}
