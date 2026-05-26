use axum::extract::{Query, State};
use axum::response::Html;
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::error::AppError;
use crate::AppState;

#[derive(Serialize)]
pub struct SystemStats {
    pub total_users: i64,
    pub total_files: i64,
    pub total_storage_bytes: i64,
    pub total_storage_gb: String,
    pub active_subscriptions: PlanBreakdown,
    pub uploads_today: i64,
}

#[derive(Serialize)]
pub struct PlanBreakdown {
    pub free: i64,
    pub pro: i64,
    pub max: i64,
}

pub async fn stats(State(state): State<AppState>) -> Result<Json<SystemStats>, AppError> {
    let total_users = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);

    let total_files = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM files WHERE status = 'uploaded'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let total_storage = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT COALESCE(SUM(COALESCE(compressed_bytes, size_bytes)), 0) FROM files WHERE status = 'uploaded'",
    )
    .fetch_one(&state.db)
    .await?
    .unwrap_or(0);

    let free_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM subscriptions WHERE plan = 'free'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let pro_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM subscriptions WHERE plan = 'pro'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let max_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM subscriptions WHERE plan = 'max'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let uploads_today = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM files WHERE status = 'uploaded' AND date(created_at) = date('now')",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let gb = format!("{:.2} GB", total_storage as f64 / (1024.0 * 1024.0 * 1024.0));

    Ok(Json(SystemStats {
        total_users,
        total_files,
        total_storage_bytes: total_storage,
        total_storage_gb: gb,
        active_subscriptions: PlanBreakdown {
            free: free_count,
            pro: pro_count,
            max: max_count,
        },
        uploads_today,
    }))
}

/// Admin dashboard HTML page
pub async fn dashboard() -> Html<&'static str> {
    Html(include_str!("dashboard.html"))
}

// --- Activation Code Management ---

#[derive(Serialize, Deserialize, Clone)]
pub struct ActivationCodeResponse {
    pub id: String,
    pub code: String,
    pub plan: String,
    pub duration_months: i64,
    pub status: String,
    pub used_by: Option<String>,
    pub used_at: Option<String>,
    pub created_at: String,
}

#[derive(Deserialize)]
pub struct CodeFilter {
    pub status: Option<String>,
}

pub async fn list_codes(
    State(state): State<AppState>,
    Query(filter): Query<CodeFilter>,
) -> Result<Json<Vec<ActivationCodeResponse>>, AppError> {
    let codes = if let Some(ref status) = filter.status {
        sqlx::query_as::<_, ActivationCodeResponse>(
            "SELECT id, code, plan, duration_months, status, used_by, used_at, created_at \
             FROM activation_codes WHERE status = ? ORDER BY created_at DESC",
        )
        .bind(status)
        .fetch_all(&state.db)
        .await?
    } else {
        sqlx::query_as::<_, ActivationCodeResponse>(
            "SELECT id, code, plan, duration_months, status, used_by, used_at, created_at \
             FROM activation_codes ORDER BY created_at DESC",
        )
        .fetch_all(&state.db)
        .await?
    };

    Ok(Json(codes))
}

#[derive(Deserialize)]
pub struct GenerateRequest {
    pub plan: String,   // "pro" or "max"
    pub months: i64,    // 1 or 12
    pub count: i64,     // how many to generate
}

#[derive(Serialize)]
pub struct GenerateResponse {
    pub codes: Vec<String>,
    pub count: i64,
}

pub async fn generate_codes(
    State(state): State<AppState>,
    Json(req): Json<GenerateRequest>,
) -> Result<Json<GenerateResponse>, AppError> {
    if req.plan != "pro" && req.plan != "max" {
        return Err(AppError::Validation("无效套餐，仅支持 pro 或 max".to_string()));
    }
    if req.months != 1 && req.months != 12 {
        return Err(AppError::Validation("有效期仅支持 1 或 12 个月".to_string()));
    }
    if req.count <= 0 || req.count > 100 {
        return Err(AppError::Validation("数量需在 1-100 之间".to_string()));
    }

    let prefix = req.plan.to_uppercase();
    let mut generated = Vec::with_capacity(req.count as usize);

    let mut tx = state.db.begin().await?;

    for _ in 0..req.count {
        let id = Uuid::new_v4().to_string();
        let code = format!("ZAV-{}-{}-{}", prefix, &id[..8], &id[9..13]);

        sqlx::query(
            "INSERT INTO activation_codes (id, code, plan, duration_months) VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&code)
        .bind(&req.plan)
        .bind(req.months)
        .execute(&mut *tx)
        .await?;

        generated.push(code);
    }

    tx.commit().await?;

    Ok(Json(GenerateResponse {
        count: generated.len() as i64,
        codes: generated,
    }))
}

// Add Display impl for ActivationCodeResponse via sqlx::FromRow
impl sqlx::FromRow<'_, sqlx::sqlite::SqliteRow> for ActivationCodeResponse {
    fn from_row(row: &sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(ActivationCodeResponse {
            id: row.try_get("id")?,
            code: row.try_get("code")?,
            plan: row.try_get("plan")?,
            duration_months: row.try_get("duration_months")?,
            status: row.try_get("status")?,
            used_by: row.try_get("used_by")?,
            used_at: row.try_get("used_at")?,
            created_at: row.try_get("created_at")?,
        })
    }
}
