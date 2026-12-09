//! Security and API-contract regression tests.
//!
//! Every response the API can produce — including extractor failures, auth
//! failures and unsupported methods — must use the JSON envelope and the
//! correct status code.

use actix_web::{http::header, test, web, App};
use chrono::Utc;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::Deserialize;
use uuid::Uuid;

use architecture_actix_rust::app;
use architecture_actix_rust::common::jwt::Claims;
use architecture_actix_rust::config::{db, AppState};
use architecture_actix_rust::middleware::SecurityHeaders;

mod common;

#[derive(Debug, Deserialize)]
struct Envelope<T> {
    success: bool,
    message: String,
    data: Option<T>,
    errors: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct AuthData {
    token: String,
    refresh_token: String,
    user: UserData,
}

#[derive(Debug, Deserialize)]
struct UserData {
    email: String,
}

macro_rules! test_app {
    ($app:ident, $pool:ident) => {
        let config = common::test_config();
        let $pool = db::init_db("sqlite::memory:")
            .await
            .expect("in-memory pool");
        db::run_migrations(&$pool).await.expect("migrations");
        let state = web::Data::new(AppState::new($pool.clone(), config.clone()));
        let $app = test::init_service(
            App::new()
                .app_data(state)
                .wrap(SecurityHeaders)
                .configure(move |cfg| app::configure(cfg, config.as_ref())),
        )
        .await;
    };
}

/// Register a fresh user and return the session.
macro_rules! register {
    ($app:expr) => {{
        let email = format!("user-{}@example.com", Uuid::new_v4());
        let response = test::call_service(
            &$app,
            test::TestRequest::post()
                .uri("/api/v1/auth/register")
                .set_json(serde_json::json!({
                    "name": "Security Tester",
                    "email": email,
                    "password": "TestPassword123",
                }))
                .to_request(),
        )
        .await;
        assert_eq!(response.status(), 201);
        let body: Envelope<AuthData> = test::read_body_json(response).await;
        body.data.expect("register data")
    }};
}

fn sign_token(secret: &str, issuer: &str, expires_at: i64) -> String {
    let claims = Claims {
        sub: Uuid::new_v4().to_string(),
        exp: expires_at as usize,
        iat: Utc::now().timestamp() as usize,
        iss: issuer.to_string(),
        role: "user".to_string(),
    };

    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .expect("token")
}

#[actix_web::test]
async fn invalid_query_parameters_return_the_json_envelope() {
    test_app!(app, _pool);
    let auth = format!("Bearer {}", register!(app).token);

    for uri in [
        "/api/v1/products?limit=abc",
        "/api/v1/products?limit=0",
        "/api/v1/products?limit=101",
        "/api/v1/products?page=abc",
        "/api/v1/products?sort=bogus",
        "/api/v1/products?status=bogus",
    ] {
        let response = test::call_service(
            &app,
            test::TestRequest::get()
                .uri(uri)
                .insert_header(("authorization", auth.clone()))
                .to_request(),
        )
        .await;

        assert_eq!(response.status(), 400, "{uri} should be a 400");
        assert!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.starts_with("application/json")),
            "{uri} must return JSON"
        );

        let body: Envelope<serde_json::Value> = test::read_body_json(response).await;
        assert!(!body.success, "{uri} must report failure");
        assert!(body.errors.is_some(), "{uri} must include error details");
    }
}

#[actix_web::test]
async fn wrong_password_is_401_with_www_authenticate() {
    test_app!(app, _pool);
    let user = register!(app);

    let response = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/login")
            .set_json(serde_json::json!({
                "email": user.user.email,
                "password": "DefinitelyWrongPassword",
            }))
            .to_request(),
    )
    .await;

    assert_eq!(response.status(), 401);
    assert_eq!(
        response
            .headers()
            .get(header::WWW_AUTHENTICATE)
            .and_then(|value| value.to_str().ok()),
        Some("Bearer")
    );

    let body: Envelope<serde_json::Value> = test::read_body_json(response).await;
    assert_eq!(body.message, "Invalid credentials");
}

