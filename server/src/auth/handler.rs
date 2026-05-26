use axum::extract::State;
use axum::Extension;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::service::{generate_access_token, generate_refresh_token, Claims};
use crate::error::AppError;
use crate::AppState;

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user: UserResponse,
}

#[derive(Serialize)]
pub struct UserResponse {
    pub id: String,
    pub email: String,
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    if req.email.is_empty() || !req.email.contains('@') {
        return Err(AppError::Validation("Invalid email".to_string()));
    }
    if req.password.len() < 6 {
        return Err(AppError::Validation("Password must be at least 6 characters".to_string()));
    }

    let existing = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE email = ?")
        .bind(&req.email)
        .fetch_one(&state.db)
        .await?;

    if existing > 0 {
        return Err(AppError::Conflict("Email already registered".to_string()));
    }

    let user_id = Uuid::new_v4().to_string();
    let password_hash = bcrypt::hash(&req.password, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::Internal(format!("Hashing error: {e}")))?;

    sqlx::query("INSERT INTO users (id, email, password_hash) VALUES (?, ?, ?)")
        .bind(&user_id)
        .bind(&req.email)
        .bind(&password_hash)
        .execute(&state.db)
        .await?;

    // Create free subscription
    sqlx::query("INSERT INTO subscriptions (id, user_id, plan, storage_limit) VALUES (?, ?, 'free', 2147483648)")
        .bind(Uuid::new_v4().to_string())
        .bind(&user_id)
        .execute(&state.db)
        .await?;

    let access_token = generate_access_token(&user_id, &req.email, &state.config.jwt_secret, &state.config.jwt_expires_in)?;
    let (refresh_id, refresh_token, expires_at) = generate_refresh_token();
    let refresh_hash = bcrypt::hash(&refresh_token, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::Internal(format!("Hashing error: {e}")))?;

    sqlx::query("INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&refresh_id)
        .bind(&user_id)
        .bind(&refresh_hash)
        .bind(expires_at.to_string())
        .execute(&state.db)
        .await?;

    Ok(Json(AuthResponse {
        access_token,
        refresh_token,
        user: UserResponse { id: user_id, email: req.email },
    }))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let user = sqlx::query_as::<_, (String, String, String)>(
        "SELECT id, email, password_hash FROM users WHERE email = ?",
    )
    .bind(&req.email)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::Unauthorized("Invalid email or password".to_string()))?;

    let valid = bcrypt::verify(&req.password, &user.2)
        .map_err(|e| AppError::Internal(format!("Bcrypt error: {e}")))?;

    if !valid {
        return Err(AppError::Unauthorized("Invalid email or password".to_string()));
    }

    let access_token = generate_access_token(&user.0, &user.1, &state.config.jwt_secret, &state.config.jwt_expires_in)?;
    let (refresh_id, refresh_token, expires_at) = generate_refresh_token();
    let refresh_hash = bcrypt::hash(&refresh_token, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::Internal(format!("Hashing error: {e}")))?;

    sqlx::query("INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&refresh_id)
        .bind(&user.0)
        .bind(&refresh_hash)
        .bind(expires_at.to_string())
        .execute(&state.db)
        .await?;

    Ok(Json(AuthResponse {
        access_token,
        refresh_token,
        user: UserResponse { id: user.0, email: user.1 },
    }))
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let tokens = sqlx::query_as::<_, (String, String, String, String)>(
        "SELECT rt.id, rt.token_hash, rt.user_id, u.email FROM refresh_tokens rt JOIN users u ON u.id = rt.user_id WHERE rt.expires_at > datetime('now')",
    )
    .fetch_all(&state.db)
    .await?;

    let matched = tokens.into_iter().find(|(_, hash, _, _)| {
        bcrypt::verify(&req.refresh_token, hash).unwrap_or(false)
    });

    let (token_id, _, user_id, email) = matched
        .ok_or_else(|| AppError::Unauthorized("Invalid or expired refresh token".to_string()))?;

    // Delete used refresh token
    sqlx::query("DELETE FROM refresh_tokens WHERE id = ?")
        .bind(&token_id)
        .execute(&state.db)
        .await?;

    let access_token = generate_access_token(&user_id, &email, &state.config.jwt_secret, &state.config.jwt_expires_in)?;
    let (new_refresh_id, new_refresh_token, expires_at) = generate_refresh_token();
    let refresh_hash = bcrypt::hash(&new_refresh_token, bcrypt::DEFAULT_COST)
        .map_err(|e| AppError::Internal(format!("Hashing error: {e}")))?;

    sqlx::query("INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&new_refresh_id)
        .bind(&user_id)
        .bind(&refresh_hash)
        .bind(expires_at.to_string())
        .execute(&state.db)
        .await?;

    Ok(Json(AuthResponse {
        access_token,
        refresh_token: new_refresh_token,
        user: UserResponse { id: user_id, email },
    }))
}

pub async fn me(
    Extension(claims): Extension<Claims>,
) -> Json<UserResponse> {
    Json(UserResponse {
        id: claims.sub,
        email: claims.email,
    })
}
