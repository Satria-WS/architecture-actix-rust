use std::sync::Arc;

use actix_cors::Cors;
use actix_web::{web, App, HttpServer};
use tracing_actix_web::TracingLogger;

use architecture_actix_rust::app;
use architecture_actix_rust::config::db;
use architecture_actix_rust::config::{AppState, Config};
use architecture_actix_rust::middleware::SecurityHeaders;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = Arc::new(Config::load().map_err(io_err)?);
    let pool = db::init_db(&config.database_url).await.map_err(io_err)?;
    db::run_migrations(&pool).await.map_err(io_err)?;

    let state = web::Data::new(AppState::new(pool, Arc::clone(&config)));
    let cors_origins = config.cors_origins.clone();
    let bind_host = config.host.clone();
    let bind_port = config.api_port;

    tracing::info!(
        host = %bind_host,
        port = bind_port,
        json_limit_bytes = config.max_json_bytes,
        access_token_ttl_secs = config.access_token_ttl_secs,
        "starting server"
    );

    HttpServer::new(move || {
        let mut cors = Cors::default()
            .allow_any_method()
            .allow_any_header()
            .supports_credentials()
            .max_age(3600);
        for origin in &cors_origins {
            cors = cors.allowed_origin(origin);
        }

        let config = Arc::clone(&config);

        App::new()
            .app_data(state.clone())
            .wrap(TracingLogger::default())
            .wrap(SecurityHeaders)
            .wrap(cors)
            .configure(move |cfg| app::configure(cfg, config.as_ref()))
    })
    .bind((bind_host.as_str(), bind_port))?
    .shutdown_timeout(30)
    .run()
    .await
}

fn io_err(error: impl ToString) -> std::io::Error {
    std::io::Error::other(error.to_string())
}
