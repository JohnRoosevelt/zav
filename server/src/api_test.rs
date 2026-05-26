use axum::middleware;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use serde_json::Value;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

use crate::config::Config;
use crate::db;
use crate::files;
use crate::AppState;

/// Build a test Router with all routes (mirrors main.rs, no HTML page, no TraceLayer)
fn build_test_router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/api/auth/me", get(crate::auth::handler::me))
        .route("/api/files", get(crate::files::handler::list_files))
        .route("/api/files/presign", post(crate::files::handler::presign_upload))
        .route(
            "/api/files/:id/compressed",
            patch(crate::files::handler::update_compressed),
        )
        .route("/api/files/:id", delete(crate::files::handler::delete_file))
        .route(
            "/api/subscription",
            get(crate::subscription::handler::get_subscription),
        )
        .route(
            "/api/subscription/redeem",
            post(crate::subscription::handler::redeem_code),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            crate::auth::middleware::auth_middleware,
        ));

    let admin_api = Router::new()
        .route("/api/admin/stats", get(crate::admin::handler::stats))
        .route("/api/admin/codes", get(crate::admin::handler::list_codes))
        .route(
            "/api/admin/codes/generate",
            post(crate::admin::handler::generate_codes),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            crate::auth::middleware::auth_middleware,
        ));

    Router::new()
        .route("/api/auth/register", post(crate::auth::handler::register))
        .route("/api/auth/login", post(crate::auth::handler::login))
        .route("/api/auth/refresh", post(crate::auth::handler::refresh))
        .merge(protected)
        .merge(admin_api)
        .layer(CorsLayer::permissive())
        .with_state(state)
}

