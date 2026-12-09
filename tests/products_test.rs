use architecture_actix_rust::config::db;
use architecture_actix_rust::features::products::repository;
use chrono::Utc;
use uuid::Uuid;

async fn setup_pool() -> sqlx::SqlitePool {
    let pool = db::init_db("sqlite::memory:")
        .await
        .expect("create in-memory pool");
    db::run_migrations(&pool).await.expect("apply migrations");
    pool
}

async fn insert_user(pool: &sqlx::SqlitePool, user_id: Uuid) {
    let now = Utc::now();
    sqlx::query(
        "INSERT INTO users (id, name, email, password_hash, role, created_at, updated_at)
         VALUES ($1, $2, $3, $4, 'user', $5, $6)",
    )
    .bind(user_id)
    .bind("Test User")
    .bind(format!("{}@example.com", user_id))
    .bind("$argon2id$test")
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .expect("insert test user");
}

#[tokio::test]
async fn product_repository_create_get_update_delete_lifecycle() {
    let pool = setup_pool().await;
    let owner_id = Uuid::new_v4();
    insert_user(&pool, owner_id).await;

    let product_id = Uuid::new_v4();
    let created =
        repository::create_product(&pool, &product_id, &owner_id, "Widget", 99.99, Some("Test"))
            .await
            .expect("create product");

    assert_eq!(created.id, product_id);
    assert_eq!(created.user_id, owner_id);
    assert_eq!(created.name, "Widget");

    let fetched = repository::get_product(&pool, &product_id, &owner_id)
        .await
        .expect("get product")
        .expect("product should exist");
    assert_eq!(fetched.id, product_id);

    let updated = repository::update_product(
        &pool,
        &product_id,
        &owner_id,
        Some("Updated Widget"),
        Some(149.99),
        Some("Updated"),
        None,
    )
    .await
    .expect("update product")
    .expect("updated product should exist");
    assert_eq!(updated.name, "Updated Widget");
    assert_eq!(updated.price, 149.99);

    let deleted = repository::delete_product(&pool, &product_id, &owner_id)
        .await
        .expect("delete product");
    assert!(deleted);

    let remaining = repository::get_product(&pool, &product_id, &owner_id)
        .await
        .expect("check deleted product");
    assert!(remaining.is_none());
}

#[tokio::test]
async fn product_repository_rejects_cross_owner_operations() {
    let pool = setup_pool().await;
    let owner_id = Uuid::new_v4();
    let other_id = Uuid::new_v4();
    insert_user(&pool, owner_id).await;
    insert_user(&pool, other_id).await;

    let product_id = Uuid::new_v4();
    repository::create_product(
        &pool,
        &product_id,
        &owner_id,
        "Private Widget",
        25.0,
        Some("Owner only"),
    )
    .await
    .expect("create product");

    let owner_products = repository::list_products(&pool, &owner_id, None, None, "newest", 10, 0)
        .await
        .expect("list owner products");
    assert_eq!(owner_products.len(), 1);

    let other_products = repository::list_products(&pool, &other_id, None, None, "newest", 10, 0)
        .await
        .expect("list other user's products");
    assert!(other_products.is_empty());

    let fetched = repository::get_product(&pool, &product_id, &other_id)
        .await
        .expect("get product for other user");
    assert!(fetched.is_none());

    let updated = repository::update_product(
        &pool,
        &product_id,
        &other_id,
        Some("Stolen"),
        Some(1.0),
        Some("Not allowed"),
        None,
    )
    .await
    .expect("cross-owner update");
    assert!(updated.is_none());

    let deleted = repository::delete_product(&pool, &product_id, &other_id)
        .await
        .expect("cross-owner delete");
    assert!(!deleted);
}
