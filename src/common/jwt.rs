use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::config::env::ISSUER;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    pub iss: String,
    pub role: String,
}

pub fn encode_access_token(
    secret: &[u8],
    user_id: &Uuid,
    role: &str,
    ttl_secs: i64,
) -> Result<String, AppError> {
    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        iat: now.max(0) as usize,
        exp: (now + ttl_secs).max(0) as usize,
        iss: ISSUER.to_string(),
        role: role.to_string(),
    };

    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret),
    )
    .map_err(|_| AppError::InternalError)
}

pub fn decode_access_token(secret: &[u8], token: &str) -> Result<Claims, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_required_spec_claims(&["exp", "iss", "sub"]);

    decode::<Claims>(token, &DecodingKey::from_secret(secret), &validation)
        .map(|data| data.claims)
        .map_err(|_| AppError::InvalidJwtToken)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"unit-test-secret-that-is-at-least-32-chars";

    #[test]
    fn round_trips_a_token_for_the_same_secret() {
        let user_id = Uuid::new_v4();
        let token = encode_access_token(SECRET, &user_id, "user", 3600).expect("token");
        let claims = decode_access_token(SECRET, &token).expect("claims");

        assert_eq!(claims.sub, user_id.to_string());
        assert_eq!(claims.iss, ISSUER);
        assert!(token.starts_with("eyJ"));
    }

    #[test]
    fn rejects_a_token_signed_with_another_secret() {
        let token = encode_access_token(SECRET, &Uuid::new_v4(), "user", 3600).expect("token");
        let error = decode_access_token(b"a-different-secret-that-is-32-chars!!", &token)
            .expect_err("must reject");

        assert!(matches!(error, AppError::InvalidJwtToken));
    }

    #[test]
    fn rejects_an_expired_token() {
        // jsonwebtoken allows 60s of clock leeway, so expire well past it.
        let token = encode_access_token(SECRET, &Uuid::new_v4(), "user", -120).expect("token");
        let error = decode_access_token(SECRET, &token).expect_err("must reject");

        assert!(matches!(error, AppError::InvalidJwtToken));
    }
}
