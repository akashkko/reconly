use std::str::FromStr;

use axum::{
    extract::{
        rejection::{JsonRejection, PathRejection},
        Path, Query, State,
    },
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use reconciliation_core::engine::reconcile;
use reconciliation_core::model::{
    is_supported_currency, ReconciliationConfig, ReconciliationStatus, SUPPORTED_CURRENCIES,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::types::Json as SqlJson;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::audit::{self, AuditEvent};
use crate::auth::context::OrgContext;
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
const DEFAULT_PAGE_SIZE: i64 = 25;
const MAX_PAGE_SIZE: i64 = 100;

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
    org: OrgContext,
    payload: Result<Json<CreateReconciliationRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<ReconciliationDetailDto>), AppError> {
    org.require("reconciliations.create")?;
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
    let (period_label, period_start, period_end) = resolve_period(
        request.period_label.as_deref(),
        request.period_start,
        request.period_end,
    )?;

    ensure_import_kind(
        &state,
        org.organization_id,
        request.invoice_import_id,
        "invoice",
        "invoice_import_id",
    )
    .await?;
    ensure_import_kind(
        &state,
        org.organization_id,
        request.payment_import_id,
        "payment",
        "payment_import_id",
    )
    .await?;

    let invoices =
        db::load_invoices(&state.pool, org.organization_id, request.invoice_import_id).await?;
    let payments =
        db::load_payments(&state.pool, org.organization_id, request.payment_import_id).await?;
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

    let _created_at =
        sqlx::query_scalar::<_, DateTime<Utc>>(
            "INSERT INTO reconciliations
         (id, organization_id, invoice_import_id, payment_import_id, date_window_days,
          amount_tolerance, summary, period_label, period_start, period_end)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING created_at",
        )
        .bind(id)
        .bind(org.organization_id)
        .bind(request.invoice_import_id)
        .bind(request.payment_import_id)
        .bind(i32::try_from(config.date_window_days).map_err(|_| {
            AppError::Internal("Date window exceeds the supported range.".to_string())
        })?)
        .bind(config.amount_tolerance)
        .bind(SqlJson(report.summary.clone()))
        .bind(&period_label)
        .bind(period_start)
        .bind(period_end)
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

        let result_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO reconciliation_results
             (id, organization_id, reconciliation_id, result_order, status, currency, invoice_number,
              payment_reference, supplier_name, invoice_amount, payment_amount, variance, explanation,
              review_required, criteria, invoice, payment)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
        )
        .bind(result_id)
        .bind(org.organization_id)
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

        if result.status != ReconciliationStatus::Matched {
            let exception_id = Uuid::new_v4();
            let reference = format!("EXC-{}", result_id.simple().to_string()[..8].to_uppercase());
            sqlx::query(
                "INSERT INTO exceptions (id, organization_id, result_id, reference, status)
                 VALUES ($1, $2, $3, $4, 'open')",
            )
            .bind(exception_id)
            .bind(org.organization_id)
            .bind(result_id)
            .bind(&reference)
            .execute(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO exception_history
                 (id, organization_id, exception_id, from_status, to_status, note, changed_by)
                 VALUES ($1, $2, $3, NULL, 'open', $4, $5)",
            )
            .bind(Uuid::new_v4())
            .bind(org.organization_id)
            .bind(exception_id)
            .bind("Exception created by reconciliation run.")
            .bind(&org.clerk_user_id)
            .execute(&mut *transaction)
            .await?;
        }
    }

    transaction.commit().await?;
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "reconciliation.created",
            target_type: Some("reconciliation"),
            target_id: Some(&id.to_string()),
            metadata: serde_json::json!({ "period_label": period_label }),
            event_key: Some(format!("reconciliation:{id}")),
        },
    )
    .await?;

    let detail = load_detail(&state, org.organization_id, id)
        .await?
        .ok_or_else(|| {
            AppError::Internal("The new reconciliation could not be loaded.".to_string())
        })?;

    Ok((StatusCode::CREATED, Json(detail)))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReconciliationListQuery {
    pub period: Option<String>,
    pub currency: Option<String>,
    pub status: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[utoipa::path(
    get,
    path = "/api/v1/reconciliations",
    tag = "reconciliations",
    params(ReconciliationListQuery),
    responses((status = 200, body = ReconciliationListDto))
)]
pub async fn list_reconciliations(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<ReconciliationListQuery>,
) -> Result<Json<ReconciliationListDto>, AppError> {
    org.require("reconciliations.read")?;
    let period_pattern = query
        .period
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("%{}%", value.trim().replace('%', "\\%").replace('_', "\\_")));
    let currency = match query
        .currency
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        Some(value) => {
            let normalized = value.trim().to_uppercase();
            if !is_supported_currency(&normalized) {
                return Err(AppError::InvalidRequest(format!(
                    "currency must be one of {}.",
                    SUPPORTED_CURRENCIES.join(", ")
                )));
            }
            Some(normalized)
        }
        None => None,
    };
    let status = match query
        .status
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        Some(value) => {
            let normalized = value.trim().to_lowercase();
            if normalized != "completed" && normalized != "needs_review" {
                return Err(AppError::InvalidRequest(
                    "status must be completed or needs_review.".to_string(),
                ));
            }
            Some(normalized)
        }
        None => None,
    };
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let offset = (page - 1) * page_size;

    let total = sqlx::query_scalar::<_, i64>(
        "SELECT count(*)::bigint FROM reconciliations
         WHERE organization_id = $1
           AND ($2::text IS NULL OR period_label ILIKE $2 ESCAPE '\\')
           AND ($3::text IS NULL OR summary -> 'matched_by_currency' ? $3)
           AND ($4::text IS NULL OR
                (CASE WHEN COALESCE((summary ->> 'review_required')::int, 0) > 0
                      THEN 'needs_review' ELSE 'completed' END) = $4)",
    )
    .bind(org.organization_id)
    .bind(period_pattern.as_deref())
    .bind(currency.as_deref())
    .bind(status.as_deref())
    .fetch_one(&state.pool)
    .await?;

    let rows = sqlx::query_as::<_, ReconciliationRow>(
        "SELECT id, invoice_import_id, payment_import_id, date_window_days, amount_tolerance, summary,
                period_label, period_start, period_end, created_at
         FROM reconciliations
         WHERE organization_id = $1
           AND ($2::text IS NULL OR period_label ILIKE $2 ESCAPE '\\')
           AND ($3::text IS NULL OR summary -> 'matched_by_currency' ? $3)
           AND ($4::text IS NULL OR
                (CASE WHEN COALESCE((summary ->> 'review_required')::int, 0) > 0
                      THEN 'needs_review' ELSE 'completed' END) = $4)
         ORDER BY created_at DESC, id
         LIMIT $5 OFFSET $6",
    )
    .bind(org.organization_id)
    .bind(period_pattern.as_deref())
    .bind(currency.as_deref())
    .bind(status.as_deref())
    .bind(page_size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(list_item_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(ReconciliationListDto {
        items,
        total,
        page,
        page_size,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CompareQuery {
    pub base: Uuid,
    pub compare: Uuid,
    pub currency: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ComparisonSide {
    pub id: Uuid,
    pub period_label: Option<String>,
    pub created_at: DateTime<Utc>,
    pub matched_amount: String,
    pub matched_count: i64,
    pub exception_count: i64,
    pub unmatched_invoice_count: i64,
    pub unmatched_invoice_amount: String,
    pub unmatched_payment_count: i64,
    pub unmatched_payment_amount: String,
    pub discrepancy_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ComparisonDeltas {
    pub matched_amount: String,
    pub matched_count: i64,
    pub exception_count: i64,
    pub unmatched_invoice_count: i64,
    pub unmatched_invoice_amount: String,
    pub unmatched_payment_count: i64,
    pub unmatched_payment_amount: String,
    pub discrepancy_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReconciliationComparison {
    pub currency: String,
    pub base: ComparisonSide,
    pub compare: ComparisonSide,
    pub deltas: ComparisonDeltas,
}

#[utoipa::path(
    get,
    path = "/api/v1/reconciliations/compare",
    tag = "reconciliations",
    params(CompareQuery),
    responses((status = 200, body = ReconciliationComparison))
)]
pub async fn compare_reconciliations(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<CompareQuery>,
) -> Result<Json<ReconciliationComparison>, AppError> {
    org.require("reconciliations.read")?;
    let base = load_detail(&state, org.organization_id, query.base)
        .await?
        .ok_or_else(|| AppError::NotFound("Base reconciliation was not found.".to_string()))?;
    let compare = load_detail(&state, org.organization_id, query.compare)
        .await?
        .ok_or_else(|| {
            AppError::NotFound("Comparison reconciliation was not found.".to_string())
        })?;

    let currency = resolve_comparison_currency(query.currency.as_deref(), &base, &compare)?;
    let base_side = comparison_side(&base, &currency);
    let compare_side = comparison_side(&compare, &currency);

    let deltas = ComparisonDeltas {
        matched_amount: crate::dto::money(
            parse_money(&compare_side.matched_amount) - parse_money(&base_side.matched_amount),
        ),
        matched_count: compare_side.matched_count - base_side.matched_count,
        exception_count: compare_side.exception_count - base_side.exception_count,
        unmatched_invoice_count: compare_side.unmatched_invoice_count
            - base_side.unmatched_invoice_count,
        unmatched_invoice_amount: crate::dto::money(
            parse_money(&compare_side.unmatched_invoice_amount)
                - parse_money(&base_side.unmatched_invoice_amount),
        ),
        unmatched_payment_count: compare_side.unmatched_payment_count
            - base_side.unmatched_payment_count,
        unmatched_payment_amount: crate::dto::money(
            parse_money(&compare_side.unmatched_payment_amount)
                - parse_money(&base_side.unmatched_payment_amount),
        ),
        discrepancy_count: compare_side.discrepancy_count - base_side.discrepancy_count,
    };

    Ok(Json(ReconciliationComparison {
        currency,
        base: base_side,
        compare: compare_side,
        deltas,
    }))
}

fn comparison_side(detail: &ReconciliationDetailDto, currency: &str) -> ComparisonSide {
    let results: Vec<&ResultDto> = detail
        .results
        .iter()
        .filter(|result| {
            result
                .invoice
                .as_ref()
                .map(|invoice| invoice.currency.as_str())
                .or_else(|| {
                    result
                        .payment
                        .as_ref()
                        .map(|payment| payment.currency.as_str())
                })
                == Some(currency)
        })
        .collect();
    let matched: Vec<&&ResultDto> = results
        .iter()
        .filter(|result| result.status == "matched")
        .collect();
    let matched_amount = matched
        .iter()
        .filter_map(|result| {
            result
                .invoice
                .as_ref()
                .map(|invoice| parse_money(&invoice.amount))
        })
        .sum();
    let unmatched_invoice: Vec<&&ResultDto> = results
        .iter()
        .filter(|result| result.status == "missing_payment")
        .collect();
    let unmatched_invoice_amount = unmatched_invoice
        .iter()
        .filter_map(|result| {
            result
                .invoice
                .as_ref()
                .map(|invoice| parse_money(&invoice.amount))
        })
        .sum();
    let unmatched_payment: Vec<&&ResultDto> = results
        .iter()
        .filter(|result| result.status == "unmatched_payment")
        .collect();
    let unmatched_payment_amount = unmatched_payment
        .iter()
        .filter_map(|result| {
            result
                .payment
                .as_ref()
                .map(|payment| parse_money(&payment.amount))
        })
        .sum();
    let discrepancy_count = results
        .iter()
        .filter(|result| {
            matches!(
                result.status.as_str(),
                "amount_discrepancy"
                    | "date_discrepancy"
                    | "supplier_mismatch"
                    | "currency_mismatch"
            )
        })
        .count();

    ComparisonSide {
        id: detail.id,
        period_label: detail.period_label.clone(),
        created_at: detail.created_at,
        matched_amount: crate::dto::money(matched_amount),
        matched_count: matched.len() as i64,
        exception_count: results
            .iter()
            .filter(|result| result.status != "matched")
            .count() as i64,
        unmatched_invoice_count: unmatched_invoice.len() as i64,
        unmatched_invoice_amount: crate::dto::money(unmatched_invoice_amount),
        unmatched_payment_count: unmatched_payment.len() as i64,
        unmatched_payment_amount: crate::dto::money(unmatched_payment_amount),
        discrepancy_count: discrepancy_count as i64,
    }
}

fn resolve_comparison_currency(
    requested: Option<&str>,
    base: &ReconciliationDetailDto,
    compare: &ReconciliationDetailDto,
) -> Result<String, AppError> {
    let available = |detail: &ReconciliationDetailDto| {
        let mut set = std::collections::BTreeSet::new();
        set.extend(detail.summary.matched_by_currency.keys().cloned());
        for result in &detail.results {
            if let Some(invoice) = &result.invoice {
                set.insert(invoice.currency.clone());
            }
            if let Some(payment) = &result.payment {
                set.insert(payment.currency.clone());
            }
        }
        set
    };
    let base_currencies = available(base);
    let compare_currencies = available(compare);
    let common: Vec<String> = base_currencies
        .intersection(&compare_currencies)
        .cloned()
        .collect();
    if common.is_empty() {
        return Err(AppError::InvalidRequest(
            "The selected runs have no currency in common.".to_string(),
        ));
    }
    if let Some(value) = requested {
        let normalized = value.trim().to_uppercase();
        if !common.contains(&normalized) {
            return Err(AppError::InvalidRequest(format!(
                "currency '{normalized}' is not present in both runs."
            )));
        }
        return Ok(normalized);
    }
    if common.contains(&"MYR".to_string()) {
        Ok("MYR".to_string())
    } else {
        Ok(common[0].clone())
    }
}

fn parse_money(value: &str) -> Decimal {
    Decimal::from_str(value).unwrap_or(Decimal::ZERO)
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
    org: OrgContext,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Json<ReconciliationDetailDto>, AppError> {
    org.require("reconciliations.read")?;
    let Path(id) = id.map_err(|_| {
        AppError::InvalidRequest("The reconciliation ID must be a valid UUID.".to_string())
    })?;
    load_detail(&state, org.organization_id, id)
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
    org: OrgContext,
    id: Result<Path<Uuid>, PathRejection>,
) -> Result<Response, AppError> {
    org.require("reports.export")?;
    let Path(id) = id.map_err(|_| {
        AppError::InvalidRequest("The reconciliation ID must be a valid UUID.".to_string())
    })?;
    let detail = load_detail(&state, org.organization_id, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Reconciliation '{id}' was not found.")))?;
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "reconciliation.csv_exported",
            target_type: Some("reconciliation"),
            target_id: Some(&id.to_string()),
            metadata: serde_json::json!({}),
            event_key: Some(format!(
                "reconciliation-export:{id}:{}",
                chrono::Utc::now().timestamp_millis()
            )),
        },
    )
    .await?;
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
    organization_id: Uuid,
    id: Uuid,
    expected: &str,
    label: &str,
) -> Result<(), AppError> {
    match db::import_kind(&state.pool, organization_id, id).await? {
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

fn resolve_period(
    label: Option<&str>,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
) -> Result<(String, NaiveDate, NaiveDate), AppError> {
    let today = Utc::now().date_naive();
    let default_start =
        NaiveDate::from_ymd_opt(today.year(), today.month(), 1).ok_or_else(|| {
            AppError::Internal("The current month could not be resolved.".to_string())
        })?;
    let default_end = if today.month() == 12 {
        NaiveDate::from_ymd_opt(today.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(today.year(), today.month() + 1, 1)
    }
    .and_then(|next| next.checked_sub_signed(Duration::days(1)))
    .ok_or_else(|| AppError::Internal("The current month could not be resolved.".to_string()))?;

    let (start, end) = match (start, end) {
        (None, None) => (default_start, default_end),
        (Some(start), Some(end)) => {
            if start > end {
                return Err(AppError::InvalidRequest(
                    "period_start must be earlier than or equal to period_end.".to_string(),
                ));
            }
            (start, end)
        }
        _ => {
            return Err(AppError::InvalidRequest(
                "period_start and period_end must be provided together.".to_string(),
            ))
        }
    };

    let label = label
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if start == default_start && end == default_end {
                start.format("%Y-%m").to_string()
            } else {
                format!("{} to {}", start, end)
            }
        });
    if label.chars().count() > 100 {
        return Err(AppError::InvalidRequest(
            "period_label must be 100 characters or fewer.".to_string(),
        ));
    }
    Ok((label, start, end))
}

pub(crate) async fn load_detail(
    state: &AppState,
    organization_id: Uuid,
    id: Uuid,
) -> Result<Option<ReconciliationDetailDto>, AppError> {
    let Some((row, results)) = db::load_reconciliation(&state.pool, organization_id, id).await?
    else {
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
        period_label: row.period_label,
        period_start: row.period_start,
        period_end: row.period_end,
        summary,
        results,
    }))
}

fn list_item_from_row(row: ReconciliationRow) -> Result<ReconciliationListItemDto, AppError> {
    let date_window_days = u32::try_from(row.date_window_days).map_err(|_| {
        AppError::Internal("Stored date window is outside the supported range.".to_string())
    })?;
    let overall_status = if row.summary.0.review_required > 0 {
        "needs_review".to_string()
    } else {
        "completed".to_string()
    };
    Ok(ReconciliationListItemDto {
        id: row.id,
        created_at: row.created_at,
        invoice_import_id: row.invoice_import_id,
        payment_import_id: row.payment_import_id,
        config: ConfigDto {
            date_window_days,
            amount_tolerance: crate::dto::money(row.amount_tolerance),
        },
        period_label: row.period_label,
        period_start: row.period_start,
        period_end: row.period_end,
        overall_status,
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
        exception_id: row.exception_id,
        exception_status: row.exception_status,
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
