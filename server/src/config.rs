use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_expires_in: String,
    pub jwt_refresh_expires_in: String,
    pub r2_endpoint: Option<String>,
    pub r2_access_key: Option<String>,
    pub r2_secret_key: Option<String>,
    pub r2_bucket: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            port: env::var("PORT").unwrap_or_else(|_| "3000".to_string()).parse().expect("PORT must be a number"),
            database_url: env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:zav.db?mode=rwc".to_string()),
            jwt_secret: Self::required("JWT_SECRET"),
            jwt_expires_in: env::var("JWT_EXPIRES_IN").unwrap_or_else(|_| "15m".to_string()),
            jwt_refresh_expires_in: env::var("JWT_REFRESH_EXPIRES_IN").unwrap_or_else(|_| "30d".to_string()),
            r2_endpoint: env::var("R2_ENDPOINT").ok(),
            r2_access_key: env::var("R2_ACCESS_KEY_ID").ok(),
            r2_secret_key: env::var("R2_SECRET_ACCESS_KEY").ok(),
            r2_bucket: env::var("R2_BUCKET").ok(),
        }
    }

    fn required(name: &str) -> String {
        env::var(name).unwrap_or_else(|_| panic!("Missing required env var: {name}"))
    }
}
