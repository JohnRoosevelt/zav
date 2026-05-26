use serde::{Deserialize, Serialize};

// --- Auth ---

#[derive(Serialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user: UserInfo,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct UserInfo {
    pub id: String,
    pub email: String,
}

// --- Files ---

#[derive(Serialize)]
pub struct PresignRequest {
    pub filename: String,
    pub mime_type: String,
    pub file_size: i64,
}

#[derive(Deserialize)]
pub struct PresignResponse {
    pub upload_url: String,
    pub file_key: String,
}

#[derive(Deserialize, Clone)]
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

#[derive(Serialize)]
pub struct UpdateCompressedRequest {
    pub compressed_bytes: i64,
}

// --- Subscription ---

#[derive(Deserialize, Clone)]
pub struct SubscriptionResponse {
    pub plan: String,
    pub storage_limit: i64,
    pub storage_used: i64,
    pub expires_at: Option<String>,
}

#[derive(Serialize)]
pub struct RedeemRequest {
    pub code: String,
}

// --- Admin ---

#[derive(Deserialize, Clone)]
pub struct SystemStats {
    pub total_users: i64,
    pub total_files: i64,
    pub total_storage_gb: String,
    pub active_subscriptions: PlanBreakdown,
    pub uploads_today: i64,
}

#[derive(Deserialize, Clone)]
pub struct PlanBreakdown {
    pub free: i64,
    pub pro: i64,
    pub max: i64,
}

#[derive(Deserialize, Clone)]
pub struct ActivationCode {
    pub id: String,
    pub code: String,
    pub plan: String,
    pub duration_months: i64,
    pub status: String,
    pub used_by: Option<String>,
    pub used_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct GenerateCodesRequest {
    pub plan: String,
    pub months: i64,
    pub count: i64,
}

#[derive(Deserialize, Clone)]
pub struct GenerateCodesResponse {
    pub codes: Vec<String>,
    pub count: i64,
}

// --- Error ---

#[derive(Deserialize, Debug)]
pub struct ApiErrorBody {
    pub title: Option<String>,
    pub detail: Option<String>,
    pub status: Option<u16>,
}

// --- Helpers ---

pub struct StorageStats {
    pub used_gb: String,
    pub limit_gb: String,
    pub used_bytes: i64,
    pub limit_bytes: i64,
    pub percent: f64,
}

impl From<&SubscriptionResponse> for StorageStats {
    fn from(sub: &SubscriptionResponse) -> Self {
        let used_gb = sub.storage_used as f64 / (1024.0 * 1024.0 * 1024.0);
        let limit_gb = sub.storage_limit as f64 / (1024.0 * 1024.0 * 1024.0);
        StorageStats {
            used_gb: format!("{:.2}", used_gb),
            limit_gb: format!("{:.2}", limit_gb),
            used_bytes: sub.storage_used,
            limit_bytes: sub.storage_limit,
            percent: if sub.storage_limit > 0 {
                (sub.storage_used as f64 / sub.storage_limit as f64) * 100.0
            } else {
                0.0
            },
        }
    }
}

pub fn format_file_size(bytes: i64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.2} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

pub fn get_savings_percent(original: i64, compressed: i64) -> String {
    if original == 0 {
        return "0%".to_string();
    }
    let saved = ((original - compressed) as f64 / original as f64) * 100.0;
    format!("{:.1}%", saved)
}

pub fn get_plan_display_name(plan: &str) -> &str {
    match plan {
        "free" => "Free",
        "pro" => "Pro",
        "max" => "Max",
        _ => plan,
    }
}
