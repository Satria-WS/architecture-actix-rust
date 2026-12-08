/// End-to-end Products API tests: exercises the real HTTP -> handler -> service ->
/// repository path against an in-memory SQLite database (via migrations).
///
/// Unlike tests/products_test.rs (which uses raw SQL and bypasses the repository
/// layer), these tests drive the actual route handlers so repository query bugs
/// (e.g. fetch_one on a statement that returns no rows) are caught.
use actix_web::{test, web, App};
use serde::Deserialize;
use uuid::Uuid;

use architecture_actix_rust::app;
use architecture_actix_rust::config::db;

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct Envelope<T> {
    success: bool,
    message: String,
    data: Option<T>,
    errors: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct AuthData {
    token: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct ProductData {
    id: String,
    user_id: String,
    name: String,
    price: f64,
    status: String,
}

macro_rules! setup_app {
    () => {{
        dotenvy::dotenv().ok();
        let pool = db::init_db("sqlite::memory:")
            .await
            .expect("in-memory pool");
        db::run_migrations(&pool).await.expect("migrations");
        test::init_service(
            App::new()
                .app_data(web::Data::new(pool))
                .configure(app::configure),
        )
        .await
    }};
}

/// Register a fresh user and return their JWT token (needed for FK + auth guard).
/// Implemented as a macro so it expands inline where the concrete service type is known.
macro_rules! register_token {
    ($app:expr) => {{
        let email = format!("user-{}@example.com", Uuid::new_v4());
        let req = test::TestRequest::post()
            .uri("/api/v1/auth/register")
            .set_json(serde_json::json!({
                "name": "Test User",
                "email": email,
                "password": "TestPassword123",
            }))
            .to_request();
        let resp = test::call_service(&$app, req).await;
        assert_eq!(resp.status(), 201);
        let body: Envelope<AuthData> = test::read_body_json(resp).await;
        let data = body.data.expect("register data");
        data.token
    }};
}

#[actix_web::test]
async fn products_full_crud_lifecycle() {
    let app = setup_app!();
    let token = register_token!(app);
    let auth = format!("Bearer {}", token);

    // CREATE
    let create_req = test::TestRequest::post()
        .uri("/api/v1/products")
        .insert_header(("authorization", auth.clone()))
        .set_json(serde_json::json!({
            "name": "Widget",
            "price": 9.99,
            "description": "A test widget",
        }))
        .to_request();
    let create_resp = test::call_service(&app, create_req).await;
    assert_eq!(
        create_resp.status(),
        201,
        "create should succeed: {:?}",
        create_resp.response().headers()
    );
    let created: Envelope<ProductData> = test::read_body_json(create_resp).await;
    assert!(created.success);
    let product = created.data.expect("created product");
    assert_eq!(product.name, "Widget");
    assert!(!product.id.is_empty());

    // LIST
    let list_req = test::TestRequest::get()
        .uri("/api/v1/products")
        .insert_header(("authorization", auth.clone()))
        .to_request();
    let list_resp = test::call_service(&app, list_req).await;
    assert!(list_resp.status().is_success());
    let listed: Envelope<Vec<ProductData>> = test::read_body_json(list_resp).await;
    assert!(listed.success);
    assert_eq!(listed.data.expect("list").len(), 1);

    // GET BY ID
    let get_req = test::TestRequest::get()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", auth.clone()))
        .to_request();
    let get_resp = test::call_service(&app, get_req).await;
    assert!(get_resp.status().is_success());
    let fetched: Envelope<ProductData> = test::read_body_json(get_resp).await;
    assert_eq!(fetched.data.expect("fetched product").id, product.id);

    // UPDATE
    let update_req = test::TestRequest::put()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", auth.clone()))
        .set_json(serde_json::json!({
            "name": "Updated Widget",
            "price": 19.99,
            "description": "updated",
        }))
        .to_request();
    let update_resp = test::call_service(&app, update_req).await;
    assert!(update_resp.status().is_success());
    let updated: Envelope<ProductData> = test::read_body_json(update_resp).await;
    assert_eq!(
        updated.data.expect("updated product").name,
        "Updated Widget"
    );

    // DELETE
    let delete_req = test::TestRequest::delete()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", auth.clone()))
        .to_request();
    let delete_resp = test::call_service(&app, delete_req).await;
    assert!(delete_resp.status().is_success());

    // Confirm deletion: list is now empty
    let list_after: Envelope<Vec<ProductData>> = test::read_body_json(
        test::call_service(
            &app,
            test::TestRequest::get()
                .uri("/api/v1/products")
                .insert_header(("authorization", auth))
                .to_request(),
        )
        .await,
    )
    .await;
    assert_eq!(list_after.data.expect("list after delete").len(), 0);
}

#[actix_web::test]
async fn create_product_rejects_unauthenticated() {
    let app = setup_app!();
    let req = test::TestRequest::post()
        .uri("/api/v1/products")
        .set_json(serde_json::json!({
            "name": "Widget",
            "price": 9.99,
            "description": "no auth",
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

#[actix_web::test]
async fn product_operations_are_scoped_to_the_owner() {
    let app = setup_app!();
    let owner_token = register_token!(app);
    let owner_auth = format!("Bearer {}", owner_token);

    let create_req = test::TestRequest::post()
        .uri("/api/v1/products")
        .insert_header(("authorization", owner_auth.clone()))
        .set_json(serde_json::json!({
            "name": "Private Widget",
            "price": 25.0,
            "description": "owner only",
        }))
        .to_request();
    let create_resp = test::call_service(&app, create_req).await;
    assert_eq!(create_resp.status(), 201);
    let created: Envelope<ProductData> = test::read_body_json(create_resp).await;
    let product = created.data.expect("created product");

    let other_token = register_token!(app);
    let other_auth = format!("Bearer {}", other_token);

    let list_req = test::TestRequest::get()
        .uri("/api/v1/products")
        .insert_header(("authorization", other_auth.clone()))
        .to_request();
    let list_resp = test::call_service(&app, list_req).await;
    assert_eq!(list_resp.status(), 200);
    let listed: Envelope<Vec<ProductData>> = test::read_body_json(list_resp).await;
    assert!(listed.data.expect("other user's products").is_empty());

    let get_req = test::TestRequest::get()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", other_auth.clone()))
        .to_request();
    let get_resp = test::call_service(&app, get_req).await;
    assert_eq!(get_resp.status(), 404);

    let update_req = test::TestRequest::put()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", other_auth.clone()))
        .set_json(serde_json::json!({
            "name": "Stolen Widget",
            "price": 1.0,
            "description": "not allowed",
        }))
        .to_request();
    let update_resp = test::call_service(&app, update_req).await;
    assert_eq!(update_resp.status(), 404);

    let delete_req = test::TestRequest::delete()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", other_auth))
        .to_request();
    let delete_resp = test::call_service(&app, delete_req).await;
    assert_eq!(delete_resp.status(), 404);

    let owner_get_req = test::TestRequest::get()
        .uri(&format!("/api/v1/products/{}", product.id))
        .insert_header(("authorization", owner_auth))
        .to_request();
    let owner_get_resp = test::call_service(&app, owner_get_req).await;
    assert_eq!(owner_get_resp.status(), 200);
}
