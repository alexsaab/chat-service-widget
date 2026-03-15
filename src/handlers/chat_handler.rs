use actix_web::{web, HttpRequest, HttpResponse};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth;
use crate::config::Config;
use crate::models::chat::ChatWithNames;
use crate::models::message::MessageWithSender;

/// GET /api/chats - List chats for authenticated user/operator
pub async fn list_chats(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
) -> HttpResponse {
    let claims = match auth::authenticate(&req, &config.jwt_secret) {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let user_id: Uuid = claims.sub.parse().unwrap();

    let chats = if claims.role == "operator" {
        sqlx::query_as::<_, ChatWithNames>(
            r#"
            SELECT c.id, c.user_id, u.display_name as user_name, u.avatar_url as user_avatar,
                   c.operator_id, o.display_name as operator_name, o.avatar_url as operator_avatar,
                   c.status,
                   (SELECT content FROM messages WHERE chat_id = c.id ORDER BY created_at DESC LIMIT 1) as last_message,
                   c.created_at, c.updated_at
            FROM chats c
            JOIN users u ON c.user_id = u.id
            LEFT JOIN operators o ON c.operator_id = o.id
            WHERE c.operator_id = $1 OR (c.operator_id IS NULL AND c.status = 'open')
            ORDER BY c.updated_at DESC
            "#
        )
        .bind(user_id)
        .fetch_all(pool.get_ref())
        .await
    } else {
        sqlx::query_as::<_, ChatWithNames>(
            r#"
            SELECT c.id, c.user_id, u.display_name as user_name, u.avatar_url as user_avatar,
                   c.operator_id, o.display_name as operator_name, o.avatar_url as operator_avatar,
                   c.status,
                   (SELECT content FROM messages WHERE chat_id = c.id ORDER BY created_at DESC LIMIT 1) as last_message,
                   c.created_at, c.updated_at
            FROM chats c
            JOIN users u ON c.user_id = u.id
            LEFT JOIN operators o ON c.operator_id = o.id
            WHERE c.user_id = $1
            ORDER BY c.updated_at DESC
            "#
        )
        .bind(user_id)
        .fetch_all(pool.get_ref())
        .await
    };

    match chats {
        Ok(chats) => HttpResponse::Ok().json(chats),
        Err(e) => {
            log::error!("List chats error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Failed to list chats"}))
        }
    }
}

/// POST /api/chats - Create a new chat (user only)
pub async fn create_chat(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
) -> HttpResponse {
    let claims = match auth::authenticate(&req, &config.jwt_secret) {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    if claims.role != "user" {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Only users can create chats"}));
    }

    let user_id: Uuid = claims.sub.parse().unwrap();

    // Check if user already has an open chat
    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM chats WHERE user_id = $1 AND status = 'open' LIMIT 1"
    )
    .bind(user_id)
    .fetch_optional(pool.get_ref())
    .await;

    if let Ok(Some(chat_id)) = existing {
        return HttpResponse::Ok().json(serde_json::json!({"chat_id": chat_id, "existing": true}));
    }

    // Auto-assign operator: find active operator with fewest open chats
    let operator_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT o.id
        FROM operators o
        LEFT JOIN chats c ON c.operator_id = o.id AND c.status = 'open'
        WHERE o.is_active = true
        GROUP BY o.id
        ORDER BY COUNT(c.id) ASC
        LIMIT 1
        "#
    )
    .fetch_optional(pool.get_ref())
    .await
    .ok()
    .flatten();

    let chat = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO chats (user_id, operator_id, status) VALUES ($1, $2, 'open') RETURNING id"
    )
    .bind(user_id)
    .bind(operator_id)
    .fetch_one(pool.get_ref())
    .await;

    match chat {
        Ok(chat_id) => {
            // Insert system message
            let _ = sqlx::query(
                "INSERT INTO messages (chat_id, sender_type, sender_id, content) VALUES ($1, 'system', $2, 'Chat started')"
            )
            .bind(chat_id)
            .bind(user_id)
            .execute(pool.get_ref())
            .await;

            HttpResponse::Created().json(serde_json::json!({
                "chat_id": chat_id,
                "operator_id": operator_id,
                "existing": false
            }))
        }
        Err(e) => {
            log::error!("Create chat error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Failed to create chat"}))
        }
    }
}

/// GET /api/chats/{id}/messages - Get messages for a chat
pub async fn get_messages(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    path: web::Path<Uuid>,
) -> HttpResponse {
    let claims = match auth::authenticate(&req, &config.jwt_secret) {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let chat_id = path.into_inner();
    let user_id: Uuid = claims.sub.parse().unwrap();

    // Verify the user has access to this chat
    let has_access = if claims.role == "operator" {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM chats WHERE id = $1 AND (operator_id = $2 OR operator_id IS NULL))"
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_one(pool.get_ref())
        .await
        .unwrap_or(false)
    } else {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM chats WHERE id = $1 AND user_id = $2)"
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_one(pool.get_ref())
        .await
        .unwrap_or(false)
    };

    if !has_access {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Access denied"}));
    }

    let messages = sqlx::query_as::<_, MessageWithSender>(
        r#"
        SELECT m.id, m.chat_id, m.sender_type, m.sender_id,
               CASE
                   WHEN m.sender_type = 'user' THEN COALESCE(u.display_name, 'User')
                   WHEN m.sender_type = 'operator' THEN COALESCE(o.display_name, 'Operator')
                   ELSE 'System'
               END as sender_name,
               CASE
                   WHEN m.sender_type = 'user' THEN u.avatar_url
                   WHEN m.sender_type = 'operator' THEN o.avatar_url
                   ELSE NULL
               END as sender_avatar,
               m.content, m.file_url, m.file_name, m.created_at
        FROM messages m
        LEFT JOIN users u ON m.sender_type = 'user' AND m.sender_id = u.id
        LEFT JOIN operators o ON m.sender_type = 'operator' AND m.sender_id = o.id
        WHERE m.chat_id = $1
        ORDER BY m.created_at ASC
        "#
    )
    .bind(chat_id)
    .fetch_all(pool.get_ref())
    .await;

    match messages {
        Ok(msgs) => HttpResponse::Ok().json(msgs),
        Err(e) => {
            log::error!("Get messages error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Failed to get messages"}))
        }
    }
}

/// POST /api/chats/{id}/close - Close a chat
pub async fn close_chat(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    path: web::Path<Uuid>,
) -> HttpResponse {
    let _claims = match auth::authenticate(&req, &config.jwt_secret) {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let chat_id = path.into_inner();

    let result = sqlx::query(
        "UPDATE chats SET status = 'closed', updated_at = NOW() WHERE id = $1"
    )
    .bind(chat_id)
    .execute(pool.get_ref())
    .await;

    match result {
        Ok(_) => HttpResponse::Ok().json(serde_json::json!({"status": "closed"})),
        Err(e) => {
            log::error!("Close chat error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Failed to close chat"}))
        }
    }
}
