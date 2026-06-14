mod handlers;
mod models;
mod routes;

use actix_web::{App, HttpServer};
use std::fs::File;
use std::io::{BufReader, Write};
use log::LevelFilter;
use env_logger::Builder;
use chrono::Local;
use actix_cors::Cors;
use crate::models::req_res::JsonData;
use crate::routes::routes::init;

#[actix_web::main]
async fn main() -> std::io::Result<()> {

    // ── Load config ───────────────────────────────────────────────────────────
    let file   = File::open("C:/Users/Sathish/Desktop/Rust_Project/Git_Hub/Utube_Cutter/config.json")?;
    let reader = BufReader::new(file);
    let user: JsonData = serde_json::from_reader(reader)
        .expect("Failed to parse config.json");

    // ── Setup logger based on log_control ─────────────────────────────────────
    // log_control == 0  →  write logs to file
    // log_control != 0  →  write logs to console (stdout)

    if user.log_control == 0 {
        // ── FILE logging ──────────────────────────────────────────────────────
        std::fs::create_dir_all(&user.log_path)
            .expect("Failed to create log directory");

        let log_file_path = format!(
            "{}utube_cutter_{}.log",
            user.log_path,
            Local::now().format("%Y-%m-%d")   // one log file per day
        );

        let log_file = File::options()
            .create(true)
            .append(true)
            .open(&log_file_path)
            .expect("Failed to open log file");

        println!("Server running at http://{}", user.port);
        println!("File logging active → {}", log_file_path);

        Builder::new()
            .filter_level(LevelFilter::Info)
            .format(|buf, record| {
                writeln!(
                    buf,
                    "[{timestamp}] [{level}] {msg}",
                    timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
                    level     = record.level(),
                    msg       = record.args()
                )
            })
            .target(env_logger::Target::Pipe(Box::new(log_file)))
            .init();

    } else {
        // ── CONSOLE logging ───────────────────────────────────────────────────
        Builder::new()
            .filter_level(LevelFilter::Info)
            .format(|buf, record| {
                writeln!(
                    buf,
                    "[{timestamp}] [{level}] {msg}",
                    timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
                    level     = record.level(),
                    msg       = record.args()
                )
            })
            .init();

        log::info!("Console logging active");
        log::info!("Server running at http://{}", user.port);
    }

    // ── Start server ──────────────────────────────────────────────────────────
    HttpServer::new(|| {
        let cors = Cors::default()
            .allow_any_origin()
            .allow_any_method()
            .allow_any_header()
            .max_age(3600);
        App::new()
            .wrap(cors) 
            .configure(init)
    })
    .bind(format!("0.0.0.0:{}", user.port))?
    .run()
    .await
}