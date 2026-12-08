pub mod auth;
pub mod products;

use actix_web::web;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.configure(auth::routes::configure);
    cfg.configure(products::routes::configure);
}
