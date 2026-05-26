use axum::extract::{Path, State};
use axum::Extension;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::service::Claims;
use crate::error::AppError;
use crate::files::service::FileService;
use crate::AppState;

#[derive(Serialize)]
pub struct FileResponse {
    pub id: String,
    pub filename: String,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub compressed_bytes: Option<i64>,
    pub status: String,
    pub created_at: String,
}

pub async fn list_files(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<FileResponse>>, AppError> {
    let files = sqlx::query_as::<_, (String, String, String, String, i64, Option<i64>, String, String)>(
        "SELECT id, filename, original_name, mime_type, size_bytes, compressed_bytes, status, created_at FROM files WHERE user_id = ? AND status != 'deleted' ORDER BY created_at DESC",
    )
    .bind(&claims.sub)
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .map(|(id, filename, original_name, mime_type, size_bytes, compressed_bytes, status, created_at)| FileResponse {
        id, filename, original_name, mime_type, size_bytes, compressed_bytes, status, created_at,
    })
    .collect();

    Ok(Json(files))
}

pub async fn delete_file(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(file_id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    // Get the file info
    let file = sqlx::query_as::<_, (String, String)>(
        "SELECT id, r2_key FROM files WHERE id = ? AND user_id = ? AND status != 'deleted'",
    )
    .bind(&file_id)
    .bind(&claims.sub)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("File not found".to_string()))?;

    // Mark as deleted
    sqlx::query("UPDATE files SET status = 'deleted' WHERE id = ?")
        .bind(&file.0)
        .execute(&state.db)
        .await?;

    // TODO: delete from R2
    tracing::info!("File deleted: {}. R2 cleanup pending.", file.1);

    Ok(Json(serde_json::json!({"status": "deleted"})))
}

#[derive(serde::Deserialize)]
pub struct PresignRequest {
    pub filename: String,
    pub mime_type: String,
    pub file_size: i64,
}

#[derive(Serialize)]
pub struct PresignResponse {
    pub upload_url: String,
    pub file_key: String,
}

pub async fn presign_upload(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(req): Json<PresignRequest>,
) -> Result<Json<PresignResponse>, AppError> {
    // Check subscription quota
    let sub = sqlx::query_as::<_, (String, i64, Option<String>)>(
        "SELECT plan, storage_limit, expires_at FROM subscriptions WHERE user_id = ?",
    )
    .bind(&claims.sub)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::Internal("Subscription not found".to_string()))?;

    // Check if subscription expired
    if let Some(ref expires) = sub.2 {
        if let Ok(exp_date) = chrono::NaiveDateTime::parse_from_str(expires, "%Y-%m-%d %H:%M:%S") {
            if exp_date < chrono::Utc::now().naive_utc() {
                sqlx::query("UPDATE subscriptions SET plan = 'free', storage_limit = 2147483648 WHERE user_id = ?")
                    .bind(&claims.sub)
                    .execute(&state.db)
                    .await?;
                return Err(AppError::Forbidden("Subscription expired. Please renew.".to_string()));
            }
        }
    }

    let storage_limit = sub.1;
    let plan = sub.0;

    // Check file size limit
    let file_size_limit = FileService::get_file_size_limit_by_plan(&plan);
    if req.file_size > file_size_limit {
        return Err(AppError::QuotaExceeded(format!(
            "File size exceeds {} plan limit of {} MB",
            plan,
            file_size_limit / (1024 * 1024)
        )));
    }

    // Check total storage used
    let total_used = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT COALESCE(SUM(COALESCE(compressed_bytes, size_bytes)), 0) FROM files WHERE user_id = ? AND status = 'uploaded'",
    )
    .bind(&claims.sub)
    .fetch_one(&state.db)
    .await?
    .unwrap_or(0);

    if total_used + req.file_size > storage_limit {
        return Err(AppError::QuotaExceeded(format!(
            "Storage quota exceeded. Used: {} MB, Limit: {} MB",
            total_used / (1024 * 1024),
            storage_limit / (1024 * 1024),
        )));
    }

    let file_id = Uuid::new_v4().to_string();
    let file_key = format!("{}/{}/{}", claims.sub, file_id, req.filename);
    let file_name = file_key.replace('/', "_");

    // Generate presigned upload URL
    let upload_url = state.r2_client.generate_upload_url(&file_key)?;

    // Register file record
    sqlx::query("INSERT INTO files (id, user_id, filename, original_name, mime_type, size_bytes, r2_key) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(&file_id)
        .bind(&claims.sub)
        .bind(&file_name)
        .bind(&req.filename)
        .bind(&req.mime_type)
        .bind(req.file_size)
        .bind(&file_key)
        .execute(&state.db)
        .await?;

    Ok(Json(PresignResponse {
        upload_url,
        file_key: file_name,
    }))
}

#[derive(Deserialize)]
pub struct UpdateCompressedRequest {
    pub compressed_bytes: i64,
}

pub async fn update_compressed(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(file_id): Path<String>,
    Json(req): Json<UpdateCompressedRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = sqlx::query("UPDATE files SET compressed_bytes = ?, status = 'uploaded' WHERE id = ? AND user_id = ?")
        .bind(req.compressed_bytes)
        .bind(&file_id)
        .bind(&claims.sub)
        .execute(&state.db)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("File not found".to_string()));
    }

    Ok(Json(serde_json::json!({"status": "updated", "compressed_bytes": req.compressed_bytes})))
}
