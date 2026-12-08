use actix_cors::Cors;
use actix_web::dev::Service;
use actix_web::http::header;
use actix_web::{web, App, HttpServer};
use tracing_actix_web::TracingLogger;
use uuid::Uuid;

use architecture_actix_rust::app;
use architecture_actix_rust::config::db;
use architecture_actix_rust::config::Config;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenvy::dotenv().ok();

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = Config::load().map_err(io_err)?;
    let pool = db::init_db(&config.database_url).await.map_err(io_err)?;
    db::run_migrations(&pool).await.map_err(io_err)?;

    let shared_pool = web::Data::new(pool);
    let cors_origins = config.cors_origins.clone();

    tracing::info!("Starting server at http://127.0.0.1:{}", config.api_port);

    HttpServer::new(move || {
        let mut cors = Cors::default()
            .allow_any_method()
            .allow_any_header()
            .supports_credentials()
            .max_age(3600);
        for origin in &cors_origins {
            cors = cors.allowed_origin(origin);
        }

        App::new()
            .app_data(shared_pool.clone())
            .wrap(TracingLogger::default())
            .wrap_fn(|request, service| {
                let request_id = request
                    .headers()
                    .get("x-request-id")
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_string)
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| Uuid::new_v4().to_string());

                let future = service.call(request);
                async move {
                    let mut response = future.await?;
                    let headers = response.headers_mut();
                    headers.insert(
                        header::HeaderName::from_static("x-request-id"),
                        header::HeaderValue::from_str(&request_id).map_err(|_| {
                            actix_web::error::ErrorInternalServerError("invalid request id")
                        })?,
                    );
                    headers.insert(
                        header::X_CONTENT_TYPE_OPTIONS,
                        header::HeaderValue::from_static("nosniff"),
                    );
                    headers.insert(
                        header::X_FRAME_OPTIONS,
                        header::HeaderValue::from_static("DENY"),
                    );
                    headers.insert(
                        header::REFERRER_POLICY,
                        header::HeaderValue::from_static("no-referrer"),
                    );
                    Ok(response)
                }
            })
            .wrap(cors)
            .configure(app::configure)
    })
    .bind(("127.0.0.1", config.api_port))?
    .shutdown_timeout(30)
    .run()
    .await
}

fn io_err(error: impl ToString) -> std::io::Error {
    std::io::Error::other(error.to_string())
}
