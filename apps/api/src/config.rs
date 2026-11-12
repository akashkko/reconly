use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub cors_origin: String,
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
        let database_url =
            env::var("DATABASE_URL").map_err(|_| ConfigError::Missing("DATABASE_URL"))?;
        let port = optional_parsed("PORT", 8080u16)?;
        let cors_origin =
            env::var("CORS_ORIGIN").unwrap_or_else(|_| "http://localhost:5173".to_string());
        let max_upload_bytes = optional_parsed("MAX_UPLOAD_BYTES", 10 * 1024 * 1024usize)?;
        let max_csv_rows = optional_parsed("MAX_CSV_ROWS", 10_000usize)?;

        Ok(Self {
            database_url,
            port,
            cors_origin,
            max_upload_bytes,
            max_csv_rows,
        })
    }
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
