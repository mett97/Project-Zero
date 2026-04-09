use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum AiServiceError {
    #[error("circuit open for {service_name}")]
    CircuitOpen { service_name: String },
    #[error("transport error from {service_name}: {message}")]
    Transport {
        service_name: String,
        message: String,
    },
    #[error("serialization error for {service_name}: {message}")]
    Serialization {
        service_name: String,
        message: String,
    },
    #[error("invalid response from {service_name}: {message}")]
    InvalidResponse {
        service_name: String,
        message: String,
    },
    #[error("{service_name} returned status {status_code}: {body}")]
    HttpStatus {
        service_name: String,
        status_code: u16,
        body: String,
    },
}

impl AiServiceError {
    pub fn service_name(&self) -> &str {
        match self {
            Self::CircuitOpen { service_name }
            | Self::Transport { service_name, .. }
            | Self::Serialization { service_name, .. }
            | Self::InvalidResponse { service_name, .. }
            | Self::HttpStatus { service_name, .. } => service_name,
        }
    }

    pub fn status_code(&self) -> Option<u16> {
        match self {
            Self::HttpStatus { status_code, .. } => Some(*status_code),
            _ => None,
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::CircuitOpen { .. } => true,
            Self::Transport { .. } => true,
            Self::Serialization { .. } | Self::InvalidResponse { .. } => false,
            Self::HttpStatus { status_code, .. } => *status_code == 429 || *status_code >= 500,
        }
    }

    pub fn body(&self) -> Option<&str> {
        match self {
            Self::HttpStatus { body, .. } => Some(body),
            _ => None,
        }
    }
}
