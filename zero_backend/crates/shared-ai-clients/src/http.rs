use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use shared_config::{AiClientPolicyConfig, AiServiceConfig};

use crate::error::AiServiceError;

#[derive(Debug, Clone)]
pub struct ServiceCall<T> {
    pub payload: T,
    pub response_json: Value,
    pub latency_ms: i32,
}

#[derive(Debug, Clone)]
pub struct InternalServiceClient {
    pub name: &'static str,
    pub base_url: String,
    http_client: reqwest::Client,
    policy: AiClientPolicyConfig,
    circuit_state: Arc<Mutex<CircuitState>>,
}

#[derive(Debug, Default)]
struct CircuitState {
    consecutive_failures: u32,
    open_until: Option<Instant>,
}

impl InternalServiceClient {
    pub fn new(
        name: &'static str,
        config: &AiServiceConfig,
        auth_token: &str,
        policy: AiClientPolicyConfig,
    ) -> Result<Self, AiServiceError> {
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {auth_token}")).map_err(|error| {
                AiServiceError::Serialization {
                    service_name: name.to_owned(),
                    message: error.to_string(),
                }
            })?,
        );

        let http_client = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_millis(policy.request_timeout_ms))
            .build()
            .map_err(|error| AiServiceError::Transport {
                service_name: name.to_owned(),
                message: error.to_string(),
            })?;

        Ok(Self {
            name,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            http_client,
            policy,
            circuit_state: Arc::new(Mutex::new(CircuitState::default())),
        })
    }

    pub fn health_url(&self) -> String {
        format!("{}/health/ready", self.base_url)
    }

    pub async fn ready(&self) -> Result<(), AiServiceError> {
        self.get_json::<Value>("/health/ready").await.map(|_| ())
    }

    pub async fn post_json<TReq, TResp>(
        &self,
        path: &str,
        payload: &TReq,
    ) -> Result<ServiceCall<TResp>, AiServiceError>
    where
        TReq: Serialize,
        TResp: DeserializeOwned + Serialize,
    {
        let request_json =
            serde_json::to_value(payload).map_err(|error| AiServiceError::Serialization {
                service_name: self.name.to_owned(),
                message: error.to_string(),
            })?;
        self.execute_json(reqwest::Method::POST, path, Some(request_json))
            .await
    }

    pub async fn get_json<TResp>(&self, path: &str) -> Result<ServiceCall<TResp>, AiServiceError>
    where
        TResp: DeserializeOwned + Serialize,
    {
        self.execute_json::<TResp>(reqwest::Method::GET, path, None)
            .await
    }

    async fn execute_json<TResp>(
        &self,
        method: reqwest::Method,
        path: &str,
        request_json: Option<Value>,
    ) -> Result<ServiceCall<TResp>, AiServiceError>
    where
        TResp: DeserializeOwned + Serialize,
    {
        self.ensure_circuit_closed()?;
        let url = format!("{}{}", self.base_url, path);
        let span = tracing::info_span!(
            "ai_service_request",
            service = self.name,
            method = %method,
            path,
        );
        let _entered = span.enter();

        let attempts = self.policy.max_retries.saturating_add(1);
        let mut last_error: Option<AiServiceError> = None;

        for attempt in 1..=attempts {
            tracing::debug!(service = self.name, attempt, attempts, "sending AI request");
            let started_at = Instant::now();

            let mut request_builder = self.http_client.request(method.clone(), &url);
            if let Some(request_json) = &request_json {
                request_builder = request_builder.json(request_json);
            }

            match request_builder.send().await {
                Ok(response) => {
                    let latency_ms = started_at.elapsed().as_millis().min(i32::MAX as u128) as i32;
                    let status = response.status();
                    let body =
                        response
                            .text()
                            .await
                            .map_err(|error| AiServiceError::Transport {
                                service_name: self.name.to_owned(),
                                message: error.to_string(),
                            })?;

                    if !status.is_success() {
                        let error = AiServiceError::HttpStatus {
                            service_name: self.name.to_owned(),
                            status_code: status.as_u16(),
                            body,
                        };
                        if self.should_retry(&error, attempt, attempts) {
                            self.sleep_before_retry(attempt).await;
                            last_error = Some(error);
                            continue;
                        }

                        self.record_failure(&error);
                        self.capture_failure(&error);
                        return Err(error);
                    }

                    let response_json = if body.trim().is_empty() {
                        Value::Object(Default::default())
                    } else {
                        serde_json::from_str::<Value>(&body).map_err(|error| {
                            let error = AiServiceError::InvalidResponse {
                                service_name: self.name.to_owned(),
                                message: error.to_string(),
                            };
                            self.record_failure(&error);
                            self.capture_failure(&error);
                            error
                        })?
                    };

                    let payload = serde_json::from_value::<TResp>(response_json.clone()).map_err(
                        |error| {
                            let error = AiServiceError::InvalidResponse {
                                service_name: self.name.to_owned(),
                                message: error.to_string(),
                            };
                            self.record_failure(&error);
                            self.capture_failure(&error);
                            error
                        },
                    )?;

                    self.record_success();
                    tracing::info!(
                        service = self.name,
                        status_code = status.as_u16(),
                        latency_ms,
                        "AI request completed"
                    );
                    return Ok(ServiceCall {
                        payload,
                        response_json,
                        latency_ms,
                    });
                }
                Err(error) => {
                    let service_error = AiServiceError::Transport {
                        service_name: self.name.to_owned(),
                        message: error.to_string(),
                    };
                    if self.should_retry(&service_error, attempt, attempts) {
                        self.sleep_before_retry(attempt).await;
                        last_error = Some(service_error);
                        continue;
                    }

                    self.record_failure(&service_error);
                    self.capture_failure(&service_error);
                    return Err(service_error);
                }
            }
        }

        let error = last_error.unwrap_or_else(|| AiServiceError::Transport {
            service_name: self.name.to_owned(),
            message: "AI request failed without a concrete error".to_owned(),
        });
        self.record_failure(&error);
        self.capture_failure(&error);
        Err(error)
    }

    fn ensure_circuit_closed(&self) -> Result<(), AiServiceError> {
        let mut state = self
            .circuit_state
            .lock()
            .expect("AI client circuit state lock poisoned");

        if let Some(open_until) = state.open_until {
            if Instant::now() < open_until {
                let error = AiServiceError::CircuitOpen {
                    service_name: self.name.to_owned(),
                };
                self.capture_failure(&error);
                return Err(error);
            }

            state.open_until = None;
            state.consecutive_failures = 0;
        }

        Ok(())
    }

    fn should_retry(&self, error: &AiServiceError, attempt: usize, max_attempts: usize) -> bool {
        error.is_retryable() && attempt < max_attempts
    }

    async fn sleep_before_retry(&self, attempt: usize) {
        let multiplier = 2_u64.saturating_pow((attempt.saturating_sub(1)) as u32);
        let delay_ms = self.policy.retry_base_delay_ms.saturating_mul(multiplier);
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
    }

    fn record_success(&self) {
        let mut state = self
            .circuit_state
            .lock()
            .expect("AI client circuit state lock poisoned");
        state.consecutive_failures = 0;
        state.open_until = None;
    }

    fn record_failure(&self, error: &AiServiceError) {
        let mut state = self
            .circuit_state
            .lock()
            .expect("AI client circuit state lock poisoned");
        state.consecutive_failures = state.consecutive_failures.saturating_add(1);
        if state.consecutive_failures >= self.policy.circuit_breaker_failure_threshold {
            state.open_until =
                Some(Instant::now() + Duration::from_millis(self.policy.circuit_breaker_open_ms));
            tracing::warn!(
                service = self.name,
                failures = state.consecutive_failures,
                "AI circuit breaker opened"
            );
        }
        tracing::warn!(service = self.name, error = %error, "AI request failed");
    }

    fn capture_failure(&self, error: &AiServiceError) {
        sentry::with_scope(
            |scope| {
                scope.set_tag("ai_service", self.name);
                if let Some(status_code) = error.status_code() {
                    scope.set_tag("status_code", status_code.to_string());
                }
            },
            || {
                sentry::capture_message(
                    &format!("AI client failure for {}: {}", self.name, error),
                    if error.is_retryable() {
                        sentry::Level::Warning
                    } else {
                        sentry::Level::Error
                    },
                );
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use shared_config::{AiClientPolicyConfig, AiServiceConfig};

    use super::InternalServiceClient;
    use crate::error::AiServiceError;

    fn test_policy() -> AiClientPolicyConfig {
        AiClientPolicyConfig {
            request_timeout_ms: 2_000,
            max_retries: 1,
            retry_base_delay_ms: 10,
            circuit_breaker_failure_threshold: 1,
            circuit_breaker_open_ms: 100,
        }
    }

    fn test_client() -> InternalServiceClient {
        let client = InternalServiceClient::new(
            "embeddings-service",
            &AiServiceConfig {
                base_url: "http://example.invalid".to_owned(),
            },
            "token",
            test_policy(),
        )
        .expect("client");
        client
    }

    #[test]
    fn retries_once_for_retryable_errors() {
        let client = test_client();
        let error = AiServiceError::HttpStatus {
            service_name: "embeddings-service".to_owned(),
            status_code: 503,
            body: "{\"detail\":\"transient\"}".to_owned(),
        };

        assert!(client.should_retry(&error, 1, 2));
        assert!(!client.should_retry(&error, 2, 2));
    }

    #[test]
    fn opens_circuit_after_threshold() {
        let client = test_client();
        let error = AiServiceError::Transport {
            service_name: "embeddings-service".to_owned(),
            message: "connection reset".to_owned(),
        };

        client.record_failure(&error);

        assert!(matches!(
            client.ensure_circuit_closed().expect_err("circuit open"),
            crate::error::AiServiceError::CircuitOpen { .. }
        ));
    }

    #[tokio::test]
    async fn backoff_sleep_runs_without_panicking() {
        let client = test_client();
        let started_at = std::time::Instant::now();
        client.sleep_before_retry(1).await;
        assert!(started_at.elapsed() >= Duration::from_millis(1));
    }
}
