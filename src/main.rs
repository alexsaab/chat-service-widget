mod auth;
mod config;
mod db;
mod handlers;
mod models;
mod ws;

use actix_cors::Cors;
use actix_files::Files;
use actix_web::{web, App, HttpServer};
use std::path::Path;

use crate::config::Config;
use crate::ws::chat_server::ChatServer;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Load .env file if present
    dotenvy::dotenv().ok();
    env_logger::init();

    let config = Config::from_env();
    let bind_addr = format!("{}:{}", config.server_host, config.server_port);

    log::info!("Starting chat service on {}", bind_addr);

    // Create upload directory
    let upload_path = Path::new(&config.upload_dir);
    if !upload_path.exists() {
        std::fs::create_dir_all(upload_path).expect("Failed to create upload directory");
    }

    // Database setup
    let pool = db::create_pool(&config.database_url).await;
    db::run_migrations(&pool).await;

    // Chat server
    let chat_server = ChatServer::new();

    log::info!("Chat service ready at http://{}", bind_addr);

    HttpServer::new(move || {
        let cors = Cors::default()
            .allow_any_origin()
            .allow_any_method()
            .allow_any_header()
            .max_age(3600);

        App::new()
            .wrap(cors)
            .app_data(web::Data::new(pool.clone()))
            .app_data(web::Data::new(config.clone()))
            .app_data(web::Data::new(chat_server.clone()))
            .app_data(web::PayloadConfig::new(10_485_760)) // 10MB payload limit
            // Auth routes
            .route("/api/auth/register", web::post().to(handlers::auth_handler::register))
            .route("/api/auth/login", web::post().to(handlers::auth_handler::login))
            .route("/api/auth/operator/login", web::post().to(handlers::auth_handler::operator_login))
            .route("/api/auth/avatar", web::put().to(handlers::auth_handler::update_avatar))
            // Chat routes
            .route("/api/chats", web::get().to(handlers::chat_handler::list_chats))
            .route("/api/chats", web::post().to(handlers::chat_handler::create_chat))
            .route("/api/chats/{id}/messages", web::get().to(handlers::chat_handler::get_messages))
            .route("/api/chats/{id}/close", web::post().to(handlers::chat_handler::close_chat))
            // Upload
            .route("/api/upload", web::post().to(handlers::upload_handler::upload))
            // WebSocket
            .route("/ws", web::get().to(handlers::ws_handler::ws_connect))
            // Static files
            .service(Files::new("/uploads", &config.upload_dir).show_files_listing())
            .service(Files::new("/widget", "./static/widget"))
            .service(Files::new("/operator", "./static/operator").index_file("index.html"))
    })
    .bind(&bind_addr)?
    .run()
    .await
}