/// Create an in-memory DB, seed schema, and spawn the server on a random port.
/// Returns (reqwest::Client, base_url).
async fn spawn_test_app() -> (reqwest::Client, String) {
    let pool = db::init_pool("sqlite::memory:").await;
    db::run_migrations(&pool).await;

    let config = Arc::new(Config {
        port: 0,
        database_url: "sqlite::memory:".to_string(),
        jwt_secret: "test-secret-key-for-integration-tests".to_string(),
        jwt_expires_in: "15m".to_string(),
        jwt_refresh_expires_in: "30d".to_string(),
        r2_endpoint: None,
        r2_access_key: None,
        r2_secret_key: None,
        r2_bucket: None,
    });

    let r2_client = Arc::new(files::r2::R2Client::new(None, None, None, None));
    let state = AppState {
        db: pool,
        config,
        r2_client,
    };

    let app = build_test_router(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Failed to bind test server");
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{}", addr);

    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    // Brief grace period so the server is ready
    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

    (reqwest::Client::new(), base_url)
}

/// Helper: register a test user and return the access token + user id.
async fn register_user(
    client: &reqwest::Client,
    base: &str,
    email: &str,
    password: &str,
) -> (String, String) {
    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({ "email": email, "password": password }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        200,
        "Register failed for {}: {:?}",
        email,
        resp.text().await
    );
    let body: Value = resp.json().await.unwrap();
    let token = body["access_token"].as_str().unwrap().to_string();
    let uid = body["user"]["id"].as_str().unwrap().to_string();
    (token, uid)
}

/// Helper: insert an unused activation code directly into the DB.
/// Uses `reqwest` won't work (DB is in-process), so we return the pool-aware approach:
/// instead, we call the admin API to generate one, which is a better integration test anyway.

// ---------------------------------------------------------------------------
// Auth tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_auth_register_success() {
    let (client, base) = spawn_test_app().await;

    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({
            "email": "alice@example.com",
            "password": "secure123"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body["access_token"].as_str().is_some());
    assert!(body["refresh_token"].as_str().is_some());
    assert_eq!(body["user"]["email"], "alice@example.com");
}

#[tokio::test]
async fn test_auth_register_duplicate_email() {
    let (client, base) = spawn_test_app().await;

    // First register
    client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({
            "email": "bob@example.com",
            "password": "secure123"
        }))
        .send()
        .await
        .unwrap();

    // Duplicate
    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({
            "email": "bob@example.com",
            "password": "other456"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 409);
    let body: Value = resp.json().await.unwrap();
    assert!(body["detail"].as_str().unwrap().contains("already"));
}

#[tokio::test]
async fn test_auth_register_invalid_email() {
    let (client, base) = spawn_test_app().await;

    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({
            "email": "no-at",
            "password": "secure123"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 422);
}

#[tokio::test]
async fn test_auth_register_short_password() {
    let (client, base) = spawn_test_app().await;

    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({
            "email": "short@example.com",
            "password": "12345"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 422);
}

#[tokio::test]
async fn test_auth_login_success() {
    let (client, base) = spawn_test_app().await;
    register_user(&client, &base, "login@example.com", "mypassword").await;

    let resp = client
        .post(format!("{}/api/auth/login", base))
        .json(&serde_json::json!({
            "email": "login@example.com",
            "password": "mypassword"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body["access_token"].as_str().is_some());
    assert!(body["refresh_token"].as_str().is_some());
}

#[tokio::test]
async fn test_auth_login_wrong_password() {
    let (client, base) = spawn_test_app().await;
    register_user(&client, &base, "wrongpw@example.com", "correctpw").await;

    let resp = client
        .post(format!("{}/api/auth/login", base))
        .json(&serde_json::json!({
            "email": "wrongpw@example.com",
            "password": "wrongpassword"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 401);
}

#[tokio::test]
async fn test_auth_me_with_valid_token() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "me@example.com", "pw123456").await;

    let resp = client
        .get(format!("{}/api/auth/me", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["email"], "me@example.com");
}

#[tokio::test]
async fn test_auth_me_no_token() {
    let (client, base) = spawn_test_app().await;

    let resp = client
        .get(format!("{}/api/auth/me", base))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 401);
}

#[tokio::test]
async fn test_auth_refresh() {
    let (client, base) = spawn_test_app().await;

    // Register
    let resp = client
        .post(format!("{}/api/auth/register", base))
        .json(&serde_json::json!({
            "email": "refresh@example.com",
            "password": "pw123456"
        }))
        .send()
        .await
        .unwrap();
    let body: Value = resp.json().await.unwrap();
    let refresh_token = body["refresh_token"].as_str().unwrap().to_string();

    // Refresh
    let resp = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&serde_json::json!({ "refresh_token": refresh_token }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert!(body["access_token"].as_str().is_some());
    // Old refresh token is consumed — should get a new one
    assert_ne!(
        body["refresh_token"].as_str().unwrap(),
        refresh_token
    );
}

#[tokio::test]
async fn test_auth_refresh_invalid_token() {
    let (client, base) = spawn_test_app().await;

    let resp = client
        .post(format!("{}/api/auth/refresh", base))
        .json(&serde_json::json!({
            "refresh_token": "i-do-not-exist"
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 401);
}

// ---------------------------------------------------------------------------
// Subscription tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_subscription_default_free() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "sub@example.com", "pw123456").await;

    let resp = client
        .get(format!("{}/api/subscription", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["plan"], "free");
    assert_eq!(body["storage_limit"], 2147483648i64);
}

#[tokio::test]
async fn test_subscription_unauthorized_without_token() {
    let (client, base) = spawn_test_app().await;

    let resp = client
        .get(format!("{}/api/subscription", base))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 401);
}

#[tokio::test]
async fn test_subscription_redeem_valid_code() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "redeem@example.com", "pw123456").await;

    // Generate an activation code via admin API
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({
            "plan": "pro",
            "months": 1,
            "count": 1
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let gen: Value = resp.json().await.unwrap();
    let code = gen["codes"][0].as_str().unwrap().to_string();

    // Redeem
    let resp = client
        .post(format!("{}/api/subscription/redeem", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "code": code }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["plan"], "pro");
    // storage_limit for pro = 100 GB = 107374182400
    assert_eq!(body["storage_limit"], 107374182400i64);
    assert!(body["expires_at"].as_str().is_some());

    // Verify subscription updated
    let sub = client
        .get(format!("{}/api/subscription", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    let sub_body: Value = sub.json().await.unwrap();
    assert_eq!(sub_body["plan"], "pro");
}

#[tokio::test]
async fn test_subscription_redeem_invalid_code() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "badredeem@example.com", "pw123456").await;

    let resp = client
        .post(format!("{}/api/subscription/redeem", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "code": "ZAV-PRO-NONEXIST-1234" }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 404);
}

#[tokio::test]
async fn test_subscription_redeem_twice_fails() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "double@example.com", "pw123456").await;

    // Generate one code
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "plan": "pro", "months": 1, "count": 1 }))
        .send()
        .await
        .unwrap();
    let code = resp.json::<Value>().await.unwrap()["codes"][0]
        .as_str()
        .unwrap()
        .to_string();

    // First use — should succeed
    let r1 = client
        .post(format!("{}/api/subscription/redeem", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "code": &code }))
        .send()
        .await
        .unwrap();
    assert_eq!(r1.status(), 200);

    // Second use — should fail with Conflict
    let r2 = client
        .post(format!("{}/api/subscription/redeem", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "code": &code }))
        .send()
        .await
        .unwrap();
    assert_eq!(r2.status(), 409);
}

