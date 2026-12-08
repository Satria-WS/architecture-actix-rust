use std::future::{ready, Ready};

use actix_web::http::header::AUTHORIZATION;
use actix_web::{dev::Payload, FromRequest, HttpRequest};
use jsonwebtoken::{decode, DecodingKey, Validation};

use crate::common::error::AppError;
use crate::common::jwt::{jwt_secret, Claims};

#[derive(Debug)]
pub struct AuthUser {
    pub sub: String,
    pub role: String,
}

#[derive(Debug)]
pub struct AdminUser {
    pub sub: String,
}

impl FromRequest for AdminUser {
    type Error = AppError;
    type Future = Ready<Result<Self, AppError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        ready(match AuthUser::extract(req) {
            Ok(user) => {
                if user.role.eq_ignore_ascii_case("admin") {
                    Ok(AdminUser { sub: user.sub })
                } else {
                    Err(AppError::Forbidden)
                }
            }
            Err(error) => Err(error),
        })
    }
}

impl AuthUser {
    fn extract(req: &HttpRequest) -> Result<Self, AppError> {
        let header = req
            .headers()
            .get(AUTHORIZATION)
            .ok_or(AppError::AuthenticationRequired)?;

        let value = header.to_str().map_err(|_| AppError::InvalidJwtToken)?;

        let token = value.strip_prefix("Bearer ").ok_or_else(|| {
            AppError::BadRequest(
                "Invalid Authorization header format. Expected 'Bearer <token>'".to_string(),
            )
        })?;

        let secret = jwt_secret().map_err(|_| AppError::InternalError)?;
        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(&secret),
            &Validation::default(),
        )
        .map_err(|_| AppError::InvalidJwtToken)?;

        Ok(AuthUser {
            sub: data.claims.sub,
            role: data.claims.role,
        })
    }
}

impl FromRequest for AuthUser {
    type Error = AppError;
    type Future = Ready<Result<Self, AppError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        ready(Self::extract(req))
    }
}
