use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use reconciliation_core::csv_import::CsvRowError;
use reconciliation_core::CoreError;
use serde::Serialize;
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    Validation {
        message: String,
        errors: Vec<CsvRowError>,
    },
    InvalidRequest(String),
    NotFound(String),
    Unauthorized,
    Forbidden {
        code: &'static str,
        message: String,
    },
    Conflict {
        code: &'static str,
        message: String,
        details: Option<serde_json::Value>,
    },
    UnsupportedMediaType(String),
    PayloadTooLarge(String),
    TooManyRequests(String),
    ServiceUnavailable(String),
    Database(sqlx::Error),
    Internal(String),
}

impl AppError {
    pub fn validation(message: impl Into<String>, errors: Vec<CsvRowError>) -> Self {
        Self::Validation {
            message: message.into(),
            errors,
        }
    }
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, details) = match self {
            Self::Validation { message, errors } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_failed",
                message,
                Some(json!({ "errors": errors })),
            ),
            Self::InvalidRequest(message) => {
                (StatusCode::BAD_REQUEST, "invalid_request", message, None)
            }
            Self::NotFound(message) => (StatusCode::NOT_FOUND, "not_found", message, None),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Authentication is required.".to_string(),
                None,
            ),
            Self::Forbidden { code, message } => (StatusCode::FORBIDDEN, code, message, None),
            Self::Conflict {
                code,
                message,
                details,
            } => (StatusCode::CONFLICT, code, message, details),
            Self::UnsupportedMediaType(message) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_media_type",
                message,
                None,
            ),
            Self::PayloadTooLarge(message) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                message,
                None,
            ),
            Self::TooManyRequests(message) => {
                (StatusCode::TOO_MANY_REQUESTS, "rate_limited", message, None)
            }
            Self::ServiceUnavailable(message) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable",
                message,
                None,
            ),
            Self::Database(error) => {
                let database_code = error
                    .as_database_error()
                    .and_then(|database_error| database_error.code())
                    .unwrap_or_else(|| "unknown".into());
                tracing::error!(
                    database_error_code = %database_code,
                    "database operation failed"
                );
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "database_error",
                    "A database error occurred. Please try again.".to_string(),
                    None,
                )
            }
            Self::Internal(message) => {
                tracing::error!("internal error: {message}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "An unexpected error occurred.".to_string(),
                    None,
                )
            }
        };

        (
            status,
            Json(ErrorEnvelope {
                error: ErrorBody {
                    code,
                    message,
                    details,
                },
            }),
        )
            .into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl From<CoreError> for AppError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::InvalidConfig(message) | CoreError::InvalidInput(message) => {
                Self::InvalidRequest(message)
            }
            CoreError::InvalidMapping(message) => Self::validation(message, Vec::new()),
            CoreError::NumericOverflow => Self::Internal(
                "The reconciliation totals exceeded the supported range.".to_string(),
            ),
            CoreError::Csv(error) => Self::validation(
                format!("The CSV file could not be read: {error}"),
                Vec::new(),
            ),
            CoreError::Io(error) => {
                Self::InvalidRequest(format!("The uploaded file could not be read: {error}"))
            }
            CoreError::TooManyRows { limit } => {
                Self::PayloadTooLarge(format!("The CSV contains more than the {limit} row limit."))
            }
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::Internal(format!("JSON serialisation failed: {error}"))
    }
}
