use actix_web::web;

use crate::app::method_not_allowed;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api/v1/auth")
            .service(
                web::resource("/register")
                    .route(web::post().to(super::handler::register))
                    .default_service(web::to(method_not_allowed)),
            )
            .service(
                web::resource("/login")
                    .route(web::post().to(super::handler::login))
                    .default_service(web::to(method_not_allowed)),
            )
            .service(
                web::resource("/refresh")
                    .route(web::post().to(super::handler::refresh))
                    .default_service(web::to(method_not_allowed)),
            )
            .service(
                web::resource("/logout")
                    .route(web::post().to(super::handler::logout))
                    .default_service(web::to(method_not_allowed)),
            )
            .service(
                web::resource("/me")
                    .route(web::get().to(super::handler::get_me))
                    .default_service(web::to(method_not_allowed)),
            ),
    );
}
