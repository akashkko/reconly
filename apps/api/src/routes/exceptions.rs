use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use reconciliation_core::model::{
    InvoiceRecord, MatchCriteria, PaymentRecord, ReconciliationStatus, ALL_STATUSES,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::types::Json as SqlJson;
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::audit::{self, AuditEvent};
use crate::auth::context::OrgContext;
use crate::dto::{money, InvoiceDto, MatchCriteriaDto, PaymentDto};
use crate::error::AppError;
use crate::AppState;

const DEFAULT_PAGE_SIZE: i64 = 25;
const MAX_PAGE_SIZE: i64 = 100;
const NOTE_LIMIT: usize = 2000;
const RESOLUTION_LIMIT: usize = 4000;

pub const EXCEPTION_STATUSES: [&str; 4] = ["open", "under_investigation", "resolved", "escalated"];

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ExceptionListQuery {
    pub status: Option<String>,
    pub exception_type: Option<String>,
    pub supplier: Option<String>,
    pub currency: Option<String>,
    pub q: Option<String>,
    pub period: Option<String>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExceptionListItem {
    pub id: Uuid,
    pub reference: String,
    pub exception_type: String,
    pub status: String,
    pub supplier_name: Option<String>,
    pub invoice_number: Option<String>,
    pub payment_reference: Option<String>,
    pub amount: Option<String>,
    pub currency: String,
    pub transaction_date: Option<NaiveDate>,
    pub reconciliation_id: Uuid,
    pub period_label: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExceptionListResponse {
    pub items: Vec<ExceptionListItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug, FromRow)]
struct ExceptionListRow {
    id: Uuid,
    reference: String,
    exception_type: String,
    status: String,
    supplier_name: Option<String>,
    invoice_number: Option<String>,
    payment_reference: Option<String>,
    amount: Option<Decimal>,
    currency: String,
    transaction_date: Option<NaiveDate>,
    reconciliation_id: Uuid,
    period_label: Option<String>,
    updated_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

#[utoipa::path(
    get,
    path = "/api/v1/exceptions",
    tag = "exceptions",
    params(ExceptionListQuery),
    responses((status = 200, body = ExceptionListResponse))
)]
pub async fn list_exceptions(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<ExceptionListQuery>,
) -> Result<Json<ExceptionListResponse>, AppError> {
    org.require("exceptions.read")?;
    let status = parse_exception_status(query.status.as_deref())?;
    let exception_type = parse_exception_type(query.exception_type.as_deref())?;
    let supplier_pattern = query
        .supplier
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(like_pattern);
    let currency = parse_currency(query.currency.as_deref())?;
    let q_pattern = query
        .q
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(like_pattern);
    let period_pattern = query
        .period
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(like_pattern);
    if let (Some(from), Some(to)) = (query.date_from, query.date_to) {
        if from > to {
            return Err(AppError::InvalidRequest(
                "date_from must be earlier than or equal to date_to.".to_string(),
            ));
        }
    }
    let sort = match query.sort.as_deref().unwrap_or("updated") {
        "updated" => "e.updated_at DESC, e.id",
        "created" => "e.created_at DESC, e.id",
        "amount" => {
            "COALESCE(rr.invoice_amount, rr.payment_amount) DESC NULLS LAST, e.updated_at DESC"
        }
        other => {
            return Err(AppError::InvalidRequest(format!(
                "sort must be updated, created or amount, not '{other}'."
            )))
        }
    };
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let offset = (page - 1) * page_size;

    let filter_sql = r#"
        WHERE ($1::text IS NULL OR e.status = $1)
          AND ($2::text IS NULL OR rr.status = $2)
          AND ($3::text IS NULL OR (
                e.reference ILIKE $3 ESCAPE '\'
                OR COALESCE(rr.invoice_number, '') ILIKE $3 ESCAPE '\'
                OR COALESCE(rr.payment_reference, '') ILIKE $3 ESCAPE '\'
                OR COALESCE(rr.supplier_name, '') ILIKE $3 ESCAPE '\'
                OR rr.explanation ILIKE $3 ESCAPE '\'
          ))
          AND ($4::text IS NULL OR (rr.supplier_name ILIKE $4 ESCAPE '\'))
          AND ($5::text IS NULL OR rr.currency = $5)
          AND ($6::date IS NULL OR COALESCE(
                (rr.invoice ->> 'invoice_date')::date,
                (rr.payment ->> 'payment_date')::date,
                r.created_at::date
              ) >= $6)
          AND ($7::date IS NULL OR COALESCE(
                (rr.invoice ->> 'invoice_date')::date,
                (rr.payment ->> 'payment_date')::date,
                r.created_at::date
              ) <= $7)
          AND ($8::text IS NULL OR r.period_label ILIKE $8 ESCAPE '\')
          AND e.organization_id = $9
    "#;

    let count_sql = format!(
        "SELECT count(*)::bigint FROM exceptions e
         JOIN reconciliation_results rr ON rr.id = e.result_id
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         {filter_sql}"
    );
    let total = sqlx::query_scalar::<_, i64>(&count_sql)
        .bind(status.as_deref())
        .bind(exception_type.as_deref())
        .bind(q_pattern.as_deref())
        .bind(supplier_pattern.as_deref())
        .bind(currency.as_deref())
        .bind(query.date_from)
        .bind(query.date_to)
        .bind(period_pattern.as_deref())
        .bind(org.organization_id)
        .fetch_one(&state.pool)
        .await?;

    let rows_sql = format!(
        "SELECT e.id, e.reference, rr.status AS exception_type, e.status,
                rr.supplier_name, rr.invoice_number, rr.payment_reference,
                COALESCE(rr.invoice_amount, rr.payment_amount) AS amount,
                rr.currency,
                COALESCE(
                    (rr.invoice ->> 'invoice_date')::date,
                    (rr.payment ->> 'payment_date')::date,
                    r.created_at::date
                ) AS transaction_date,
                r.id AS reconciliation_id, r.period_label,
                e.updated_at, e.created_at
         FROM exceptions e
         JOIN reconciliation_results rr ON rr.id = e.result_id
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         {filter_sql}
         ORDER BY {sort}
         LIMIT $10 OFFSET $11"
    );
    let rows = sqlx::query_as::<_, ExceptionListRow>(&rows_sql)
        .bind(status.as_deref())
        .bind(exception_type.as_deref())
        .bind(q_pattern.as_deref())
        .bind(supplier_pattern.as_deref())
        .bind(currency.as_deref())
        .bind(query.date_from)
        .bind(query.date_to)
        .bind(period_pattern.as_deref())
        .bind(org.organization_id)
        .bind(page_size)
        .bind(offset)
        .fetch_all(&state.pool)
        .await?;

    Ok(Json(ExceptionListResponse {
        items: rows
            .into_iter()
            .map(|row| ExceptionListItem {
                id: row.id,
                reference: row.reference,
                exception_type: row.exception_type,
                status: row.status,
                supplier_name: row.supplier_name,
                invoice_number: row.invoice_number,
                payment_reference: row.payment_reference,
                amount: row.amount.map(money),
                currency: row.currency,
                transaction_date: row.transaction_date,
                reconciliation_id: row.reconciliation_id,
                period_label: row.period_label,
                updated_at: row.updated_at,
                created_at: row.created_at,
            })
            .collect(),
        total,
        page,
        page_size,
    }))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExceptionNoteDto {
    pub id: Uuid,
    pub body: String,
    pub author: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExceptionHistoryDto {
    pub id: Uuid,
    pub from_status: Option<String>,
    pub to_status: String,
    pub note: Option<String>,
    pub changed_by: Option<String>,
    pub changed_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExceptionDetail {
    pub id: Uuid,
    pub reference: String,
    pub status: String,
    pub resolution: Option<String>,
    pub exception_type: String,
    pub explanation: String,
    pub review_required: bool,
    pub criteria: MatchCriteriaDto,
    pub invoice: Option<InvoiceDto>,
    pub payment: Option<PaymentDto>,
    pub currency: String,
    pub reconciliation_id: Uuid,
    pub period_label: Option<String>,
    pub source_files: Vec<String>,
    pub notes: Vec<ExceptionNoteDto>,
    pub history: Vec<ExceptionHistoryDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct ExceptionDetailRow {
    id: Uuid,
    reference: String,
    status: String,
    resolution: Option<String>,
    exception_type: String,
    explanation: String,
    review_required: bool,
    criteria: SqlJson<MatchCriteria>,
    invoice: Option<SqlJson<InvoiceRecord>>,
    payment: Option<SqlJson<PaymentRecord>>,
    currency: String,
    reconciliation_id: Uuid,
    period_label: Option<String>,
    invoice_source: Option<String>,
    payment_source: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct NoteRow {
    id: Uuid,
    body: String,
    author: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct HistoryRow {
    id: Uuid,
    from_status: Option<String>,
    to_status: String,
    note: Option<String>,
    changed_by: Option<String>,
    changed_at: DateTime<Utc>,
}

#[utoipa::path(
    get,
    path = "/api/v1/exceptions/{id}",
    tag = "exceptions",
    params(("id" = Uuid, Path, description = "Exception identifier")),
    responses((status = 200, body = ExceptionDetail))
)]
pub async fn get_exception(
    State(state): State<AppState>,
    org: OrgContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ExceptionDetail>, AppError> {
    org.require("exceptions.read")?;
    Ok(Json(load_exception(&state, org.organization_id, id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateExceptionStatusRequest {
    pub status: String,
    pub note: Option<String>,
    pub resolution: Option<String>,
}

#[utoipa::path(
    patch,
    path = "/api/v1/exceptions/{id}/status",
    tag = "exceptions",
    params(("id" = Uuid, Path, description = "Exception identifier")),
    request_body = UpdateExceptionStatusRequest,
    responses((status = 200, body = ExceptionDetail))
)]
pub async fn update_exception_status(
    State(state): State<AppState>,
    org: OrgContext,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateExceptionStatusRequest>,
) -> Result<Json<ExceptionDetail>, AppError> {
    let target = parse_exception_status(Some(&request.status))?
        .ok_or_else(|| AppError::InvalidRequest("status is required.".to_string()))?;
    let required_permission = match target.as_str() {
        "resolved" => "exceptions.resolve",
        "escalated" => "exceptions.escalate",
        _ => "exceptions.investigate",
    };
    org.require(required_permission)?;
    let note = clean_optional(request.note, NOTE_LIMIT, "note")?;
    let resolution = clean_optional(request.resolution, RESOLUTION_LIMIT, "resolution")?;

    let mut transaction = state.pool.begin().await?;
    let (current_status, current_resolution) = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT status, resolution FROM exceptions
         WHERE id = $1 AND organization_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(org.organization_id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or_else(|| AppError::NotFound("Exception was not found.".to_string()))?;

    if !status_transition_allowed(&current_status, &target) {
        return Err(AppError::Conflict {
            code: "invalid_status_transition",
            message: format!(
                "Cannot move exception from '{}' to '{}'.",
                current_status, target
            ),
            details: None,
        });
    }
    if target == "resolved" && resolution.is_none() && note.is_none() {
        return Err(AppError::InvalidRequest(
            "Resolving an exception requires resolution details or a note.".to_string(),
        ));
    }

    let next_resolution = resolution.or(current_resolution);
    sqlx::query(
        "UPDATE exceptions
         SET status = $2, resolution = $3, updated_at = now()
         WHERE id = $1 AND organization_id = $4",
    )
    .bind(id)
    .bind(&target)
    .bind(&next_resolution)
    .bind(org.organization_id)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO exception_history
         (id, organization_id, exception_id, from_status, to_status, note, changed_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::new_v4())
    .bind(org.organization_id)
    .bind(id)
    .bind(&current_status)
    .bind(&target)
    .bind(&note)
    .bind(&org.clerk_user_id)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let action = match target.as_str() {
        "resolved" => "exception.resolved",
        "escalated" => "exception.escalated",
        _ => "exception.status_changed",
    };
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action,
            target_type: Some("exception"),
            target_id: Some(&id.to_string()),
            metadata: serde_json::json!({
                "from_status": current_status,
                "to_status": target,
            }),
            event_key: Some(format!(
                "exception:{id}:{current_status}:{target}:{}",
                chrono::Utc::now().timestamp_millis()
            )),
        },
    )
    .await?;

    Ok(Json(load_exception(&state, org.organization_id, id).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddExceptionNoteRequest {
    pub body: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/exceptions/{id}/notes",
    tag = "exceptions",
    params(("id" = Uuid, Path, description = "Exception identifier")),
    request_body = AddExceptionNoteRequest,
    responses((status = 201, body = ExceptionNoteDto))
)]
pub async fn add_exception_note(
    State(state): State<AppState>,
    org: OrgContext,
    Path(id): Path<Uuid>,
    Json(request): Json<AddExceptionNoteRequest>,
) -> Result<(axum::http::StatusCode, Json<ExceptionNoteDto>), AppError> {
    org.require("exceptions.investigate")?;
    let body = clean_required(Some(request.body), NOTE_LIMIT, "note")?;
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM exceptions WHERE id = $1 AND organization_id = $2)",
    )
    .bind(id)
    .bind(org.organization_id)
    .fetch_one(&state.pool)
    .await?;
    if !exists {
        return Err(AppError::NotFound("Exception was not found.".to_string()));
    }
    let note_id = Uuid::new_v4();
    let created_at = sqlx::query_scalar::<_, DateTime<Utc>>(
        "INSERT INTO exception_notes (id, organization_id, exception_id, body, author)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING created_at",
    )
    .bind(note_id)
    .bind(org.organization_id)
    .bind(id)
    .bind(&body)
    .bind(&org.clerk_user_id)
    .fetch_one(&state.pool)
    .await?;
    sqlx::query("UPDATE exceptions SET updated_at = now() WHERE id = $1 AND organization_id = $2")
        .bind(id)
        .bind(org.organization_id)
        .execute(&state.pool)
        .await?;
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "exception.note_added",
            target_type: Some("exception"),
            target_id: Some(&id.to_string()),
            metadata: serde_json::json!({ "note_id": note_id }),
            event_key: Some(format!("exception-note:{note_id}")),
        },
    )
    .await?;

    Ok((
        axum::http::StatusCode::CREATED,
        Json(ExceptionNoteDto {
            id: note_id,
            body,
            author: Some(org.clerk_user_id),
            created_at,
        }),
    ))
}

async fn load_exception(
    state: &AppState,
    organization_id: Uuid,
    id: Uuid,
) -> Result<ExceptionDetail, AppError> {
    let row = sqlx::query_as::<_, ExceptionDetailRow>(
        "SELECT e.id, e.reference, e.status, e.resolution,
                rr.status AS exception_type, rr.explanation, rr.review_required,
                rr.criteria, rr.invoice, rr.payment, rr.currency,
                r.id AS reconciliation_id, r.period_label,
                ib1.original_filename AS invoice_source,
                ib2.original_filename AS payment_source,
                e.created_at, e.updated_at
         FROM exceptions e
         JOIN reconciliation_results rr ON rr.id = e.result_id
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         JOIN import_batches ib1 ON ib1.id = r.invoice_import_id
         JOIN import_batches ib2 ON ib2.id = r.payment_import_id
         WHERE e.id = $1 AND e.organization_id = $2",
    )
    .bind(id)
    .bind(organization_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Exception was not found.".to_string()))?;

    let notes = sqlx::query_as::<_, NoteRow>(
        "SELECT id, body, author, created_at FROM exception_notes
         WHERE exception_id = $1 AND organization_id = $2 ORDER BY created_at ASC",
    )
    .bind(id)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|note| ExceptionNoteDto {
        id: note.id,
        body: note.body,
        author: note.author,
        created_at: note.created_at,
    })
    .collect();

    let history = sqlx::query_as::<_, HistoryRow>(
        "SELECT id, from_status, to_status, note, changed_by, changed_at
         FROM exception_history
         WHERE exception_id = $1 AND organization_id = $2 ORDER BY changed_at ASC, id",
    )
    .bind(id)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|entry| ExceptionHistoryDto {
        id: entry.id,
        from_status: entry.from_status,
        to_status: entry.to_status,
        note: entry.note,
        changed_by: entry.changed_by,
        changed_at: entry.changed_at,
    })
    .collect();

    let mut source_files = Vec::new();
    if let Some(source) = row.invoice_source {
        source_files.push(source);
    }
    if let Some(source) = row.payment_source {
        source_files.push(source);
    }

    Ok(ExceptionDetail {
        id: row.id,
        reference: row.reference,
        status: row.status,
        resolution: row.resolution,
        exception_type: row.exception_type,
        explanation: row.explanation,
        review_required: row.review_required,
        criteria: MatchCriteriaDto::from(&row.criteria.0),
        invoice: row
            .invoice
            .as_ref()
            .map(|invoice| InvoiceDto::from(&invoice.0)),
        payment: row
            .payment
            .as_ref()
            .map(|payment| PaymentDto::from(&payment.0)),
        currency: row.currency,
        reconciliation_id: row.reconciliation_id,
        period_label: row.period_label,
        source_files,
        notes,
        history,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

fn parse_exception_status(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let normalized = value.trim().to_lowercase();
    if !EXCEPTION_STATUSES.contains(&normalized.as_str()) {
        return Err(AppError::InvalidRequest(format!(
            "Unsupported exception status '{value}'."
        )));
    }
    Ok(Some(normalized))
}

fn parse_exception_type(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let parsed = value
        .trim()
        .to_lowercase()
        .parse::<ReconciliationStatus>()
        .map_err(|_| AppError::InvalidRequest(format!("Unsupported exception type '{value}'.")))?;
    if parsed == ReconciliationStatus::Matched {
        return Err(AppError::InvalidRequest(
            "exception_type must not be 'matched'.".to_string(),
        ));
    }
    Ok(Some(parsed.as_str().to_string()))
}

fn parse_currency(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let normalized = value.trim().to_uppercase();
    if !reconciliation_core::model::is_supported_currency(&normalized) {
        return Err(AppError::InvalidRequest(format!(
            "currency must be one of {}.",
            reconciliation_core::model::SUPPORTED_CURRENCIES.join(", ")
        )));
    }
    Ok(Some(normalized))
}

fn clean_optional(
    value: Option<String>,
    limit: usize,
    field: &str,
) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > limit {
        return Err(AppError::InvalidRequest(format!(
            "{field} must be {limit} characters or fewer."
        )));
    }
    Ok(Some(trimmed.to_string()))
}

fn clean_required(value: Option<String>, limit: usize, field: &str) -> Result<String, AppError> {
    clean_optional(value, limit, field)?
        .ok_or_else(|| AppError::InvalidRequest(format!("{field} is required.")))
}

fn status_transition_allowed(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("open", "under_investigation")
            | ("open", "escalated")
            | ("open", "resolved")
            | ("under_investigation", "open")
            | ("under_investigation", "escalated")
            | ("under_investigation", "resolved")
            | ("escalated", "under_investigation")
            | ("escalated", "resolved")
            | ("resolved", "open")
    )
}

fn like_pattern(value: &str) -> String {
    format!(
        "%{}%",
        value
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

pub fn exception_statuses() -> &'static [&'static str] {
    &EXCEPTION_STATUSES
}

pub fn exception_result_statuses() -> Vec<&'static str> {
    ALL_STATUSES
        .iter()
        .filter(|status| **status != ReconciliationStatus::Matched)
        .map(|status| status.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_transitions_are_validated() {
        assert!(status_transition_allowed("open", "under_investigation"));
        assert!(status_transition_allowed("open", "resolved"));
        assert!(status_transition_allowed("escalated", "resolved"));
        assert!(status_transition_allowed("resolved", "open"));
        assert!(!status_transition_allowed(
            "resolved",
            "under_investigation"
        ));
        assert!(!status_transition_allowed("open", "open"));
    }
}
