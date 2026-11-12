pub mod analytics;
pub mod exceptions;
pub mod imports;
pub mod reconciliations;
pub mod reports;
pub mod search;
pub mod templates;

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
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(HealthResponse {
        status: "ready".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }))
}
