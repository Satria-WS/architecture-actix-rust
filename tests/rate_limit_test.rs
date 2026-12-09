//! Rate limiting is exercised in its own test binary so the process-global
//! bucket map cannot be disturbed by other tests' traffic.

use actix_web::{http::header, test, web, App};
use serde::Deserialize;

use architecture_actix_rust::app;
use architecture_actix_rust::config::{db, AppState};
use architecture_actix_rust::middleware::SecurityHeaders;

mod common;

#[derive(Debug, Deserialize)]
struct Envelope {
    success: bool,
    message: String,
}

#[actix_web::test]
async fn repeated_login_attempts_are_rate_limited_with_retry_after() {
    let config = common::test_config_with_rate_limit(3);
    let pool = db::init_db("sqlite::memory:")
        .await
        .expect("in-memory pool");
    db::run_migrations(&pool).await.expect("migrations");
    let state = web::Data::new(AppState::new(pool, config.clone()));
    let app = test::init_service(
        App::new()
            .app_data(state)
            .wrap(SecurityHeaders)
            .configure(move |cfg| app::configure(cfg, config.as_ref())),
    )
    .await;

    for attempt in 1..=3 {
        let response = test::call_service(
            &app,
            test::TestRequest::post()
                .uri("/api/v1/auth/login")
                .set_json(serde_json::json!({
                    "email": "nobody@example.com",
                    "password": "WrongPassword123",
                }))
                .to_request(),
        )
        .await;

        assert_eq!(response.status(), 401, "attempt {attempt} should be a 401");
    }

    let limited = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/login")
            .set_json(serde_json::json!({
                "email": "nobody@example.com",
                "password": "WrongPassword123",
            }))
            .to_request(),
    )
    .await;

    assert_eq!(limited.status(), 429);
    let retry_after = limited
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .expect("Retry-After header");
    assert!(
        retry_after
            .parse::<u64>()
            .is_ok_and(|seconds| (1..=60).contains(&seconds)),
        "Retry-After should be 1-60 seconds, got {retry_after}"
    );

    let body: Envelope = test::read_body_json(limited).await;
    assert!(!body.success);
    assert_eq!(body.message, "Too many requests");
}