#[actix_web::test]
async fn authorization_scheme_is_case_insensitive_but_must_be_bearer() {
    test_app!(app, _pool);
    let user = register!(app);

    let lowercase = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/auth/me")
            .insert_header(("authorization", format!("bearer {}", user.token)))
            .to_request(),
    )
    .await;
    assert_eq!(lowercase.status(), 200);

    let wrong_scheme = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/auth/me")
            .insert_header(("authorization", format!("Basic {}", user.token)))
            .to_request(),
    )
    .await;
    assert_eq!(wrong_scheme.status(), 401);

    let no_token = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/auth/me")
            .insert_header(("authorization", "Bearer"))
            .to_request(),
    )
    .await;
    assert_eq!(no_token.status(), 401);
}

#[actix_web::test]
async fn expired_and_foreign_tokens_are_rejected() {
    test_app!(app, _pool);

    let expired = sign_token(
        common::TEST_JWT_SECRET,
        "architecture-actix-rust",
        Utc::now().timestamp() - 120,
    );
    let expired_response = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/auth/me")
            .insert_header(("authorization", format!("Bearer {expired}")))
            .to_request(),
    )
    .await;
    assert_eq!(expired_response.status(), 401);

    let foreign = sign_token(
        common::TEST_JWT_SECRET,
        "some-other-service",
        Utc::now().timestamp() + 3600,
    );
    let foreign_response = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/auth/me")
            .insert_header(("authorization", format!("Bearer {foreign}")))
            .to_request(),
    )
    .await;
    assert_eq!(foreign_response.status(), 401);
}

#[actix_web::test]
async fn invalid_uuid_paths_do_not_leak_parser_internals() {
    test_app!(app, _pool);
    let auth = format!("Bearer {}", register!(app).token);

    let response = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/products/not-a-uuid")
            .insert_header(("authorization", auth))
            .to_request(),
    )
    .await;

    assert_eq!(response.status(), 400);
    let body: Envelope<serde_json::Value> = test::read_body_json(response).await;
    assert_eq!(body.message, "Invalid identifier format");
    assert!(!body.message.contains("character"));
}

#[actix_web::test]
async fn unsupported_methods_return_the_json_envelope() {
    test_app!(app, _pool);
    let auth = format!("Bearer {}", register!(app).token);

    let response = test::call_service(
        &app,
        test::TestRequest::patch()
            .uri("/api/v1/products")
            .insert_header(("authorization", auth))
            .to_request(),
    )
    .await;

    assert_eq!(response.status(), 405);
    let body: Envelope<serde_json::Value> = test::read_body_json(response).await;
    assert!(!body.success);
    assert_eq!(body.message, "Method not allowed for this resource");
}

#[actix_web::test]
async fn unknown_routes_stay_json_404() {
    test_app!(app, _pool);

    let response = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/products/a/b/c")
            .to_request(),
    )
    .await;

    assert_eq!(response.status(), 404);
    let body: Envelope<serde_json::Value> = test::read_body_json(response).await;
    assert_eq!(body.message, "Resource not found");
}

#[actix_web::test]
async fn auth_responses_are_marked_non_cacheable() {
    test_app!(app, _pool);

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

    assert_eq!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok()),
        Some("no-store")
    );
}

