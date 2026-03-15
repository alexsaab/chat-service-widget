use actix_web::{web, HttpRequest, HttpResponse};
use actix_ws;
use sqlx::PgPool;

use crate::auth;
use crate::config::Config;
use crate::ws::chat_server::ChatServer;

/// GET /ws?token=xxx - WebSocket upgrade endpoint
pub async fn ws_connect(
    req: HttpRequest,
    stream: web::Payload,
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    chat_server: web::Data<ChatServer>,
) -> Result<HttpResponse, actix_web::Error> {
    // Authenticate via query parameter
    let claims = auth::authenticate(&req, &config.jwt_secret)
        .map_err(|_| actix_web::error::ErrorUnauthorized("Invalid token"))?;

    let user_id: uuid::Uuid = claims.sub.parse()
        .map_err(|_| actix_web::error::ErrorBadRequest("Invalid user id"))?;

    let (response, session, msg_stream) = actix_ws::handle(&req, stream)?;

    // Spawn WebSocket session handler
    let server = chat_server.get_ref().clone();
    let db_pool = pool.get_ref().clone();
    let role = claims.role.clone();

    actix_web::rt::spawn(async move {
        crate::ws::session::handle_session(session, msg_stream, server, db_pool, user_id, role).await;
    });

    Ok(response)
}
