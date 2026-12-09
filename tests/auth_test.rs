use actix_web::{test, web, App};
use serde::Deserialize;
use uuid::Uuid;

use architecture_actix_rust::app;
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
    expires_in: i64,
    user: UserData,
}

#[derive(Debug, Deserialize)]
struct UserData {
    id: Uuid,
    email: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct HealthData {
    status: String,
}

/// Build an app plus a handle to its pool (for direct SQL assertions).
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

#[actix_web::test]
async fn health_malformed_json_and_unknown_route_use_the_json_envelope() {
    test_app!(app, _pool);

    let health_req = test::TestRequest::get().uri("/api/v1/health").to_request();
    let health_resp = test::call_service(&app, health_req).await;
    assert!(health_resp.status().is_success());
    let health: Envelope<HealthData> = test::read_body_json(health_resp).await;
    assert!(health.success);
    assert_eq!(health.data.expect("health data").status, "ok");

    let bad_json = test::TestRequest::post()
        .uri("/api/v1/auth/login")
        .insert_header(("content-type", "application/json"))
        .set_payload("{")
        .to_request();
    let bad_resp = test::call_service(&app, bad_json).await;
    assert_eq!(bad_resp.status(), 400);
    let bad: Envelope<serde_json::Value> = test::read_body_json(bad_resp).await;
    assert!(!bad.success);
    assert!(bad.errors.is_some());

    let missing = test::TestRequest::get().uri("/api/v1/missing").to_request();
    let missing_resp = test::call_service(&app, missing).await;
    assert_eq!(missing_resp.status(), 404);
    let missing_body: Envelope<serde_json::Value> = test::read_body_json(missing_resp).await;
    assert!(!missing_body.success);
    assert!(!missing_body.message.is_empty());
}

#[actix_web::test]
async fn register_login_and_me() {
    test_app!(app, _pool);
    let email = format!("user-{}@example.com", Uuid::new_v4());
    let password = "TestPassword123";

    let register = test::TestRequest::post()
        .uri("/api/v1/auth/register")
        .set_json(serde_json::json!({
            "name": "Ada Lovelace",
            "email": email,
            "password": password,
        }))
        .to_request();
    let register_resp = test::call_service(&app, register).await;
    assert_eq!(register_resp.status(), 201);
    let registered: Envelope<AuthData> = test::read_body_json(register_resp).await;
    assert!(registered.success);
    let registered = registered.data.expect("register data");
    assert_eq!(registered.user.email, email);
    assert_eq!(registered.user.name, "Ada Lovelace");
    assert!(!registered.token.is_empty());
    assert_eq!(registered.refresh_token.len(), 64);
    assert!(registered.expires_in > 0);

    let login = test::TestRequest::post()
        .uri("/api/v1/auth/login")
        .set_json(serde_json::json!({
            "email": email,
            "password": password,
        }))
        .to_request();
    let login_resp = test::call_service(&app, login).await;
    assert!(login_resp.status().is_success());
    let logged_in: Envelope<AuthData> = test::read_body_json(login_resp).await;
    let logged_in = logged_in.data.expect("login data");
    assert_eq!(logged_in.user.id, registered.user.id);

    let me = test::TestRequest::get()
        .uri("/api/v1/auth/me")
        .insert_header(("authorization", format!("Bearer {}", logged_in.token)))
        .to_request();
    let me_resp = test::call_service(&app, me).await;
    assert!(me_resp.status().is_success());
    let me_body: Envelope<UserData> = test::read_body_json(me_resp).await;
    assert!(me_body.success);
    let me_user = me_body.data.expect("me data");
    assert_eq!(me_user.id, registered.user.id);
    assert_eq!(me_user.email, email);
}

#[actix_web::test]
async fn registration_normalizes_email_case_and_whitespace() {
    test_app!(app, _pool);
    let unique = Uuid::new_v4();
    let mixed_case = format!("  Mixed-{unique}@Example.COM ");

    let register = test::TestRequest::post()
        .uri("/api/v1/auth/register")
        .set_json(serde_json::json!({
            "name": "Mixed Case",
            "email": mixed_case,
            "password": "TestPassword123",
        }))
        .to_request();
    let response = test::call_service(&app, register).await;
    assert_eq!(response.status(), 201);
    let body: Envelope<AuthData> = test::read_body_json(response).await;
    let body = body.data.expect("register data");
    assert_eq!(body.user.email, format!("mixed-{unique}@example.com"));

    // The stored lowercase address is used for login, with a case variant.
    let login = test::TestRequest::post()
        .uri("/api/v1/auth/login")
        .set_json(serde_json::json!({
            "email": format!("MIXED-{unique}@EXAMPLE.com"),
            "password": "TestPassword123",
        }))
        .to_request();
    let login_resp = test::call_service(&app, login).await;
    assert!(login_resp.status().is_success());
}
