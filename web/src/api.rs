use crate::types::*;

const API_BASE: &str = "http://localhost:3000";
const STORAGE_KEY_REFRESH: &str = "zav_refresh";
const STORAGE_KEY_USER: &str = "zav_user";

// --- localStorage helpers (using web-sys) ---

fn get_storage() -> Option<web_sys::Storage> {
    let window = web_sys::window()?;
    window.local_storage().ok()?
}

fn storage_set(key: &str, value: &str) {
    if let Some(storage) = get_storage() {
        storage.set_item(key, value).ok();
    }
}

fn storage_get(key: &str) -> Option<String> {
    let storage = get_storage()?;
    storage.get_item(key).ok()?
}

fn storage_remove(key: &str) {
    if let Some(storage) = get_storage() {
        storage.remove_item(key).ok();
    }
}

// --- Auth state management ---

pub struct AuthState {
    pub access_token: Option<String>,
    pub user: Option<UserInfo>,
}

impl AuthState {
    pub fn is_logged_in(&self) -> bool {
        self.access_token.is_some()
    }

    pub fn persist(refresh_token: &str, user: &UserInfo) {
        storage_set(STORAGE_KEY_REFRESH, refresh_token);
        let user_json = serde_json::to_string(user).unwrap_or_default();
        storage_set(STORAGE_KEY_USER, &user_json);
    }

    pub fn get_saved_refresh_token() -> Option<String> {
        storage_get(STORAGE_KEY_REFRESH)
    }

    pub fn get_saved_user() -> Option<UserInfo> {
        storage_get(STORAGE_KEY_USER)
            .and_then(|json| serde_json::from_str(&json).ok())
    }

    pub fn clear() {
        storage_remove(STORAGE_KEY_REFRESH);
        storage_remove(STORAGE_KEY_USER);
    }
}

// --- HTTP helpers ---

fn http_client() -> reqwest::Client {
    reqwest::Client::new()
}

async fn api<T: serde::de::DeserializeOwned>(
    method: reqwest::Method,
    path: &str,
    body: Option<&str>,
    auth_token: Option<&str>,
) -> Result<T, String> {
    let url = format!("{}{}", API_BASE, path);
    let mut req = http_client()
        .request(method.clone(), &url)
        .header("Content-Type", "application/json");

    if let Some(token) = auth_token {
        req = req.header("Authorization", format!("Bearer {}", token));
    }

    if let Some(json_body) = body {
        req = req.body(json_body.to_string());
    }

    let resp = req.send().await.map_err(|e| format!("Network error: {}", e))?;
    let status = resp.status();

    if status.is_success() {
        if status == 204 {
            serde_json::from_str("null").map_err(|e| format!("Parse error: {}", e))
        } else {
            resp.json::<T>().await.map_err(|e| format!("Parse error: {}", e))
        }
    } else {
        let error_text = resp.text().await.unwrap_or_default();
        let error_body: Result<ApiErrorBody, _> = serde_json::from_str(&error_text);
        match error_body {
            Ok(body) => Err(body.detail.unwrap_or_else(|| format!("HTTP {}", status))),
            Err(_) => Err(format!("HTTP {}: {}", status, error_text)),
        }
    }
}

/// Try to refresh the access token. Returns new access_token on success.
pub async fn try_refresh() -> Result<String, String> {
    let refresh_token = AuthState::get_saved_refresh_token().ok_or("未登录")?;
    let body = serde_json::to_string(&RefreshRequest { refresh_token }).unwrap();
    let resp: AuthResponse = api(
        reqwest::Method::POST,
        "/api/auth/refresh",
        Some(&body),
        None,
    )
    .await?;
    AuthState::persist(&resp.refresh_token, &resp.user);
    Ok(resp.access_token)
}

// --- Public API functions ---

pub async fn register(email: &str, password: &str) -> Result<AuthResponse, String> {
    let body = serde_json::to_string(&RegisterRequest {
        email: email.to_string(),
        password: password.to_string(),
    })
    .unwrap();
    api::<AuthResponse>(reqwest::Method::POST, "/api/auth/register", Some(&body), None).await
}

