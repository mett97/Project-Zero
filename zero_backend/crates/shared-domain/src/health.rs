use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LiveHealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub environment: String,
}

impl LiveHealthResponse {
    pub fn ok(service: &'static str, environment: impl Into<String>) -> Self {
        Self {
            status: "alive",
            service,
            environment: environment.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DependencyStatus {
    pub name: &'static str,
    pub ok: bool,
    pub detail: Option<String>,
}

impl DependencyStatus {
    pub fn ok(name: &'static str) -> Self {
        Self {
            name,
            ok: true,
            detail: None,
        }
    }

    pub fn failed(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            ok: false,
            detail: Some(detail.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ReadyHealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub checks: Vec<DependencyStatus>,
}

impl ReadyHealthResponse {
    pub fn from_checks(service: &'static str, checks: Vec<DependencyStatus>) -> Self {
        let status = if checks.iter().all(|check| check.ok) {
            "ready"
        } else {
            "degraded"
        };

        Self {
            status,
            service,
            checks,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.status == "ready"
    }
}
