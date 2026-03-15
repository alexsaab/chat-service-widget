use actix_web::{web, HttpRequest, HttpResponse};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth;
use crate::config::Config;
use crate::models::user::*;

/// POST /api/auth/register - Register a new user
pub async fn register(
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    body: web::Json<CreateUser>,
) -> HttpResponse {
    let password_hash = match auth::hash_password(&body.password) {
        Ok(h) => h,
        Err(_) => return HttpResponse::InternalServerError().json(serde_json::json!({"error": "Failed to hash password"})),
    };

    let result = sqlx::query_as::<_, User>(
        "INSERT INTO users (username, password_hash, display_name) VALUES ($1, $2, $3) RETURNING *"
    )
    .bind(&body.username)
    .bind(&password_hash)
    .bind(&body.display_name)
    .fetch_one(pool.get_ref())
    .await;

    match result {
        Ok(user) => {
            let token = auth::create_token(&user.id, "user", &config.jwt_secret).unwrap();
            HttpResponse::Ok().json(serde_json::json!({
                "token": token,
                "user": {
                    "id": user.id,
                    "username": user.username,
                    "display_name": user.display_name,
                    "avatar_url": user.avatar_url
                }
            }))
        }
        Err(e) => {
            if e.to_string().contains("duplicate key") {
                HttpResponse::Conflict().json(serde_json::json!({"error": "Username already exists"}))
            } else {
                log::error!("Register error: {}", e);
                HttpResponse::InternalServerError().json(serde_json::json!({"error": "Registration failed"}))
            }
        }
    }
}

/// POST /api/auth/login - User login
pub async fn login(
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    body: web::Json<LoginRequest>,
) -> HttpResponse {
    let user = sqlx::query_as::<_, User>(
        "SELECT * FROM users WHERE username = $1"
    )
    .bind(&body.username)
    .fetch_optional(pool.get_ref())
    .await;

    match user {
        Ok(Some(user)) => {
            match auth::verify_password(&body.password, &user.password_hash) {
                Ok(true) => {
                    let token = auth::create_token(&user.id, "user", &config.jwt_secret).unwrap();
                    HttpResponse::Ok().json(serde_json::json!({
                        "token": token,
                        "user": {
                            "id": user.id,
                            "username": user.username,
                            "display_name": user.display_name,
                            "avatar_url": user.avatar_url
                        }
                    }))
                }
                _ => HttpResponse::Unauthorized().json(serde_json::json!({"error": "Invalid credentials"})),
            }
        }
        Ok(None) => HttpResponse::Unauthorized().json(serde_json::json!({"error": "Invalid credentials"})),
        Err(e) => {
            log::error!("Login error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Login failed"}))
        }
    }
}

/// POST /api/auth/operator/login - Operator login
pub async fn operator_login(
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    body: web::Json<LoginRequest>,
) -> HttpResponse {
    let operator = sqlx::query_as::<_, crate::models::Operator>(
        "SELECT * FROM operators WHERE username = $1 AND is_active = true"
    )
    .bind(&body.username)
    .fetch_optional(pool.get_ref())
    .await;

    match operator {
        Ok(Some(op)) => {
            match auth::verify_password(&body.password, &op.password_hash) {
                Ok(true) => {
                    let token = auth::create_token(&op.id, "operator", &config.jwt_secret).unwrap();
                    HttpResponse::Ok().json(serde_json::json!({
                        "token": token,
                        "operator": {
                            "id": op.id,
                            "username": op.username,
                            "display_name": op.display_name,
                            "avatar_url": op.avatar_url
                        }
                    }))
                }
                _ => HttpResponse::Unauthorized().json(serde_json::json!({"error": "Invalid credentials"})),
            }
        }
        Ok(None) => HttpResponse::Unauthorized().json(serde_json::json!({"error": "Invalid credentials"})),
        Err(e) => {
            log::error!("Operator login error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Login failed"}))
        }
    }
}

/// PUT /api/auth/avatar - Update avatar for authenticated user/operator
pub async fn update_avatar(
    req: HttpRequest,
    pool: web::Data<PgPool>,
    config: web::Data<Config>,
    body: web::Json<serde_json::Value>,
) -> HttpResponse {
    let claims = match auth::authenticate(&req, &config.jwt_secret) {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let avatar_url = match body.get("avatar_url").and_then(|v| v.as_str()) {
        Some(url) => url,
        None => return HttpResponse::BadRequest().json(serde_json::json!({"error": "avatar_url required"})),
    };

    let user_id: Uuid = claims.sub.parse().unwrap();
    let table = if claims.role == "operator" { "operators" } else { "users" };
    let query = format!("UPDATE {} SET avatar_url = $1 WHERE id = $2", table);

    match sqlx::query(&query).bind(avatar_url).bind(user_id).execute(pool.get_ref()).await {
        Ok(_) => HttpResponse::Ok().json(serde_json::json!({"status": "ok", "avatar_url": avatar_url})),
        Err(e) => {
            log::error!("Update avatar error: {}", e);
            HttpResponse::InternalServerError().json(serde_json::json!({"error": "Failed to update avatar"}))
        }
    }
}
