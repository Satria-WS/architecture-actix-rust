use actix_web::web;

pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api/v1/auth")
            .route("/register", web::post().to(super::handler::register))
            .route("/login", web::post().to(super::handler::login))
            .route("/me", web::get().to(super::handler::get_me)),
    );
}
