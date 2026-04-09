use backend_api_rust::build_rocket;
use shared_config::ApiConfig;
use shared_telemetry::init_telemetry;
use url::Url;

const SERVICE_NAME: &str = "backend-api-rust";

#[rocket::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    apply_shopify_cli_host_service_overrides();

    let config = ApiConfig::from_env()?;
    let _sentry = init_telemetry(SERVICE_NAME, &config.runtime);
    let rocket = build_rocket(config).await?;

    rocket.launch().await?;
    Ok(())
}

fn apply_shopify_cli_host_service_overrides() {
    if !running_under_shopify_cli_web_process() {
        return;
    }

    remap_service_url_to_localhost("REDIS_URL", "redis", 6379);
    remap_service_url_to_localhost("EMBEDDINGS_SERVICE_URL", "embeddings-service", 8101);
    remap_service_url_to_localhost(
        "SEMANTIC_SEARCH_SERVICE_URL",
        "semantic-search-service",
        8102,
    );
    remap_service_url_to_localhost("INTENT_SERVICE_URL", "intent-service", 8103);
    remap_service_url_to_localhost("RECOMMENDATION_SERVICE_URL", "recommendation-service", 8104);
    remap_service_url_to_localhost(
        "DOCUMENT_PROCESSING_SERVICE_URL",
        "document-processing-service",
        8105,
    );
}

fn running_under_shopify_cli_web_process() -> bool {
    std::env::var_os("HOST").is_some()
        || std::env::var_os("APP_URL").is_some()
        || std::env::var_os("PORT").is_some()
        || std::env::var_os("SERVER_PORT").is_some()
}

fn remap_service_url_to_localhost(key: &str, docker_host: &str, local_port: u16) {
    let Ok(raw) = std::env::var(key) else {
        return;
    };
    let Some(remapped) = remap_service_url(&raw, docker_host, local_port) else {
        return;
    };

    unsafe {
        std::env::set_var(key, remapped);
    }
}

fn remap_service_url(raw: &str, docker_host: &str, local_port: u16) -> Option<String> {
    let mut url = Url::parse(raw).ok()?;
    if url.host_str()? != docker_host {
        return None;
    }

    url.set_host(Some("127.0.0.1")).ok()?;
    url.set_port(Some(local_port)).ok()?;
    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::remap_service_url;

    #[test]
    fn remaps_http_service_urls_to_local_ports() {
        let remapped = remap_service_url(
            "http://recommendation-service:8080/api/recommendations?top_k=8",
            "recommendation-service",
            8104,
        );

        assert_eq!(
            remapped.as_deref(),
            Some("http://127.0.0.1:8104/api/recommendations?top_k=8")
        );
    }

    #[test]
    fn remaps_redis_service_urls_to_local_ports() {
        let remapped = remap_service_url("redis://redis:6379/0", "redis", 6379);

        assert_eq!(remapped.as_deref(), Some("redis://127.0.0.1:6379/0"));
    }

    #[test]
    fn leaves_non_docker_hosts_unchanged() {
        assert_eq!(
            remap_service_url("http://127.0.0.1:8104", "recommendation-service", 8104),
            None
        );
    }
}
