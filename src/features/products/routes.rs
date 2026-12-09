use actix_web::web;

use crate::app::method_not_allowed;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api/v1/products")
            .service(
                web::resource("")
                    .route(web::post().to(super::handler::register))
                    .route(web::get().to(super::handler::list))
                    .default_service(web::to(method_not_allowed)),
            )
            .service(
                web::resource("/{id}")
                    .route(web::get().to(super::handler::get))
                    .route(web::put().to(super::handler::update))
                    .route(web::delete().to(super::handler::delete))
                    .default_service(web::to(method_not_allowed)),
            ),
    );

    cfg.service(
        web::scope("/api/v1/admin/products").service(
            web::resource("/{id}")
                .route(web::delete().to(super::handler::admin_delete))
                .default_service(web::to(method_not_allowed)),
        ),
    );
}