#[actix_web::test]
async fn refresh_tokens_rotate_and_logout_revokes_them() {
    test_app!(app, _pool);
    let session = register!(app);

    let refreshed = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/refresh")
            .set_json(serde_json::json!({ "refresh_token": session.refresh_token }))
            .to_request(),
    )
    .await;
    assert_eq!(refreshed.status(), 200);
    let refreshed: Envelope<AuthData> = test::read_body_json(refreshed).await;
    let refreshed = refreshed.data.expect("refreshed session");

    assert_ne!(refreshed.refresh_token, session.refresh_token);

    // The new access token is usable.
    let me = test::call_service(
        &app,
        test::TestRequest::get()
            .uri("/api/v1/auth/me")
            .insert_header(("authorization", format!("Bearer {}", refreshed.token)))
            .to_request(),
    )
    .await;
    assert_eq!(me.status(), 200);

    // The rotated-away token cannot be reused.
    let replay = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/refresh")
            .set_json(serde_json::json!({ "refresh_token": session.refresh_token }))
            .to_request(),
    )
    .await;
    assert_eq!(replay.status(), 401);

    // Logout revokes the live refresh token.
    let logout = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/logout")
            .set_json(serde_json::json!({ "refresh_token": refreshed.refresh_token }))
            .to_request(),
    )
    .await;
    assert_eq!(logout.status(), 204);

    let after_logout = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/refresh")
            .set_json(serde_json::json!({ "refresh_token": refreshed.refresh_token }))
            .to_request(),
    )
    .await;
    assert_eq!(after_logout.status(), 401);
}

#[actix_web::test]
async fn demoted_admins_lose_access_immediately() {
    test_app!(app, pool);
    let email = format!("admin-{}@example.com", Uuid::new_v4());

    let registered: Envelope<AuthData> = test::read_body_json(
        test::call_service(
            &app,
            test::TestRequest::post()
                .uri("/api/v1/auth/register")
                .set_json(serde_json::json!({
                    "name": "Admin Candidate",
                    "email": email,
                    "password": "TestPassword123",
                }))
                .to_request(),
        )
        .await,
    )
    .await;
    assert!(registered.success);

    sqlx::query("UPDATE users SET role = 'admin' WHERE email = $1")
        .bind(&email)
        .execute(&pool)
        .await
        .expect("promote to admin");

    let admin_token: Envelope<AuthData> = test::read_body_json(
        test::call_service(
            &app,
            test::TestRequest::post()
                .uri("/api/v1/auth/login")
                .set_json(serde_json::json!({
                    "email": email,
                    "password": "TestPassword123",
                }))
                .to_request(),
        )
        .await,
    )
    .await;
    let admin_token = admin_token.data.expect("admin session").token;

    // The admin claim is valid and the guard runs the handler (404 = no such product).
    let allowed = test::call_service(
        &app,
        test::TestRequest::delete()
            .uri("/api/v1/admin/products/00000000-0000-0000-0000-000000000000")
            .insert_header(("authorization", format!("Bearer {admin_token}")))
            .to_request(),
    )
    .await;
    assert_eq!(allowed.status(), 404);

    // Demotion applies even though the token still says "admin".
    sqlx::query("UPDATE users SET role = 'user' WHERE email = $1")
        .bind(&email)
        .execute(&pool)
        .await
        .expect("demote admin");

    let denied = test::call_service(
        &app,
        test::TestRequest::delete()
            .uri("/api/v1/admin/products/00000000-0000-0000-0000-000000000000")
            .insert_header(("authorization", format!("Bearer {admin_token}")))
            .to_request(),
    )
    .await;
    assert_eq!(denied.status(), 403);
}

#[actix_web::test]
async fn oversized_passwords_and_blank_names_are_rejected() {
    test_app!(app, _pool);

    let long_password = "a".repeat(129);
    let response = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/auth/register")
            .set_json(serde_json::json!({
                "name": "Long Password",
                "email": format!("long-{}@example.com", Uuid::new_v4()),
                "password": long_password,
            }))
            .to_request(),
    )
    .await;
    assert_eq!(response.status(), 400);

    let auth = format!("Bearer {}", register!(app).token);
    let blank_name = test::call_service(
        &app,
        test::TestRequest::post()
            .uri("/api/v1/products")
            .insert_header(("authorization", auth))
            .set_json(serde_json::json!({
                "name": "     ",
                "price": 1.0,
                "description": "blank name",
            }))
            .to_request(),
    )
    .await;
    assert_eq!(blank_name.status(), 400);
}
