use anyhow::{anyhow, Result};
use reqwest::{header::CONTENT_TYPE, Url};
use serde::Deserialize;
use serde_json::json;
use shared_config::SupabaseConfig;

#[derive(Clone)]
pub struct SupabaseStorageClient {
    http_client: reqwest::Client,
    project_url: String,
    service_role_key: String,
}

#[derive(Debug, Deserialize)]
struct SignedUrlResponse {
    #[serde(rename = "signedURL")]
    signed_url: Option<String>,
    #[serde(rename = "signedUrl")]
    signed_url_alt: Option<String>,
}

impl SupabaseStorageClient {
    pub fn new(config: &SupabaseConfig) -> Result<Self> {
        Ok(Self {
            http_client: reqwest::Client::builder().build()?,
            project_url: config.project_url.clone(),
            service_role_key: config.service_role_key.clone(),
        })
    }

    pub async fn upload_object(
        &self,
        bucket: &str,
        path: &str,
        bytes: Vec<u8>,
        mime_type: &str,
    ) -> Result<()> {
        let url = self.storage_url(&["object", bucket], path)?;
        let response = self
            .http_client
            .post(url)
            .bearer_auth(&self.service_role_key)
            .header("apikey", &self.service_role_key)
            .header("x-upsert", "false")
            .header(CONTENT_TYPE, mime_type)
            .body(bytes)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<empty>".to_owned());
            return Err(anyhow!(
                "supabase storage upload failed with {status}: {body}"
            ));
        }

        Ok(())
    }

    pub async fn create_signed_url(
        &self,
        bucket: &str,
        path: &str,
        expires_in_seconds: u64,
    ) -> Result<String> {
        let url = self.storage_url(&["object", "sign", bucket], path)?;
        let response = self
            .http_client
            .post(url)
            .bearer_auth(&self.service_role_key)
            .header("apikey", &self.service_role_key)
            .json(&json!({
                "expiresIn": expires_in_seconds,
            }))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "<empty>".to_owned());
            return Err(anyhow!(
                "supabase storage signed url creation failed with {status}: {body}"
            ));
        }

        let payload: SignedUrlResponse = response.json().await?;
        let signed_path = payload
            .signed_url
            .or(payload.signed_url_alt)
            .ok_or_else(|| anyhow!("signed URL response missing signed URL"))?;

        Ok(format!(
            "{}/storage/v1{}",
            self.project_url.trim_end_matches('/'),
            signed_path
        ))
    }

    pub fn authenticated_object_url(&self, bucket: &str, path: &str) -> Result<String> {
        Ok(self
            .storage_url(&["object", "authenticated", bucket], path)?
            .to_string())
    }

    fn storage_url(&self, prefix_segments: &[&str], object_path: &str) -> Result<Url> {
        let mut url = Url::parse(&format!(
            "{}/storage/v1/",
            self.project_url.trim_end_matches('/')
        ))?;

        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| anyhow!("invalid Supabase project URL"))?;
            segments.clear();
            segments.push("storage");
            segments.push("v1");
            for segment in prefix_segments {
                segments.push(segment);
            }
            for segment in object_path.split('/').filter(|segment| !segment.is_empty()) {
                segments.push(segment);
            }
        }

        Ok(url)
    }
}
