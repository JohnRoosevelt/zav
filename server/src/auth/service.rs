use axum::http::HeaderMap;
use chrono::{TimeDelta, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,       // user_id
    pub email: String,
    pub exp: usize,        // expiry timestamp
    pub iat: usize,        // issued at
}

pub fn generate_access_token(user_id: &str, email: &str, secret: &str, expires_in: &str) -> Result<String, AppError> {
    let exp_secs = parse_duration(expires_in)?;
    let now = Utc::now();
    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        iat: now.timestamp() as usize,
        exp: (now + TimeDelta::seconds(exp_secs as i64)).timestamp() as usize,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("JWT encoding error: {e}")))
}

pub fn generate_refresh_token() -> (String, String, chrono::NaiveDateTime) {
    let token = Uuid::new_v4().to_string();
    let expires_at = Utc::now() + TimeDelta::days(30);
    (token.clone(), token, expires_at.naive_utc())
}

pub fn verify_token(token: &str, secret: &str) -> Result<Claims, AppError> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )?;
    Ok(token_data.claims)
}

pub fn extract_bearer_token(headers: &HeaderMap) -> Result<&str, AppError> {
    headers
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(|| AppError::Unauthorized("Missing or invalid Authorization header".to_string()))
}

fn parse_duration(s: &str) -> Result<u64, AppError> {
    let s = s.trim();
    if let Some(num) = s.strip_suffix('m') {
        num.parse::<u64>().map(|n| n * 60).map_err(|_| AppError::Internal(format!("Invalid duration: {s}")))
    } else if let Some(num) = s.strip_suffix('h') {
        num.parse::<u64>().map(|n| n * 3600).map_err(|_| AppError::Internal(format!("Invalid duration: {s}")))
    } else if let Some(num) = s.strip_suffix('d') {
        num.parse::<u64>().map(|n| n * 86400).map_err(|_| AppError::Internal(format!("Invalid duration: {s}")))
    } else if let Some(num) = s.strip_suffix('s') {
        num.parse::<u64>().map_err(|_| AppError::Internal(format!("Invalid duration: {s}")))
    } else {
        s.parse::<u64>().map_err(|_| AppError::Internal(format!("Invalid duration: {s}")))
    }
}
