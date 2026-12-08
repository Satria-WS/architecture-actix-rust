use actix_web::{web, App, HttpServer};
use tracing_actix_web::TracingLogger;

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

    tracing::info!("Starting server at http://127.0.0.1:{}", config.api_port);

    HttpServer::new(move || {
        App::new()
            .app_data(shared_pool.clone())
            .wrap(TracingLogger::default())
            .configure(app::configure)
    })
    .bind(("127.0.0.1", config.api_port))?
    .run()
    .await
}

fn io_err(error: impl ToString) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Other, error.to_string())
}
