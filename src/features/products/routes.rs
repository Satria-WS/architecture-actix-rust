use actix_web::web;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api/v1/products")
            .route("", web::post().to(super::handler::register))
            .route("", web::get().to(super::handler::list))
            .route("/{id}", web::get().to(super::handler::get))
            .route("/{id}", web::put().to(super::handler::update))
            .route("/{id}", web::delete().to(super::handler::delete)),
    );
    cfg.service(
        web::scope("/api/v1/admin/products")
            .route("/{id}", web::delete().to(super::handler::admin_delete)),
    );
}
