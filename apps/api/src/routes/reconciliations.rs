use std::str::FromStr;

use axum::{
    extract::{
        rejection::{JsonRejection, PathRejection},
        Path, State,
    },
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use reconciliation_core::engine::reconcile;
use reconciliation_core::model::ReconciliationConfig;
use rust_decimal::Decimal;
use sqlx::types::Json as SqlJson;
use uuid::Uuid;

use crate::db::{self, ReconciliationRow, ResultRow};
use crate::dto::{
    status_from_str, ConfigDto, CreateReconciliationRequest, InvoiceDto, MatchCriteriaDto,
    PaymentDto, ReconciliationDetailDto, ReconciliationListDto, ReconciliationListItemDto,
    ResultDto, SummaryDto,
};
use crate::error::AppError;
use crate::AppState;

const DEFAULT_DATE_WINDOW_DAYS: u32 = 7;
const MAX_DATE_WINDOW_DAYS: u32 = 365;
const HISTORY_LIMIT: i64 = 50;

#[utoipa::path(
    post,
    path = "/api/v1/reconciliations",
    tag = "reconciliations",
    request_body = CreateReconciliationRequest,
    responses(
        (status = 201, body = ReconciliationDetailDto),
        (status = 400, description = "Invalid request"),
        (status = 404, description = "Import not found")
    )
)]
pub async fn create_reconciliation(
    State(state): State<AppState>,
    payload: Result<Json<CreateReconciliationRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<ReconciliationDetailDto>), AppError> {
    let Json(request) = payload.map_err(|_| {
        AppError::InvalidRequest(
            "The request body must be valid JSON matching the API contract.".to_string(),
        )
    })?;
    let config = ReconciliationConfig {
        date_window_days: request.date_window_days.unwrap_or(DEFAULT_DATE_WINDOW_DAYS),
        amount_tolerance: parse_tolerance(request.amount_tolerance.as_deref())?,
    };

    if config.date_window_days > MAX_DATE_WINDOW_DAYS {
        return Err(AppError::InvalidRequest(format!(
            "date_window_days must be between 0 and {MAX_DATE_WINDOW_DAYS}."
        )));
    }

    ensure_import_kind(
        &state,
        request.invoice_import_id,
        "invoice",
        "invoice_import_id",
    )
    .await?;
    ensure_import_kind(
        &state,
        request.payment_import_id,
        "payment",
        "payment_import_id",
    )
    .await?;

    let invoices = db::load_invoices(&state.pool, request.invoice_import_id).await?;
    let payments = db::load_payments(&state.pool, request.payment_import_id).await?;
    let engine_config = config.clone();
    let report =
        tokio::task::spawn_blocking(move || reconcile(&invoices, &payments, &engine_config))
            .await
            .map_err(|error| {
                AppError::Internal(format!(
                    "The reconciliation task could not complete: {error}"
                ))
            })??;

    let id = Uuid::new_v4();
    let mut transaction = state.pool.begin().await?;

    let created_at =
        sqlx::query_scalar::<_, DateTime<Utc>>(
            "INSERT INTO reconciliations
         (id, invoice_import_id, payment_import_id, date_window_days, amount_tolerance, summary)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING created_at",
        )
        .bind(id)
        .bind(request.invoice_import_id)
        .bind(request.payment_import_id)
        .bind(i32::try_from(config.date_window_days).map_err(|_| {
            AppError::Internal("Date window exceeds the supported range.".to_string())
        })?)
        .bind(config.amount_tolerance)
        .bind(SqlJson(report.summary.clone()))
        .fetch_one(&mut *transaction)
        .await?;

    for (order, result) in report.results.iter().enumerate() {
        let result_order = i32::try_from(order).map_err(|_| {
            AppError::Internal("Result count exceeds the supported range.".to_string())
        })?;
        let invoice_json = match result.invoice.as_ref() {
            Some(invoice) => Some(serde_json::to_value(invoice)?),
            None => None,
        };
        let payment_json = match result.payment.as_ref() {
            Some(payment) => Some(serde_json::to_value(payment)?),
            None => None,
        };
        let criteria_json = serde_json::to_value(&result.criteria)?;
        let supplier_name = result
            .invoice
            .as_ref()
            .map(|invoice| invoice.supplier_name.as_str())
            .or_else(|| {
                result
                    .payment
                    .as_ref()
                    .map(|payment| payment.supplier_name.as_str())
            });
        let invoice_number = result
            .invoice
            .as_ref()
            .map(|invoice| invoice.invoice_number.as_str());
        let payment_reference = result.payment.as_ref().and_then(|payment| {
            payment
                .payment_reference
                .as_deref()
                .or(payment.invoice_reference.as_deref())
        });
        let invoice_amount = result.invoice.as_ref().map(|invoice| invoice.amount);
        let payment_amount = result.payment.as_ref().map(|payment| payment.amount);
        let currency = result
            .invoice
            .as_ref()
            .map(|invoice| invoice.currency.as_str())
            .or_else(|| {
                result
                    .payment
                    .as_ref()
                    .map(|payment| payment.currency.as_str())
            })
            .unwrap_or("MYR");

        sqlx::query(
            "INSERT INTO reconciliation_results
             (id, reconciliation_id, result_order, status, currency, invoice_number, payment_reference, supplier_name,
              invoice_amount, payment_amount, variance, explanation, review_required, criteria, invoice, payment)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        )
        .bind(Uuid::new_v4())
        .bind(id)
        .bind(result_order)
        .bind(result.status.as_str())
        .bind(currency)
        .bind(invoice_number)
        .bind(payment_reference)
        .bind(supplier_name)
        .bind(invoice_amount)
        .bind(payment_amount)
        .bind(result.criteria.amount_variance)
        .bind(&result.explanation)
        .bind(result.review_required)
        .bind(criteria_json)
        .bind(invoice_json)
        .bind(payment_json)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;

    let detail = ReconciliationDetailDto {
        id,
        created_at,
        config: ConfigDto::from(&config),
        summary: SummaryDto::from(&report.summary),
        results: report.results.iter().map(ResultDto::from).collect(),
    };

    Ok((StatusCode::CREATED, Json(detail)))
}

#[utoipa::path(
    get,
    path = "/api/v1/reconciliations",
    tag = "reconciliations",
    responses((status = 200, body = ReconciliationListDto))
)]
pub async fn list_reconciliations(
    State(state): State<AppState>,
) -> Result<Json<ReconciliationListDto>, AppError> {
    let rows = db::list_reconciliations(&state.pool, HISTORY_LIMIT).await?;
    let items = rows
        .into_iter()
        .map(list_item_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(ReconciliationListDto { items }))
}

