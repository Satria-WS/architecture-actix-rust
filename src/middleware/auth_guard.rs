use std::future::Future;
use std::pin::Pin;

use actix_web::http::header::AUTHORIZATION;
use actix_web::{dev::Payload, FromRequest, HttpRequest};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::common::jwt::decode_access_token;
use crate::config::state::{state_from, AppStateData};
use crate::features::auth::repository as auth_repository;

/// An authenticated caller. `sub` is parsed into a `Uuid` once, in the
/// extractor, so handlers never repeat that conversion.
#[derive(Debug, Clone, Copy)]
pub struct AuthUser {
    pub sub: Uuid,
    pub role: AuthRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthRole {
    User,
    Admin,
}

impl AuthRole {
    fn from_claim(claim: &str) -> Self {
        if claim.eq_ignore_ascii_case("admin") {
            Self::Admin
        } else {
            Self::User
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AdminUser {
    pub sub: Uuid,
}

impl AuthUser {
    fn extract(req: &HttpRequest) -> Result<Self, AppError> {
        let state = state_from(req)?;

        let header = req
            .headers()
            .get(AUTHORIZATION)
            .ok_or(AppError::AuthenticationRequired)?;

        let value = header.to_str().map_err(|_| AppError::InvalidJwtToken)?;
        let (scheme, token) = value.split_once(' ').ok_or(AppError::InvalidJwtToken)?;

        if !scheme.eq_ignore_ascii_case("bearer") || token.trim().is_empty() {
            return Err(AppError::InvalidJwtToken);
        }

        let claims = decode_access_token(state.config.jwt_secret_bytes(), token.trim())?;
        let sub = Uuid::parse_str(&claims.sub).map_err(|_| AppError::InvalidJwtToken)?;

        Ok(AuthUser {
            sub,
            role: AuthRole::from_claim(&claims.role),
        })
    }
}

impl FromRequest for AuthUser {
    type Error = AppError;
    type Future = std::future::Ready<Result<Self, AppError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        std::future::ready(Self::extract(req))
    }
}

impl FromRequest for AdminUser {
    type Error = AppError;
    type Future = Pin<Box<dyn Future<Output = Result<Self, AppError>>>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let auth = AuthUser::extract(req);
        let state = req.app_data::<AppStateData>().cloned();

        Box::pin(async move {
            let auth = auth?;

            // The role is re-read from the database on every admin request so a
            // demotion takes effect immediately instead of at token expiry.
            let state = state.ok_or(AppError::InternalError)?;
            let entity = auth_repository::find_by_id(&state.pool, auth.sub)
                .await?
                .ok_or(AppError::AuthenticationRequired)?;

            if entity.role.eq_ignore_ascii_case("admin") {
                Ok(AdminUser { sub: auth.sub })
            } else {
                Err(AppError::Forbidden)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_roles_are_never_admin() {
        assert_eq!(AuthRole::from_claim("ADMIN"), AuthRole::Admin);
        assert_eq!(AuthRole::from_claim("admin"), AuthRole::Admin);
        assert_eq!(AuthRole::from_claim("user"), AuthRole::User);
        assert_eq!(AuthRole::from_claim("superuser"), AuthRole::User);
        assert_eq!(AuthRole::from_claim(""), AuthRole::User);
    }
}
