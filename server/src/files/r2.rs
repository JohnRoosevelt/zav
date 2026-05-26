use rusty_s3::actions::{CreateBucket, PutObject, S3Action};
use rusty_s3::{Bucket, Credentials, UrlStyle};
use std::sync::Arc;
use std::time::Duration;

use crate::error::AppError;

#[derive(Clone)]
pub struct R2Client {
    bucket: Option<Arc<Bucket>>,
    credentials: Option<Arc<Credentials>>,
}

impl R2Client {
    pub fn new(
        endpoint: Option<String>,
        access_key: Option<String>,
        secret_key: Option<String>,
        bucket_name: Option<String>,
    ) -> Self {
        let (bucket, credentials) = match (endpoint, access_key, secret_key, bucket_name) {
            (Some(endpoint), Some(access_key), Some(secret_key), Some(bucket_name)) => {
                let url: url::Url = endpoint.parse().expect("Invalid R2_ENDPOINT URL");
                let bucket = Arc::new(
                    Bucket::new(url, UrlStyle::Path, bucket_name, "auto")
                        .expect("Invalid R2 bucket config"),
                );
                let credentials = Arc::new(Credentials::new(access_key, secret_key));
                (Some(bucket), Some(credentials))
            }
            _ => {
                tracing::warn!("R2 not configured — presigned uploads will fail");
                (None, None)
            }
        };

        Self { bucket, credentials }
    }

    pub fn is_configured(&self) -> bool {
        self.bucket.is_some() && self.credentials.is_some()
    }

    pub async fn ensure_bucket_exists(&self) {
        let (bucket, credentials) = match (&self.bucket, &self.credentials) {
            (Some(b), Some(c)) => (b, c),
            _ => return,
        };

        let action = CreateBucket::new(bucket.as_ref(), credentials.as_ref());
        let url = action.sign(Duration::from_secs(3600));

        let client = reqwest::Client::new();
        let resp = client.put(&url.to_string()).send().await;

        match resp {
            Ok(r) if r.status().is_success() => {
                tracing::info!("R2 bucket created/confirmed");
            }
            Ok(r) if r.status().as_u16() == 409 => {
                tracing::info!("R2 bucket already exists");
            }
            Ok(r) => {
                tracing::warn!(
                    "R2 bucket check returned {} — may still work for uploads",
                    r.status()
                );
            }
            Err(e) => {
                tracing::warn!("Failed to verify R2 bucket: {e}");
            }
        }
    }

    pub fn generate_upload_url(&self, key: &str) -> Result<String, AppError> {
        let bucket = self.bucket.as_ref().ok_or_else(|| {
            AppError::Internal(
                "R2 not configured. Set R2_ENDPOINT, R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY, and R2_BUCKET."
                    .to_string(),
            )
        })?;
        let credentials = self.credentials.as_ref().ok_or_else(|| {
            AppError::Internal("R2 credentials not configured.".to_string())
        })?;

        let action = PutObject::new(bucket.as_ref(), Some(credentials.as_ref()), key);
        let url = action.sign(Duration::from_secs(3600));

        Ok(url.to_string())
    }
}
