use std::{env, str::FromStr};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing environment variable `{0}`")]
    Missing(String),
    #[error("invalid environment variable `{key}`: {message}")]
    Invalid { key: String, message: String },
}

pub fn required(key: &str) -> Result<String, ConfigError> {
    env::var(key).map_err(|_| ConfigError::Missing(key.to_owned()))
}

pub fn optional(key: &str) -> Option<String> {
    env::var(key).ok().filter(|value| !value.trim().is_empty())
}

pub fn parse_or_default<T>(key: &str, default: T) -> Result<T, ConfigError>
where
    T: FromStr + Copy,
    T::Err: std::fmt::Display,
{
    match env::var(key) {
        Ok(raw) => raw.parse::<T>().map_err(|error| ConfigError::Invalid {
            key: key.to_owned(),
            message: error.to_string(),
        }),
        Err(_) => Ok(default),
    }
}

pub fn bool_or_default(key: &str, default: bool) -> Result<bool, ConfigError> {
    match env::var(key) {
        Ok(raw) => match raw.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            other => Err(ConfigError::Invalid {
                key: key.to_owned(),
                message: format!("unsupported boolean value `{other}`"),
            }),
        },
        Err(_) => Ok(default),
    }
}