// ---------------------------------------------------------------------------
// File tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_files_list_empty() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "filelist@example.com", "pw123456").await;

    let resp = client
        .get(format!("{}/api/files", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    assert_eq!(resp.json::<Value>().await.unwrap().as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_files_presign_fails_without_r2() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "presign@example.com", "pw123456").await;

    let resp = client
        .post(format!("{}/api/files/presign", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({
            "filename": "test.mp4",
            "mime_type": "video/mp4",
            "file_size": 1048576  // 1 MB
        }))
        .send()
        .await
        .unwrap();

    // R2 not configured → should fail with internal error
    assert_eq!(resp.status(), 500);
}

#[tokio::test]
async fn test_files_presign_quota_exceeded() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "quota@example.com", "pw123456").await;

    // Try uploading 3 GB file (free plan limit is 2GB)
    let resp = client
        .post(format!("{}/api/files/presign", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({
            "filename": "huge.mp4",
            "mime_type": "video/mp4",
            "file_size": 3_221_225_472i64  // 3 GB
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 403); // QuotaExceeded → Forbidden
}

#[tokio::test]
async fn test_files_delete_not_found() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "delete@example.com", "pw123456").await;

    let resp = client
        .delete(format!("{}/api/files/{}", base, "nonexistent-id"))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 404);
}

// ---------------------------------------------------------------------------
// Admin tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_admin_stats() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "admin@example.com", "pw123456").await;

    let resp = client
        .get(format!("{}/api/admin/stats", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["total_users"], 1);
    assert!(body["total_files"].as_i64().is_some());
    assert!(body["active_subscriptions"]["free"].as_i64().is_some());
}

#[tokio::test]
async fn test_admin_codes_list_empty() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "codes@example.com", "pw123456").await;

    let resp = client
        .get(format!("{}/api/admin/codes", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    assert_eq!(resp.json::<Value>().await.unwrap().as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_admin_codes_generate_and_list() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "gencodes@example.com", "pw123456").await;

    // Generate 3 pro codes, 12-month
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({
            "plan": "pro",
            "months": 12,
            "count": 3
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let gen: Value = resp.json().await.unwrap();
    assert_eq!(gen["count"], 3);
    let codes = gen["codes"].as_array().unwrap();
    assert_eq!(codes.len(), 3);
    // Each code starts with ZAV-PRO-
    for c in codes {
        let s = c.as_str().unwrap();
        assert!(s.starts_with("ZAV-PRO-"), "Code format: {}", s);
    }

    // List — should show 3 codes
    let resp = client
        .get(format!("{}/api/admin/codes", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), 200);
    let list = resp.json::<Value>().await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 3);
    // Verify first entry
    let entry = &list[0];
    assert_eq!(entry["plan"], "pro");
    assert_eq!(entry["duration_months"], 12);
    assert_eq!(entry["status"], "unused");
}

#[tokio::test]
async fn test_admin_codes_generate_invalid_params() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "invalidgen@example.com", "pw123456").await;

    // Zero count
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "plan": "pro", "months": 1, "count": 0 }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 422);

    // Invalid plan
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "plan": "ultra", "months": 1, "count": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 422);

    // Invalid months
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "plan": "pro", "months": 6, "count": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 422);
}

#[tokio::test]
async fn test_admin_codes_status_filter() {
    let (client, base) = spawn_test_app().await;
    let (token, _) = register_user(&client, &base, "filter@example.com", "pw123456").await;

    // Generate 2 codes
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "plan": "pro", "months": 1, "count": 2 }))
        .send()
        .await
        .unwrap();
    let gen: Value = resp.json().await.unwrap();
    let code = gen["codes"][0].as_str().unwrap().to_string();

    // Redeem the first code
    client
        .post(format!("{}/api/subscription/redeem", base))
        .header("Authorization", format!("Bearer {}", token))
        .json(&serde_json::json!({ "code": &code }))
        .send()
        .await
        .unwrap();

    // Filter: unused → should have 1
    let resp = client
        .get(format!("{}/api/admin/codes?status=unused", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    let list = resp.json::<Value>().await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["status"], "unused");

    // Filter: used → should have 1
    let resp = client
        .get(format!("{}/api/admin/codes?status=used", base))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .unwrap();
    let list = resp.json::<Value>().await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["status"], "used");
}

#[tokio::test]
async fn test_admin_requires_auth() {
    let (client, base) = spawn_test_app().await;

    // Stats without token
    let resp = client
        .get(format!("{}/api/admin/stats", base))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);

    // Generate codes without token
    let resp = client
        .post(format!("{}/api/admin/codes/generate", base))
        .json(&serde_json::json!({ "plan": "pro", "months": 1, "count": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
}
