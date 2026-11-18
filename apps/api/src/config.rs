use std::env;

use axum::http::HeaderValue;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub cors_allowed_origins: Vec<HeaderValue>,
    pub max_upload_bytes: usize,
    pub max_csv_rows: usize,
    pub max_pdf_pages: u32,
    pub pdf_ocr_dpi: u32,
    pub pdf_ocr_languages: String,
    pub clerk_issuer: Option<String>,
    pub clerk_jwks_url: Option<String>,
    pub clerk_authorized_parties: Vec<String>,
    pub clerk_audience: Option<String>,
    pub clerk_secret_key: Option<String>,
    pub clerk_webhook_secret: Option<String>,
    pub legacy_clerk_org_id: Option<String>,
    pub api_docs_enabled: bool,
    pub maintenance_mode: bool,
    pub auth_test_mode: bool,
    pub ops_admin_token: Option<String>,
    pub ops_previous_token: Option<String>,
    pub webhook_payload_key: Option<String>,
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
        let max_pdf_pages = optional_parsed("MAX_PDF_PAGES", 25u32)?;
        let pdf_ocr_dpi = optional_parsed("PDF_OCR_DPI", 300u32)?;
        let pdf_ocr_languages =
            optional_env("PDF_OCR_LANGUAGES").unwrap_or_else(|| "eng".to_string());
        let clerk_issuer = optional_env("CLERK_ISSUER");
        let clerk_jwks_url = optional_env("CLERK_JWKS_URL");
        let clerk_authorized_parties = env::var("CLERK_AUTHORIZED_PARTIES")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        let clerk_audience = optional_env("CLERK_AUDIENCE");
        let clerk_secret_key = optional_env("CLERK_SECRET_KEY");
        let clerk_webhook_secret = optional_env("CLERK_WEBHOOK_SIGNING_SECRET");
        let legacy_clerk_org_id = optional_env("LEGACY_CLERK_ORG_ID");
        let api_docs_enabled = optional_parsed("API_DOCS_ENABLED", false)?;
        let maintenance_mode = optional_parsed("MAINTENANCE_MODE", false)?;
        let auth_test_mode = optional_parsed("AUTH_TEST_MODE", false)?;
        let ops_admin_token = optional_env("OPS_ADMIN_TOKEN");
        let ops_previous_token = optional_env("OPS_ADMIN_TOKEN_PREVIOUS");
        let webhook_payload_key = optional_env("WEBHOOK_PAYLOAD_ENCRYPTION_KEY");

        Ok(Self {
            database_url,
            port,
            cors_allowed_origins,
            max_upload_bytes,
            max_csv_rows,
            max_pdf_pages,
            pdf_ocr_dpi,
            pdf_ocr_languages,
            clerk_issuer,
            clerk_jwks_url,
            clerk_authorized_parties,
            clerk_audience,
            clerk_secret_key,
            clerk_webhook_secret,
            legacy_clerk_org_id,
            api_docs_enabled,
            maintenance_mode,
            auth_test_mode,
            ops_admin_token,
            ops_previous_token,
            webhook_payload_key,
        })
    }
}

fn optional_env(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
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
