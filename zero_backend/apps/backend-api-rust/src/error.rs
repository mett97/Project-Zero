use anyhow::Error as AnyhowError;
use rocket::{
    http::{ContentType, Status},
    request::Request,
    response::{Responder, Response},
    serde::json::Json,
};
use serde_json::Value;
use shared_domain::ErrorResponse;
use thiserror::Error;

use crate::fairings::current_request_id;

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("{message}")]
    Validation {
        message: String,
        details: Option<Value>,
    },
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    TooManyRequests(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    DependencyUnavailable(String),
    #[error(transparent)]
    Internal(#[from] AnyhowError),
}

impl ApiError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
            details: None,
        }
    }

    pub fn validation_with_details(message: impl Into<String>, details: Value) -> Self {
        Self::Validation {
            message: message.into(),
            details: Some(details),
        }
    }

    fn status(&self) -> Status {
        match self {
            Self::Validation { .. } => Status::BadRequest,
            Self::Unauthorized(_) => Status::Unauthorized,
            Self::Forbidden(_) => Status::Forbidden,
            Self::TooManyRequests(_) => Status::TooManyRequests,
            Self::NotFound(_) => Status::NotFound,
            Self::Conflict(_) => Status::Conflict,
            Self::DependencyUnavailable(_) => Status::ServiceUnavailable,
            Self::Internal(_) => Status::InternalServerError,
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Self::Validation { .. } => "validation_error",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::TooManyRequests(_) => "too_many_requests",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::DependencyUnavailable(_) => "dependency_unavailable",
            Self::Internal(_) => "internal_error",
        }
    }

    fn body(&self, request_id: Option<String>) -> ErrorResponse {
        let mut response = ErrorResponse::new(self.code(), self.to_string());

        if let Some(request_id) = request_id {
            response = response.with_request_id(request_id);
        }

        if let Self::Validation {
            details: Some(details),
            ..
        } = self
        {
            response = response.with_details(details.clone());
        }

        response
    }

    fn capture(&self, request_id: &str) {
        let level = match self {
            Self::Internal(_) => sentry::Level::Error,
            Self::DependencyUnavailable(_) => sentry::Level::Warning,
            _ => return,
        };

        sentry::with_scope(
            |scope| {
                scope.set_tag("request_id", request_id);
                scope.set_tag("error_code", self.code());
            },
            || {
                sentry::capture_message(&self.to_string(), level);
            },
        );
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl<'r> Responder<'r, 'static> for ApiError {
    fn respond_to(self, request: &'r Request<'_>) -> rocket::response::Result<'static> {
        let request_id = current_request_id(request);
        self.capture(&request_id);
        let body = Json(self.body(Some(request_id)));
        Response::build_from(body.respond_to(request)?)
            .status(self.status())
            .header(ContentType::JSON)
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::ApiError;
    use rocket::http::Status;
    use serde_json::json;

    #[test]
    fn validation_error_maps_to_bad_request_with_details() {
        let error = ApiError::validation_with_details(
            "body_text is required",
            json!({ "field": "body_text" }),
        );

        assert_eq!(error.status(), Status::BadRequest);
        assert_eq!(error.code(), "validation_error");

        let body = error.body(Some("req-123".to_owned()));
        assert_eq!(body.request_id.as_deref(), Some("req-123"));
        assert_eq!(body.details, Some(json!({ "field": "body_text" })));
    }

    #[test]
    fn dependency_error_maps_to_service_unavailable() {
        let error = ApiError::DependencyUnavailable("redis unavailable".to_owned());

        assert_eq!(error.status(), Status::ServiceUnavailable);
        assert_eq!(error.code(), "dependency_unavailable");
        assert_eq!(error.body(None).message, "redis unavailable");
    }
}
