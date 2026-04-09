use crate::error::{ApiError, ApiResult};

pub const DEFAULT_LIMIT: i64 = 50;
pub const MAX_LIMIT: i64 = 100;

pub fn normalize_limit(limit: Option<i64>) -> ApiResult<i64> {
    let value = limit.unwrap_or(DEFAULT_LIMIT);

    if value <= 0 {
        return Err(ApiError::validation("limit must be greater than zero"));
    }

    if value > MAX_LIMIT {
        return Err(ApiError::validation(format!(
            "limit must be lower or equal to {MAX_LIMIT}"
        )));
    }

    Ok(value)
}

pub fn trim_to_option(value: Option<String>) -> Option<String> {
    value.and_then(|candidate| {
        let trimmed = candidate.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}
