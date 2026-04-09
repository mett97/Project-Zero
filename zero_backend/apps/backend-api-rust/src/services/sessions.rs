use crate::error::{ApiError, ApiResult};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionClaims {
    pub sub: Uuid,
    pub shop_id: Uuid,
    pub exp: i64,
    pub iat: i64,
}

#[derive(Clone)]
pub struct SessionService {
    secret: String,
    encoding_key: Arc<EncodingKey>,
}

impl SessionService {
    pub fn new(secret: String) -> Self {
        let encoding_key = Arc::new(EncodingKey::from_secret(secret.as_bytes()));
        Self {
            secret,
            encoding_key,
        }
    }

    pub fn issue_session_token(&self, operator_id: Uuid, shop_id: Uuid) -> ApiResult<String> {
        let now = OffsetDateTime::now_utc();
        let expiration = now + Duration::days(7); // 7 day session

        let claims = SessionClaims {
            sub: operator_id,
            shop_id,
            iat: now.unix_timestamp(),
            exp: expiration.unix_timestamp(),
        };

        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding_key).map_err(|error| {
            ApiError::DependencyUnavailable(format!("Token encoding failed: {}", error))
        })
    }

    pub fn verify_session_token(&self, token: &str) -> ApiResult<SessionClaims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_required_spec_claims(&["exp", "sub", "iat"]);

        let token_data = decode::<SessionClaims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &validation,
        )
        .map_err(|error| ApiError::Unauthorized(format!("Invalid session token: {}", error)))?;

        Ok(token_data.claims)
    }
}
