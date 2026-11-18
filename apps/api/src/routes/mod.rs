pub mod analytics;
pub mod exceptions;
pub mod imports;
pub mod ops;
pub mod organizations;
pub mod pdf_imports;
pub mod reconciliations;
pub mod reports;
pub mod search;
pub mod templates;
pub mod webhooks;

use axum::{extract::State, Json};

use crate::dto::HealthResponse;
use crate::error::AppError;
use crate::AppState;

#[utoipa::path(
    get,
    path = "/health",
    tag = "system",
    responses((status = 200, body = HealthResponse))
)]
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[utoipa::path(
    get,
    path = "/ready",
    tag = "system",
    responses(
        (status = 200, body = HealthResponse),
        (status = 500, description = "Database is unavailable")
    )
)]
pub async fn ready(State(state): State<AppState>) -> Result<Json<HealthResponse>, AppError> {
    let applied_version: Option<i64> =
        sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations WHERE success")
            .fetch_one(&state.pool)
            .await?;
    if applied_version.unwrap_or_default() < crate::REQUIRED_MIGRATION_VERSION {
        return Err(AppError::ServiceUnavailable(
            "Database schema is behind the required migration.".to_string(),
        ));
    }
    Ok(Json(HealthResponse {
        status: "ready".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }))
}
