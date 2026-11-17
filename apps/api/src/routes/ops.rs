use axum::{
    extract::{Path, State},
    http::{header, HeaderMap},
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

type WebhookEventRow = (
    String,
    String,
    String,
    i32,
    Option<String>,
    Option<String>,
    Option<chrono::DateTime<chrono::Utc>>,
);

use crate::{
    audit::{self, AuditEvent},
    auth::LEGACY_ORGANIZATION_ID,
    error::AppError,
    routes::webhooks,
    AppState,
};

pub async fn list_webhooks(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    authorize(&state, &headers)?;
    let counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT state, count(*)::bigint FROM clerk_webhook_events GROUP BY state ORDER BY state",
    )
    .fetch_all(&state.pool)
    .await?;
    let events: Vec<WebhookEventRow> = sqlx::query_as(
        "SELECT svix_id, event_type, state, attempts, dependency_missing,
                last_error_code, next_attempt_at
         FROM clerk_webhook_events
         WHERE state <> 'PROCESSED'
         ORDER BY received_at DESC
         LIMIT 100",
    )
    .fetch_all(&state.pool)
    .await?;
    let request_id = Uuid::new_v4().to_string();
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: LEGACY_ORGANIZATION_ID,
            actor_clerk_user_id: None,
            actor_role: Some("SYSTEM"),
            action: "ops.webhooks.inspected",
            target_type: Some("clerk_webhook_events"),
            target_id: Some(&request_id),
            metadata: json!({ "counts": counts }),
            event_key: Some(format!("ops-inspect:{request_id}")),
        },
    )
    .await?;
    Ok(Json(json!({
        "counts": counts,
        "events": events.into_iter().map(|row| json!({
            "svix_id": row.0,
            "event_type": row.1,
            "state": row.2,
            "attempts": row.3,
            "dependency_missing": row.4,
            "last_error_code": row.5,
            "next_attempt_at": row.6,
        })).collect::<Vec<_>>()
    })))
}

pub async fn retry_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(svix_id): Path<String>,
) -> Result<Json<Value>, AppError> {
    authorize(&state, &headers)?;
    let result = sqlx::query(
        "UPDATE clerk_webhook_events
         SET state = 'PENDING', next_attempt_at = now(), processing_started_at = NULL
         WHERE svix_id = $1
           AND (state = 'FAILED'
                OR (state = 'PROCESSING' AND processing_started_at < now() - interval '10 minutes'))",
    )
    .bind(&svix_id)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::Conflict {
            code: "webhook_not_retryable",
            message: "Only failed or stale processing events can be retried.".to_string(),
            details: None,
        });
    }
    let request_id = Uuid::new_v4().to_string();
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: LEGACY_ORGANIZATION_ID,
            actor_clerk_user_id: None,
            actor_role: Some("SYSTEM"),
            action: "clerk_webhook.retried",
            target_type: Some("clerk_webhook_events"),
            target_id: Some(&svix_id),
            metadata: json!({ "request_id": request_id }),
            event_key: Some(format!("ops-retry:{svix_id}:{request_id}")),
        },
    )
    .await?;
    webhooks::retry_due_events(&state).await;
    Ok(Json(json!({ "svix_id": svix_id, "state": "PENDING" })))
}

fn authorize(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    if !state.auth.ops.enabled() {
        return Err(AppError::NotFound("Not found.".to_string()));
    }
    let value = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(AppError::Unauthorized)?;
    if !state.auth.ops.verify(value) {
        return Err(AppError::Unauthorized);
    }
    if !state.auth.ops_rate_allow("ops") {
        return Err(AppError::TooManyRequests(
            "Too many operator requests; retry later.".to_string(),
        ));
    }
    Ok(())
}
