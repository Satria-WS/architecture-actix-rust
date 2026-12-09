use std::collections::HashMap;
use std::future::{ready, Ready};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use actix_web::dev::Payload;
use actix_web::{FromRequest, HttpRequest};

use crate::common::error::AppError;
use crate::config::state::state_from;

/// Sliding-window bucket for one client key.
#[derive(Debug, Clone, Copy)]
struct Bucket {
    window_start: Instant,
    requests: u32,
}

/// Hard cap on tracked keys so a flood of distinct addresses cannot grow the
/// map without bound; stale windows are evicted once the cap is reached.
const MAX_TRACKED_KEYS: usize = 10_000;

static BUCKETS: OnceLock<Mutex<HashMap<String, Bucket>>> = OnceLock::new();

pub struct RateLimitGuard;

impl RateLimitGuard {
    fn check(key: &str, limit: u32, now: Instant) -> Result<(), AppError> {
        let window = Duration::from_secs(60);
        let buckets = BUCKETS.get_or_init(|| Mutex::new(HashMap::new()));
        let mut buckets = buckets.lock().map_err(|_| AppError::InternalError)?;

        if buckets.len() >= MAX_TRACKED_KEYS {
            buckets.retain(|_, bucket| now.duration_since(bucket.window_start) < window);
        }

        let bucket = buckets.entry(key.to_string()).or_insert(Bucket {
            window_start: now,
            requests: 0,
        });

        if now.duration_since(bucket.window_start) >= window {
            *bucket = Bucket {
                window_start: now,
                requests: 0,
            };
        }

        if bucket.requests >= limit {
            let elapsed = now.duration_since(bucket.window_start).as_secs();
            return Err(AppError::TooManyRequests {
                retry_after_secs: window.as_secs().saturating_sub(elapsed).max(1),
            });
        }

        bucket.requests += 1;
        Ok(())
    }
}

impl FromRequest for RateLimitGuard {
    type Error = AppError;
    type Future = Ready<Result<Self, AppError>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let state = match state_from(req) {
            Ok(state) => state,
            Err(error) => return ready(Err(error)),
        };

        let key = req
            .connection_info()
            .realip_remote_addr()
            .unwrap_or("unknown")
            .to_string();

        ready(
            match Self::check(&key, state.config.rate_limit_per_minute, Instant::now()) {
                Ok(()) => Ok(RateLimitGuard),
                Err(error) => Err(error),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_requests_up_to_the_limit_then_reports_retry_after() {
        let key = format!("test-{}", uuid::Uuid::new_v4());
        let now = Instant::now();

        for _ in 0..3 {
            assert!(RateLimitGuard::check(&key, 3, now).is_ok());
        }

        match RateLimitGuard::check(&key, 3, now) {
            Err(AppError::TooManyRequests { retry_after_secs }) => {
                assert!((1..=60).contains(&retry_after_secs));
            }
            other => panic!("expected rate limit error, got {other:?}"),
        }
    }

    #[test]
    fn the_window_resets_after_a_minute() {
        let key = format!("test-{}", uuid::Uuid::new_v4());
        let start = Instant::now();

        assert!(RateLimitGuard::check(&key, 1, start).is_ok());
        assert!(RateLimitGuard::check(&key, 1, start).is_err());

        let later = start + Duration::from_secs(61);
        assert!(RateLimitGuard::check(&key, 1, later).is_ok());
    }
}