#[utoipa::path(
    get,
    path = "/api/v1/reconciliations/{id}",
    tag = "reconciliations",
    params(("id" = Uuid, Path, description = "Reconciliation identifier")),
    responses(
        (status = 200, body = ReconciliationDetailDto),
        (status = 404, description = "Reconciliation not found")
    )
)]
pub async fn get_reconciliation(
    State(state): State<AppState>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<ReconciliationDetailDto>, AppError> {
    let Path(id) = id.map_err(|_| {
        AppError::InvalidRequest("The reconciliation ID must be a valid UUID.".to_string())
    })?;
    load_detail(&state, id)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::NotFound(format!("Reconciliation '{id}' was not found.")))
}

#[utoipa::path(
    get,
    path = "/api/v1/reconciliations/{id}/export.csv",
    tag = "reconciliations",
    params(("id" = Uuid, Path, description = "Reconciliation identifier")),
    responses(
        (status = 200, description = "Reconciliation CSV export"),
        (status = 404, description = "Reconciliation not found")
    )
)]
pub async fn export_reconciliation(
    State(state): State<AppState>,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Response, AppError> {
    let Path(id) = id.map_err(|_| {
        AppError::InvalidRequest("The reconciliation ID must be a valid UUID.".to_string())
    })?;
    let detail = load_detail(&state, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Reconciliation '{id}' was not found.")))?;
    let csv = build_export_csv(&detail)?;

    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    let disposition =
        HeaderValue::from_str(&format!("attachment; filename=\"reconciliation-{id}.csv\""))
            .map_err(|_| {
                AppError::Internal("The export filename could not be encoded.".to_string())
            })?;
    response
        .headers_mut()
        .insert(header::CONTENT_DISPOSITION, disposition);
    Ok(response)
}

async fn ensure_import_kind(
    state: &AppState,
    id: Uuid,
    expected: &str,
    label: &str,
) -> Result<(), AppError> {
    match db::import_kind(&state.pool, id).await? {
        Some(kind) if kind == expected => Ok(()),
        Some(_) => Err(AppError::InvalidRequest(format!(
            "{label} must reference a {expected} import."
        ))),
        None => Err(AppError::NotFound(format!("{label} was not found."))),
    }
}

fn parse_tolerance(value: Option<&str>) -> Result<Decimal, AppError> {
    let Some(raw) = value else {
        return Ok(Decimal::ZERO);
    };
    if raw.trim().is_empty() {
        return Ok(Decimal::ZERO);
    }
    let amount = Decimal::from_str(raw.trim()).map_err(|_| {
        AppError::InvalidRequest(
            "amount_tolerance must be a decimal string such as \"0.00\".".to_string(),
        )
    })?;
    if amount < Decimal::ZERO {
        return Err(AppError::InvalidRequest(
            "amount_tolerance must not be negative.".to_string(),
        ));
    }
    if amount.normalize().scale() > 2 {
        return Err(AppError::InvalidRequest(
            "amount_tolerance must have at most two decimal places.".to_string(),
        ));
    }
    Ok(amount.normalize())
}

async fn load_detail(
    state: &AppState,
    id: Uuid,
) -> Result<Option<ReconciliationDetailDto>, AppError> {
    let Some((row, results)) = db::load_reconciliation(&state.pool, id).await? else {
        return Ok(None);
    };
    let date_window_days = u32::try_from(row.date_window_days).map_err(|_| {
        AppError::Internal("Stored date window is outside the supported range.".to_string())
    })?;
    let summary = SummaryDto::from(&row.summary.0);
    let results = results
        .into_iter()
        .map(result_from_row)
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Some(ReconciliationDetailDto {
        id: row.id,
        created_at: row.created_at,
        config: ConfigDto {
            date_window_days,
            amount_tolerance: crate::dto::money(row.amount_tolerance),
        },
        summary,
        results,
    }))
}

fn list_item_from_row(row: ReconciliationRow) -> Result<ReconciliationListItemDto, AppError> {
    let date_window_days = u32::try_from(row.date_window_days).map_err(|_| {
        AppError::Internal("Stored date window is outside the supported range.".to_string())
    })?;
    Ok(ReconciliationListItemDto {
        id: row.id,
        created_at: row.created_at,
        invoice_import_id: row.invoice_import_id,
        payment_import_id: row.payment_import_id,
        config: ConfigDto {
            date_window_days,
            amount_tolerance: crate::dto::money(row.amount_tolerance),
        },
        summary: SummaryDto::from(&row.summary.0),
    })
}

fn result_from_row(row: ResultRow) -> Result<ResultDto, AppError> {
    let status = status_from_str(&row.status).map_err(AppError::Internal)?;
    let invoice = row.invoice.map(|json| InvoiceDto::from(&json.0));
    let payment = row.payment.map(|json| PaymentDto::from(&json.0));

    Ok(ResultDto {
        status: status.as_str().to_string(),
        invoice,
        payment,
        criteria: MatchCriteriaDto::from(&row.criteria.0),
        explanation: row.explanation,
        review_required: row.review_required,
    })
}

fn build_export_csv(detail: &ReconciliationDetailDto) -> Result<String, AppError> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record([
            "status",
            "review_required",
            "invoice_number",
            "supplier_name",
            "invoice_date",
            "invoice_amount",
            "invoice_currency",
            "payment_reference",
            "payment_date",
            "payment_amount",
            "payment_currency",
            "variance",
            "explanation",
            "criteria",
        ])
        .map_err(|_| {
            AppError::Internal("The CSV export header could not be written.".to_string())
        })?;

    for result in &detail.results {
        let invoice = result.invoice.as_ref();
        let payment = result.payment.as_ref();
        let supplier = invoice
            .map(|record| record.supplier_name.as_str())
            .or_else(|| payment.map(|record| record.supplier_name.as_str()))
            .unwrap_or_default();
        let variance = result.criteria.amount_variance.clone().unwrap_or_default();
        let criteria = serde_json::to_string(&result.criteria)?;

        writer
            .write_record([
                safe_cell(&result.status),
                safe_cell(if result.review_required {
                    "true"
                } else {
                    "false"
                }),
                safe_cell(
                    invoice
                        .map(|record| record.invoice_number.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(supplier),
                safe_cell(
                    invoice
                        .map(|record| record.invoice_date.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(
                    invoice
                        .map(|record| record.amount.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(
                    invoice
                        .map(|record| record.currency.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(
                    payment
                        .and_then(|record| record.payment_reference.as_deref())
                        .unwrap_or_default(),
                ),
                safe_cell(
                    payment
                        .map(|record| record.payment_date.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(
                    payment
                        .map(|record| record.amount.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(
                    payment
                        .map(|record| record.currency.as_str())
                        .unwrap_or_default(),
                ),
                safe_cell(&variance),
                safe_cell(&result.explanation),
                safe_cell(&criteria),
            ])
            .map_err(|_| {
                AppError::Internal("The CSV export row could not be written.".to_string())
            })?;
    }

    let bytes = writer
        .into_inner()
        .map_err(|_| AppError::Internal("The CSV export could not be finalised.".to_string()))?;
    String::from_utf8(bytes)
        .map_err(|_| AppError::Internal("The CSV export was not valid UTF-8.".to_string()))
}

fn safe_cell(value: &str) -> String {
    let first = value.chars().next();
    let dangerous = matches!(first, Some('=' | '+' | '-' | '@' | '\t' | '\r'));
    if dangerous && Decimal::from_str(value.trim()).is_err() {
        format!("'{value}")
    } else {
        value.to_string()
    }
}
