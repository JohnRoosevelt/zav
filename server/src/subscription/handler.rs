use axum::extract::State;
use axum::Extension;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::auth::service::Claims;
use crate::error::AppError;
use crate::AppState;

#[derive(Serialize)]
pub struct SubscriptionResponse {
    pub plan: String,
    pub storage_limit: i64,
    pub storage_used: i64,
    pub expires_at: Option<String>,
}

#[derive(Deserialize)]
pub struct RedeemRequest {
    pub code: String,
}

#[derive(Serialize)]
pub struct RedeemResponse {
    pub plan: String,
    pub storage_limit: i64,
    pub expires_at: String,
}

pub async fn get_subscription(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<SubscriptionResponse>, AppError> {
    let sub = sqlx::query_as::<_, (String, i64, Option<String>)>(
        "SELECT plan, storage_limit, expires_at FROM subscriptions WHERE user_id = ?",
    )
    .bind(&claims.sub)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::Internal("Subscription not found".to_string()))?;

    let storage_used = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT COALESCE(SUM(COALESCE(compressed_bytes, size_bytes)), 0) FROM files WHERE user_id = ? AND status = 'uploaded'",
    )
    .bind(&claims.sub)
    .fetch_one(&state.db)
    .await?
    .unwrap_or(0);

    Ok(Json(SubscriptionResponse {
        plan: sub.0,
        storage_limit: sub.1,
        storage_used,
        expires_at: sub.2,
    }))
}

pub async fn redeem_code(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(req): Json<RedeemRequest>,
) -> Result<Json<RedeemResponse>, AppError> {
    let activation = sqlx::query_as::<_, (String, String, i64, String)>(
        "SELECT id, plan, duration_months, status FROM activation_codes WHERE code = ?",
    )
    .bind(&req.code)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Invalid activation code".to_string()))?;

    if activation.3 != "unused" {
        return Err(AppError::Conflict("Activation code has already been used".to_string()));
    }

    let plan = activation.1;
    let duration_months = activation.2;
    let storage_limit = match plan.as_str() {
        "pro" => 100_i64 * 1024 * 1024 * 1024,
        "max" => 500_i64 * 1024 * 1024 * 1024,
        _ => return Err(AppError::Validation("Invalid plan in activation code".to_string())),
    };

    // Calculate expiry
    let now = chrono::Utc::now().naive_utc();
    let expires_at = now + chrono::TimeDelta::days((duration_months * 30) as i64);

    // Mark code as used
    sqlx::query("UPDATE activation_codes SET status = 'used', used_by = ?, used_at = datetime('now') WHERE id = ?")
        .bind(&claims.sub)
        .bind(&activation.0)
        .execute(&state.db)
        .await?;

    // Upsert subscription
    let existing = sqlx::query_scalar::<_, Option<String>>(
        "SELECT plan FROM subscriptions WHERE user_id = ?",
    )
    .bind(&claims.sub)
    .fetch_optional(&state.db)
    .await?;

    if existing.is_some() {
        // Check if same plan → stack expiry
        let current_expiry = sqlx::query_scalar::<_, Option<String>>(
            "SELECT expires_at FROM subscriptions WHERE user_id = ?",
        )
        .bind(&claims.sub)
        .fetch_one(&state.db)
        .await?;

        let new_expires = if let Some(exp) = current_expiry {
            if let Ok(exp_date) = chrono::NaiveDateTime::parse_from_str(&exp, "%Y-%m-%d %H:%M:%S") {
                if exp_date > now {
                    exp_date + chrono::TimeDelta::days((duration_months * 30) as i64)
                } else {
                    expires_at
                }
            } else {
                expires_at
            }
        } else {
            expires_at
        };

        sqlx::query("UPDATE subscriptions SET plan = ?, storage_limit = ?, expires_at = ? WHERE user_id = ?")
            .bind(&plan)
            .bind(storage_limit)
            .bind(new_expires.to_string())
            .bind(&claims.sub)
            .execute(&state.db)
            .await?;
    } else {
        sqlx::query("INSERT INTO subscriptions (id, user_id, plan, storage_limit, expires_at) VALUES (?, ?, ?, ?, ?)")
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(&claims.sub)
            .bind(&plan)
            .bind(storage_limit)
            .bind(expires_at.to_string())
            .execute(&state.db)
            .await?;
    }

    Ok(Json(RedeemResponse {
        plan,
        storage_limit,
        expires_at: expires_at.to_string(),
    }))
}
