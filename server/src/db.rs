use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

pub async fn init_pool(database_url: &str) -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
        .expect("Failed to create database pool");

    sqlx::query("PRAGMA journal_mode = WAL")
        .execute(&pool)
        .await
        .ok();

    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await
        .ok();

    pool
}

pub async fn run_migrations(pool: &SqlitePool) {
    let migration = include_str!("migrations/001_init.sql");
    sqlx::query(migration)
        .execute(pool)
        .await
        .expect("Failed to run migrations");
    tracing::info!("Database migrations applied");
}
