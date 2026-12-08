use std::collections::HashMap;
use std::future::{ready, Ready};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use actix_web::dev::Payload;
use actix_web::{FromRequest, HttpRequest};

use crate::common::error::AppError;

static REQUESTS: std::sync::OnceLock<Mutex<HashMap<String, (Instant, u32)>>> =
    std::sync::OnceLock::new();

#[derive(Debug)]
pub struct RateLimitGuard;

impl FromRequest for RateLimitGuard {
    type Error = AppError;
    type Future = Ready<Result<Self, AppError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let now = Instant::now();
        let window = Duration::from_secs(60);
        let key = req
            .connection_info()
            .realip_remote_addr()
            .unwrap_or("unknown")
            .to_string();
        let map = REQUESTS.get_or_init(|| Mutex::new(HashMap::new()));

        let result = map.lock().map(|mut entries| {
            let entry = entries.entry(key).or_insert((now, 0));
            if now.duration_since(entry.0) >= window {
                *entry = (now, 1);
                true
            } else if entry.1 < 20 {
                entry.1 += 1;
                true
            } else {
                false
            }
        });

        ready(match result {
            Ok(true) => Ok(RateLimitGuard),
            Ok(false) => Err(AppError::TooManyRequests),
            Err(_) => Err(AppError::InternalError),
        })
    }
}
