use actix_web::web;

use crate::handlers::user_handler::{health_check,single_song,merge_songs};

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api")
            .route("/download_cut", web::post().to(single_song))
            .route("/merge_audio",  web::post().to(merge_songs))
            .route("/health",       web::get().to(health_check)),
    );
}