use actix_ws::{Message, Session};
use futures_util::StreamExt;
use sqlx::PgPool;
use uuid::Uuid;

use crate::ws::chat_server::ChatServer;
use crate::ws::messages::{WsIncoming, WsOutgoing};

/// Handle a WebSocket session for a connected user/operator
pub async fn handle_session(
    mut session: Session,
    mut msg_stream: actix_ws::MessageStream,
    server: ChatServer,
    pool: PgPool,
    user_id: Uuid,
    role: String,
) {
    // Register this session and get a receiver for outgoing messages
    let mut rx = server.register(user_id, role.clone()).await;

    // Spawn a task to forward outgoing messages from server to this WebSocket
    let mut send_session = session.clone();
    let send_task = actix_web::rt::spawn(async move {
        while let Ok(msg) = rx.recv().await {
            if send_session.text(msg).await.is_err() {
                break;
            }
        }
    });

    // Process incoming WebSocket messages
    while let Some(Ok(msg)) = msg_stream.next().await {
        match msg {
            Message::Text(text) => {
                let text_str = text.to_string();
                match serde_json::from_str::<WsIncoming>(&text_str) {
                    Ok(ws_msg) => {
                        handle_incoming(&server, &pool, &user_id, &role, ws_msg).await;
                    }
                    Err(e) => {
                        log::warn!("Invalid WS message from {}: {} - raw: {}", user_id, e, text_str);
                        let error = WsOutgoing::Error {
                            message: format!("Invalid message format: {}", e),
                        };
                        server.send_to_user(&user_id, &error).await;
                    }
                }
            }
            Message::Ping(bytes) => {
                let _ = session.pong(&bytes).await;
            }
            Message::Close(_) => {
                break;
            }
            _ => {}
        }
    }

    // Cleanup
    server.unregister(&user_id).await;
    send_task.abort();
    let _ = session.close(None).await;
    log::info!("WebSocket session closed for {}", user_id);
}

/// Process an incoming WebSocket message
async fn handle_incoming(
    server: &ChatServer,
    pool: &PgPool,
    user_id: &Uuid,
    role: &str,
    msg: WsIncoming,
) {
    match msg {
        WsIncoming::SendMessage { chat_id, content, file_url, file_name } => {
            handle_send_message(server, pool, user_id, role, chat_id, content, file_url, file_name).await;
        }
        WsIncoming::Typing { chat_id, is_typing } => {
            handle_typing(server, pool, user_id, &chat_id, is_typing).await;
        }
        WsIncoming::JoinChat { chat_id } => {
            // If operator joining an unassigned chat, auto-assign
            if role == "operator" {
                let _ = sqlx::query(
                    "UPDATE chats SET operator_id = $1, updated_at = NOW() WHERE id = $2 AND operator_id IS NULL"
                )
                .bind(user_id)
                .bind(chat_id)
                .execute(pool)
                .await;
            }
            server.join_chat(chat_id, *user_id).await;
        }
        WsIncoming::AssignOperator { chat_id } => {
            if role == "operator" {
                handle_assign_operator(server, pool, user_id, &chat_id).await;
            }
        }
    }
}

/// Handle sending a chat message
async fn handle_send_message(
    server: &ChatServer,
    pool: &PgPool,
    user_id: &Uuid,
    role: &str,
    chat_id: Uuid,
    content: Option<String>,
    file_url: Option<String>,
    file_name: Option<String>,
) {
    let sender_type = role;

    // Get sender info
    let (sender_name, sender_avatar) = get_sender_info(pool, user_id, role).await;

    // Save message to DB
    let msg_result = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO messages (chat_id, sender_type, sender_id, content, file_url, file_name)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#
    )
    .bind(chat_id)
    .bind(sender_type)
    .bind(user_id)
    .bind(&content)
    .bind(&file_url)
    .bind(&file_name)
    .fetch_one(pool)
    .await;

    match msg_result {
        Ok(msg_id) => {
            // Update chat timestamp
            let _ = sqlx::query("UPDATE chats SET updated_at = NOW() WHERE id = $1")
                .bind(chat_id)
                .execute(pool)
                .await;

            let outgoing = WsOutgoing::NewMessage {
                id: msg_id,
                chat_id,
                sender_type: sender_type.to_string(),
                sender_id: *user_id,
                sender_name,
                sender_avatar,
                content,
                file_url,
                file_name,
                created_at: chrono::Utc::now().to_rfc3339(),
            };

            server.broadcast_to_chat_all(&chat_id, &outgoing).await;
        }
        Err(e) => {
            log::error!("Failed to save message: {}", e);
            let error = WsOutgoing::Error {
                message: "Failed to save message".to_string(),
            };
            server.send_to_user(user_id, &error).await;
        }
    }
}

/// Handle typing indicator
async fn handle_typing(
    server: &ChatServer,
    pool: &PgPool,
    user_id: &Uuid,
    chat_id: &Uuid,
    is_typing: bool,
) {
    let (sender_name, _) = get_sender_info_quick(pool, user_id).await;

    let outgoing = WsOutgoing::Typing {
        chat_id: *chat_id,
        sender_id: *user_id,
        sender_name,
        is_typing,
    };

    server.broadcast_to_chat(chat_id, &outgoing, Some(user_id)).await;
}

/// Handle operator assignment to a chat
async fn handle_assign_operator(
    server: &ChatServer,
    pool: &PgPool,
    operator_id: &Uuid,
    chat_id: &Uuid,
) {
    let result = sqlx::query(
        "UPDATE chats SET operator_id = $1, updated_at = NOW() WHERE id = $2"
    )
    .bind(operator_id)
    .bind(chat_id)
    .execute(pool)
    .await;

    if result.is_ok() {
        let (operator_name, operator_avatar) = get_sender_info(pool, operator_id, "operator").await;

        let outgoing = WsOutgoing::ChatAssigned {
            chat_id: *chat_id,
            operator_id: *operator_id,
            operator_name,
            operator_avatar,
        };

        server.broadcast_to_chat_all(chat_id, &outgoing).await;
        server.join_chat(*chat_id, *operator_id).await;
    }
}

/// Get sender display name and avatar from DB  
async fn get_sender_info(pool: &PgPool, user_id: &Uuid, role: &str) -> (String, Option<String>) {
    if role == "operator" {
        let result = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT display_name, avatar_url FROM operators WHERE id = $1"
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await;

        match result {
            Ok(Some((name, avatar))) => (name, avatar),
            _ => ("Operator".to_string(), None),
        }
    } else {
        let result = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT display_name, avatar_url FROM users WHERE id = $1"
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await;

        match result {
            Ok(Some((name, avatar))) => (name, avatar),
            _ => ("User".to_string(), None),
        }
    }
}

/// Quick sender name lookup (tries both tables)
async fn get_sender_info_quick(pool: &PgPool, user_id: &Uuid) -> (String, Option<String>) {
    // Try users first
    if let Ok(Some((name, avatar))) = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT display_name, avatar_url FROM users WHERE id = $1"
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await {
        return (name, avatar);
    }

    // Try operators
    if let Ok(Some((name, avatar))) = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT display_name, avatar_url FROM operators WHERE id = $1"
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await {
        return (name, avatar);
    }

    ("Unknown".to_string(), None)
}
