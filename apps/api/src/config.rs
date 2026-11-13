use std::env;

use axum::http::HeaderValue;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub cors_allowed_origins: Vec<HeaderValue>,
    pub max_upload_bytes: usize,
    pub max_csv_rows: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("invalid value for {0}: {1}")]
    Invalid(&'static str, String),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let database_url = env::var("DATABASE_URL_UNPOOLED")
            .or_else(|_| env::var("DATABASE_URL"))
            .map_err(|_| ConfigError::Missing("DATABASE_URL"))?;
        let port = optional_parsed("PORT", 8080u16)?;
        let cors_allowed_origins = parse_origins(
            env::var("CORS_ALLOWED_ORIGINS")
                .or_else(|_| env::var("CORS_ORIGIN"))
                .unwrap_or_else(|_| "http://localhost:5173".to_string()),
        )?;
        let max_upload_bytes = optional_parsed("MAX_UPLOAD_BYTES", 10 * 1024 * 1024usize)?;
        let max_csv_rows = optional_parsed("MAX_CSV_ROWS", 10_000usize)?;

        Ok(Self {
            database_url,
            port,
            cors_allowed_origins,
            max_upload_bytes,
            max_csv_rows,
        })
    }
}

fn parse_origins(raw: String) -> Result<Vec<HeaderValue>, ConfigError> {
    let mut origins = Vec::new();
    for value in raw
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if value == "*" {
            return Err(ConfigError::Invalid(
                "CORS_ALLOWED_ORIGINS",
                "wildcard origins are not allowed".to_string(),
            ));
        }
        let origin = value.parse::<HeaderValue>().map_err(|error| {
            ConfigError::Invalid("CORS_ALLOWED_ORIGINS", format!("{value}: {error}"))
        })?;
        origins.push(origin);
    }
    if origins.is_empty() {
        return Err(ConfigError::Invalid(
            "CORS_ALLOWED_ORIGINS",
            "at least one origin is required".to_string(),
        ));
    }
    Ok(origins)
}

fn optional_parsed<T>(name: &'static str, default: T) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(name) {
        Ok(value) if !value.trim().is_empty() => value
            .parse::<T>()
            .map_err(|error| ConfigError::Invalid(name, error.to_string())),
        _ => Ok(default),
    }
}
