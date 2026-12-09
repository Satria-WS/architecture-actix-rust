use std::sync::Arc;

use actix_web::{web, HttpRequest};

use crate::common::error::AppError;
use crate::config::db::DbPool;

/// Shared, immutable-per-process application state.
///
/// Handlers and extractors read the pool and configuration from here instead of
/// reading process environment variables per request.
#[derive(Clone)]
pub struct AppState {
    pub pool: DbPool,
    pub config: Arc<crate::config::Config>,
}

impl AppState {
    pub fn new(pool: DbPool, config: Arc<crate::config::Config>) -> Self {
        Self { pool, config }
    }
}

pub type AppStateData = web::Data<AppState>;

/// Borrow the shared state from a request, failing closed when it is missing.
pub fn state_from(req: &HttpRequest) -> Result<&AppState, AppError> {
    req.app_data::<AppStateData>()
        .map(|data| data.get_ref())
        .ok_or(AppError::InternalError)
}
