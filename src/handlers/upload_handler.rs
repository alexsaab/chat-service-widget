use actix_multipart::Multipart;
use actix_web::{web, HttpRequest, HttpResponse};
use futures_util::StreamExt;
use std::path::Path;
use uuid::Uuid;

use crate::auth;
use crate::config::Config;

const ALLOWED_EXTENSIONS: &[&str] = &["pdf", "docx", "doc", "png", "jpg", "jpeg", "webp"];

/// POST /api/upload - Upload a file
pub async fn upload(
    req: HttpRequest,
    config: web::Data<Config>,
    mut payload: Multipart,
) -> HttpResponse {
    let _claims = match auth::authenticate(&req, &config.jwt_secret) {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let upload_dir = &config.upload_dir;

    // Ensure upload directory exists
    if let Err(e) = tokio::fs::create_dir_all(upload_dir).await {
        log::error!("Failed to create upload dir: {}", e);
        return HttpResponse::InternalServerError().json(serde_json::json!({"error": "Upload failed"}));
    }

    while let Some(Ok(mut field)) = payload.next().await {
        let original_filename = field.content_disposition()
            .and_then(|cd| cd.get_filename().map(|s| s.to_string()))
            .unwrap_or_else(|| "unknown".to_string());

        // Validate extension
        let extension = Path::new(&original_filename)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if !ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
            return HttpResponse::BadRequest().json(serde_json::json!({
                "error": format!("File type .{} not allowed. Allowed: {:?}", extension, ALLOWED_EXTENSIONS)
            }));
        }

        // Generate unique filename
        let safe_name = sanitize_filename::sanitize(&original_filename);
        let unique_name = format!("{}_{}", Uuid::new_v4(), safe_name);
        let filepath = format!("{}/{}", upload_dir, unique_name);

        // Read and save file
        let mut file_data = Vec::new();
        while let Some(Ok(chunk)) = field.next().await {
            file_data.extend_from_slice(&chunk);
            if file_data.len() > config.max_upload_size {
                return HttpResponse::BadRequest().json(serde_json::json!({
                    "error": format!("File too large. Max size: {} bytes", config.max_upload_size)
                }));
            }
        }

        if let Err(e) = tokio::fs::write(&filepath, &file_data).await {
            log::error!("Failed to write file: {}", e);
            return HttpResponse::InternalServerError().json(serde_json::json!({"error": "Upload failed"}));
        }

        let file_url = format!("/uploads/{}", unique_name);

        return HttpResponse::Ok().json(serde_json::json!({
            "file_url": file_url,
            "file_name": original_filename,
            "size": file_data.len()
        }));
    }

    HttpResponse::BadRequest().json(serde_json::json!({"error": "No file provided"}))
}
