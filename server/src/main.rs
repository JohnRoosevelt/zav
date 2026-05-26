mod admin;
#[cfg(test)]
mod api_test;
mod auth;
mod config;
mod db;
mod error;
mod files;
mod payment;
mod subscription;

use std::sync::Arc;

use axum::middleware;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use sqlx::SqlitePool;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<Config>,
    pub r2_client: Arc<files::r2::R2Client>,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let config = Config::from_env();
    let port = config.port;

    // Init logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "zav_server=info,tower_http=info".into()),
        )
        .json()
        .init();

    // Init database
    let pool = db::init_pool(&config.database_url).await;
    db::run_migrations(&pool).await;

    // Build R2 client and ensure bucket exists
    let r2_client = Arc::new(files::r2::R2Client::new(
        config.r2_endpoint.clone(),
        config.r2_access_key.clone(),
        config.r2_secret_key.clone(),
        config.r2_bucket.clone(),
    ));
    r2_client.ensure_bucket_exists().await;

    let state = AppState {
        db: pool,
        config: Arc::new(config),
        r2_client,
    };

    // Protected routes
    let protected = Router::new()
        .route("/api/auth/me", get(auth::handler::me))
        .route("/api/files", get(files::handler::list_files))
        .route("/api/files/presign", post(files::handler::presign_upload))
        .route("/api/files/:id/compressed", patch(files::handler::update_compressed))
        .route("/api/files/:id", delete(files::handler::delete_file))
        .route("/api/subscription", get(subscription::handler::get_subscription))
        .route("/api/subscription/redeem", post(subscription::handler::redeem_code))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth::middleware::auth_middleware));

    // Admin stats (protected)
    let admin_api = Router::new()
        .route("/api/admin/stats", get(admin::handler::stats))
        .route("/api/admin/codes", get(admin::handler::list_codes))
        .route("/api/admin/codes/generate", post(admin::handler::generate_codes))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth::middleware::auth_middleware));

    // Combine public + protected
    let app = Router::new()
        .route("/api/auth/register", post(auth::handler::register))
        .route("/api/auth/login", post(auth::handler::login))
        .route("/api/auth/refresh", post(auth::handler::refresh))
        .route("/admin", get(admin::handler::dashboard))
        .merge(protected)
        .merge(admin_api)
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(tower_http::cors::Any)
                .allow_methods(tower_http::cors::Any)
                .allow_headers(tower_http::cors::Any),
        )
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!("Server starting on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