pub async fn login(email: &str, password: &str) -> Result<AuthResponse, String> {
    let body = serde_json::to_string(&LoginRequest {
        email: email.to_string(),
        password: password.to_string(),
    })
    .unwrap();
    api::<AuthResponse>(reqwest::Method::POST, "/api/auth/login", Some(&body), None).await
}

pub async fn fetch_files(access_token: &str) -> Result<Vec<FileResponse>, String> {
    api::<Vec<FileResponse>>(reqwest::Method::GET, "/api/files", None, Some(access_token)).await
}

pub async fn presign_upload(
    access_token: &str,
    filename: &str,
    mime_type: &str,
    file_size: i64,
) -> Result<PresignResponse, String> {
    let body = serde_json::to_string(&PresignRequest {
        filename: filename.to_string(),
        mime_type: mime_type.to_string(),
        file_size,
    })
    .unwrap();
    api::<PresignResponse>(
        reqwest::Method::POST,
        "/api/files/presign",
        Some(&body),
        Some(access_token),
    )
    .await
}

pub async fn update_compressed(
    access_token: &str,
    file_id: &str,
    compressed_bytes: i64,
) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&UpdateCompressedRequest { compressed_bytes }).unwrap();
    let path = format!("/api/files/{}/compressed", file_id);
    api::<serde_json::Value>(reqwest::Method::PATCH, &path, Some(&body), Some(access_token)).await
}

pub async fn delete_file(access_token: &str, file_id: &str) -> Result<serde_json::Value, String> {
    let path = format!("/api/files/{}", file_id);
    api::<serde_json::Value>(reqwest::Method::DELETE, &path, None, Some(access_token)).await
}

pub async fn fetch_subscription(access_token: &str) -> Result<SubscriptionResponse, String> {
    api::<SubscriptionResponse>(reqwest::Method::GET, "/api/subscription", None, Some(access_token)).await
}

pub async fn redeem_code(access_token: &str, code: &str) -> Result<serde_json::Value, String> {
    let body = serde_json::to_string(&RedeemRequest {
        code: code.to_string(),
    })
    .unwrap();
    api::<serde_json::Value>(
        reqwest::Method::POST,
        "/api/subscription/redeem",
        Some(&body),
        Some(access_token),
    )
    .await
}

pub async fn fetch_admin_stats(access_token: &str) -> Result<SystemStats, String> {
    api::<SystemStats>(reqwest::Method::GET, "/api/admin/stats", None, Some(access_token)).await
}

pub async fn fetch_admin_codes(
    access_token: &str,
    status_filter: Option<&str>,
) -> Result<Vec<ActivationCode>, String> {
    let path = match status_filter {
        Some(s) => format!("/api/admin/codes?status={}", s),
        None => "/api/admin/codes".to_string(),
    };
    api::<Vec<ActivationCode>>(reqwest::Method::GET, &path, None, Some(access_token)).await
}

pub async fn admin_generate_codes(
    access_token: &str,
    plan: &str,
    months: i64,
    count: i64,
) -> Result<GenerateCodesResponse, String> {
    let body = serde_json::to_string(&GenerateCodesRequest {
        plan: plan.to_string(),
        months,
        count,
    })
    .unwrap();
    api::<GenerateCodesResponse>(
        reqwest::Method::POST,
        "/api/admin/codes/generate",
        Some(&body),
        Some(access_token),
    )
    .await
}

/// Upload file data to R2 using presigned URL.
pub async fn upload_to_r2(upload_url: &str, data: &[u8], mime_type: &str) -> Result<(), String> {
    let resp = http_client()
        .put(upload_url)
        .header("Content-Type", mime_type)
        .body(data.to_vec())
        .send()
        .await
        .map_err(|e| format!("上传失败: {}", e))?;

    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("上传失败: HTTP {}", resp.status()))
    }
}
