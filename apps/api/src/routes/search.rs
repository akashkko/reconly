use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use reconciliation_core::model::{
    is_supported_currency, ReconciliationStatus, SUPPORTED_CURRENCIES,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::auth::context::OrgContext;
use crate::dto::{money, InvoiceDto, PaymentDto, ResultDto};
use crate::error::AppError;
use crate::AppState;

const DEFAULT_PAGE_SIZE: i64 = 25;
const MAX_PAGE_SIZE: i64 = 100;
const ALL_RECORD_TYPES: [&str; 5] = [
    "invoice",
    "payment",
    "reconciliation",
    "exception",
    "supplier",
];

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub types: Option<String>,
    pub status: Option<String>,
    pub discrepancy_type: Option<String>,
    pub supplier: Option<String>,
    pub currency: Option<String>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
    pub min_amount: Option<String>,
    pub max_amount: Option<String>,
    pub invoice_number: Option<String>,
    pub payment_reference: Option<String>,
    pub period: Option<String>,
    pub sort: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchResultItem {
    pub record_type: String,
    pub id: String,
    pub reference: String,
    pub supplier_name: Option<String>,
    pub amount: Option<String>,
    pub currency: Option<String>,
    pub status: Option<String>,
    pub status_detail: Option<String>,
    pub occurred_at: Option<NaiveDate>,
    pub source: Option<String>,
    pub description: Option<String>,
    pub period_label: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchResponse {
    pub items: Vec<SearchResultItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub query: String,
    pub sort: String,
}

#[derive(Debug, FromRow)]
struct SearchRow {
    record_type: String,
    id: String,
    reference: String,
    supplier_name: Option<String>,
    amount: Option<Decimal>,
    currency: Option<String>,
    status: Option<String>,
    status_detail: Option<String>,
    occurred_at: Option<NaiveDate>,
    source: Option<String>,
    description: Option<String>,
    period_label: Option<String>,
}

const SEARCH_CTE: &str = r#"
WITH combined AS (
    SELECT
        'invoice'::text AS record_type,
        i.id::text AS id,
        i.invoice_number AS reference,
        i.supplier_name AS supplier_name,
        i.amount AS amount,
        i.currency AS currency,
        'imported'::text AS status,
        NULL::text AS status_detail,
        i.invoice_date AS occurred_at,
        ib.original_filename AS source,
        i.purchase_order AS description,
        NULL::text AS period_label,
        (CASE
            WHEN lower(i.invoice_number) = lower($2) THEN 100
            WHEN lower(i.invoice_number) LIKE lower($2) || '%' THEN 80
            WHEN lower(i.supplier_name) = lower($2) THEN 90
            WHEN lower(i.supplier_name) LIKE lower($2) || '%' THEN 70
            ELSE 25
        END)::bigint AS relevance
    FROM invoices i
    JOIN import_batches ib ON ib.id = i.import_id
    WHERE i.organization_id = $15
      AND ($1 = '%'
       OR i.invoice_number ILIKE $1 ESCAPE '\'
       OR i.supplier_name ILIKE $1 ESCAPE '\'
       OR COALESCE(i.purchase_order, '') ILIKE $1 ESCAPE '\')

    UNION ALL

    SELECT
        'payment'::text,
        p.id::text,
        COALESCE(p.payment_reference, p.invoice_reference, 'Payment at row ' || p.source_row),
        p.supplier_name,
        p.amount,
        p.currency,
        'imported'::text,
        NULL::text,
        p.payment_date,
        ib.original_filename,
        p.invoice_reference,
        NULL::text,
        (CASE
            WHEN lower(COALESCE(p.payment_reference, '')) = lower($2) THEN 100
            WHEN lower(COALESCE(p.payment_reference, '')) LIKE lower($2) || '%' THEN 80
            WHEN lower(COALESCE(p.invoice_reference, '')) = lower($2) THEN 95
            WHEN lower(p.supplier_name) = lower($2) THEN 90
            ELSE 25
        END)::bigint
    FROM payments p
    JOIN import_batches ib ON ib.id = p.import_id
    WHERE p.organization_id = $15
      AND ($1 = '%'
       OR COALESCE(p.payment_reference, '') ILIKE $1 ESCAPE '\'
       OR COALESCE(p.invoice_reference, '') ILIKE $1 ESCAPE '\'
       OR p.supplier_name ILIKE $1 ESCAPE '\')

    UNION ALL

    SELECT
        'reconciliation'::text,
        r.id::text,
        COALESCE(r.period_label, 'Run ' || left(r.id::text, 8)),
        NULL::text,
        CASE WHEN $7::text IS NULL THEN NULL::numeric
             ELSE COALESCE((r.summary -> 'matched_by_currency' ->> $7::text)::numeric, 0)
        END,
        $7::text,
        CASE WHEN COALESCE((r.summary ->> 'review_required')::int, 0) > 0
             THEN 'needs_review' ELSE 'completed' END,
        NULL::text,
        r.created_at::date,
        COALESCE(ib1.original_filename, '') || ' + ' || COALESCE(ib2.original_filename, ''),
        NULL::text,
        r.period_label,
        (CASE
            WHEN lower(COALESCE(r.period_label, '')) = lower($2) THEN 100
            WHEN lower(COALESCE(r.period_label, '')) LIKE lower($2) || '%' THEN 80
            WHEN r.id::text ILIKE $2 || '%' THEN 70
            ELSE 20
        END)::bigint
    FROM reconciliations r
    JOIN import_batches ib1 ON ib1.id = r.invoice_import_id
    JOIN import_batches ib2 ON ib2.id = r.payment_import_id
    WHERE r.organization_id = $15
      AND ($1 = '%'
       OR COALESCE(r.period_label, '') ILIKE $1 ESCAPE '\'
       OR r.id::text ILIKE $1 ESCAPE '\'
       OR ib1.original_filename ILIKE $1 ESCAPE '\'
       OR ib2.original_filename ILIKE $1 ESCAPE '\')

    UNION ALL

    SELECT
        'exception'::text,
        e.id::text,
        e.reference,
        rr.supplier_name,
        COALESCE(rr.invoice_amount, rr.payment_amount),
        COALESCE(rr.invoice ->> 'currency', rr.payment ->> 'currency'),
        e.status,
        rr.status,
        COALESCE(
            (rr.invoice ->> 'invoice_date')::date,
            (rr.payment ->> 'payment_date')::date,
            r.created_at::date
        ),
        NULL::text,
        rr.explanation,
        r.period_label,
        (CASE
            WHEN lower(e.reference) = lower($2) THEN 100
            WHEN lower(e.reference) LIKE lower($2) || '%' THEN 80
            WHEN lower(COALESCE(rr.invoice_number, '')) = lower($2) THEN 95
            WHEN lower(COALESCE(rr.payment_reference, '')) = lower($2) THEN 95
            WHEN lower(COALESCE(rr.supplier_name, '')) = lower($2) THEN 90
            ELSE 30
        END)::bigint
    FROM exceptions e
    JOIN reconciliation_results rr ON rr.id = e.result_id
    JOIN reconciliations r ON r.id = rr.reconciliation_id
    WHERE e.organization_id = $15
      AND ($1 = '%'
       OR e.reference ILIKE $1 ESCAPE '\'
       OR COALESCE(rr.invoice_number, '') ILIKE $1 ESCAPE '\'
       OR COALESCE(rr.payment_reference, '') ILIKE $1 ESCAPE '\'
       OR COALESCE(rr.supplier_name, '') ILIKE $1 ESCAPE '\'
       OR rr.explanation ILIKE $1 ESCAPE '\')

    UNION ALL

    SELECT
        'supplier'::text,
        lower(s.supplier_name),
        s.supplier_name,
        s.supplier_name,
        NULL::numeric,
        NULL::text,
        'supplier'::text,
        NULL::text,
        max(s.occurred_at)::date,
        NULL::text,
        NULL::text,
        NULL::text,
        (CASE
            WHEN lower(s.supplier_name) = lower($2) THEN 100
            WHEN lower(s.supplier_name) LIKE lower($2) || '%' THEN 80
            ELSE 20
        END)::bigint
    FROM (
        SELECT supplier_name, invoice_date AS occurred_at
        FROM invoices WHERE organization_id = $15
        UNION ALL
        SELECT supplier_name, payment_date
        FROM payments WHERE organization_id = $15
    ) s
    WHERE s.supplier_name ILIKE $1 ESCAPE '\'
    GROUP BY s.supplier_name
)
"#;

const SEARCH_FILTERS: &str = r#"
WHERE ($3::text[] IS NULL OR record_type = ANY($3))
  AND ($4::text IS NULL OR (record_type IN ('exception', 'reconciliation') AND status = $4))
  AND ($5::text IS NULL OR (record_type = 'exception' AND status_detail = $5))
  AND ($6::text IS NULL OR (record_type IN ('invoice', 'payment', 'exception', 'supplier') AND supplier_name ILIKE $6 ESCAPE '\'))
  AND ($7::text IS NULL OR currency = $7)
  AND ($8::date IS NULL OR occurred_at >= $8)
  AND ($9::date IS NULL OR occurred_at <= $9)
  AND ($10::numeric IS NULL OR amount >= $10)
  AND ($11::numeric IS NULL OR amount <= $11)
  AND ($12::text IS NULL OR (record_type = 'invoice' AND reference ILIKE $12 ESCAPE '\'))
  AND ($13::text IS NULL OR (record_type = 'payment' AND reference ILIKE $13 ESCAPE '\'))
  AND ($14::text IS NULL OR (record_type IN ('reconciliation', 'exception') AND period_label ILIKE $14 ESCAPE '\'))
"#;

#[utoipa::path(
    get,
    path = "/api/v1/search",
    tag = "search",
    params(SearchQuery),
    responses((status = 200, body = SearchResponse))
)]
pub async fn search(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<SearchQuery>,
) -> Result<Json<SearchResponse>, AppError> {
    org.require("reconciliations.read")?;
    let q_raw = query.q.as_deref().unwrap_or_default().trim().to_string();
    let q_pattern = if q_raw.is_empty() {
        "%".to_string()
    } else {
        like_pattern(&q_raw)
    };
    let types = parse_types(query.types.as_deref())?;
    let status = parse_status_filter(query.status.as_deref())?;
    let discrepancy_type = parse_discrepancy_type(query.discrepancy_type.as_deref())?;
    let supplier_pattern = query
        .supplier
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(like_pattern);
    let currency = normalize_filter_currency(query.currency.as_deref())?;
    let min_amount = parse_filter_amount(query.min_amount.as_deref(), "min_amount")?;
    let max_amount = parse_filter_amount(query.max_amount.as_deref(), "max_amount")?;
    if let (Some(min), Some(max)) = (min_amount, max_amount) {
        if min > max {
            return Err(AppError::InvalidRequest(
                "min_amount must be less than or equal to max_amount.".to_string(),
            ));
        }
    }
    if let (Some(from), Some(to)) = (query.date_from, query.date_to) {
        if from > to {
            return Err(AppError::InvalidRequest(
                "date_from must be earlier than or equal to date_to.".to_string(),
            ));
        }
    }
    let invoice_pattern = query
        .invoice_number
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(like_pattern);
    let payment_pattern = query
        .payment_reference
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(like_pattern);
    let period_pattern = query
        .period
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(like_pattern);
    let sort = match query.sort.as_deref().unwrap_or("relevance") {
        "relevance" => "relevance DESC, occurred_at DESC NULLS LAST, record_type, reference",
        "date" => "occurred_at DESC NULLS LAST, relevance DESC, record_type, reference",
        "amount" => "amount DESC NULLS LAST, occurred_at DESC NULLS LAST, relevance DESC",
        other => {
            return Err(AppError::InvalidRequest(format!(
                "sort must be relevance, date or amount, not '{other}'."
            )))
        }
    };
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query
        .page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    let offset = (page - 1) * page_size;

    let count_sql = format!("{SEARCH_CTE} SELECT count(*)::bigint FROM combined {SEARCH_FILTERS}");
    let count_query = sqlx::query_scalar::<_, i64>(&count_sql)
        .bind(&q_pattern)
        .bind(&q_raw)
        .bind(types.as_deref())
        .bind(status.as_deref())
        .bind(discrepancy_type.as_deref())
        .bind(supplier_pattern.as_deref())
        .bind(currency.as_deref())
        .bind(query.date_from)
        .bind(query.date_to)
        .bind(min_amount)
        .bind(max_amount)
        .bind(invoice_pattern.as_deref())
        .bind(payment_pattern.as_deref())
        .bind(period_pattern.as_deref())
        .bind(org.organization_id);
    let total = count_query.fetch_one(&state.pool).await?;

    let rows_sql = format!(
        "{SEARCH_CTE} SELECT * FROM combined {SEARCH_FILTERS} ORDER BY {sort} LIMIT $16 OFFSET $17"
    );
    let rows = sqlx::query_as::<_, SearchRow>(&rows_sql)
        .bind(&q_pattern)
        .bind(&q_raw)
        .bind(types.as_deref())
        .bind(status.as_deref())
        .bind(discrepancy_type.as_deref())
        .bind(supplier_pattern.as_deref())
        .bind(currency.as_deref())
        .bind(query.date_from)
        .bind(query.date_to)
        .bind(min_amount)
        .bind(max_amount)
        .bind(invoice_pattern.as_deref())
        .bind(payment_pattern.as_deref())
        .bind(period_pattern.as_deref())
        .bind(org.organization_id)
        .bind(page_size)
        .bind(offset)
        .fetch_all(&state.pool)
        .await?;

    let items = rows
        .into_iter()
        .map(|row| SearchResultItem {
            record_type: row.record_type,
            id: row.id,
            reference: row.reference,
            supplier_name: row.supplier_name,
            amount: row.amount.map(money),
            currency: row.currency,
            status: row.status,
            status_detail: row.status_detail,
            occurred_at: row.occurred_at,
            source: row.source,
            description: row.description,
            period_label: row.period_label,
        })
        .collect();

    Ok(Json(SearchResponse {
        items,
        total,
        page,
        page_size,
        query: q_raw,
        sort: query.sort.unwrap_or_else(|| "relevance".to_string()),
    }))
}

fn parse_types(value: Option<&str>) -> Result<Option<Vec<String>>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let values: Vec<String> = value
        .split(',')
        .map(|entry| entry.trim().to_lowercase())
        .filter(|entry| !entry.is_empty())
        .collect();
    if values.is_empty() {
        return Ok(None);
    }
    if let Some(invalid) = values
        .iter()
        .find(|entry| !ALL_RECORD_TYPES.contains(&entry.as_str()))
    {
        return Err(AppError::InvalidRequest(format!(
            "Unsupported record type '{invalid}'."
        )));
    }
    Ok(Some(values))
}

fn parse_status_filter(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let normalized = value.trim().to_lowercase();
    let allowed = [
        "open",
        "under_investigation",
        "resolved",
        "escalated",
        "completed",
        "needs_review",
    ];
    if !allowed.contains(&normalized.as_str()) {
        return Err(AppError::InvalidRequest(format!(
            "Unsupported status filter '{value}'."
        )));
    }
    Ok(Some(normalized))
}

fn parse_discrepancy_type(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let normalized = value.trim().to_lowercase();
    let parsed = normalized.parse::<ReconciliationStatus>().map_err(|_| {
        AppError::InvalidRequest(format!("Unsupported discrepancy type '{value}'."))
    })?;
    if parsed == ReconciliationStatus::Matched {
        return Err(AppError::InvalidRequest(
            "discrepancy_type must be an exception status, not 'matched'.".to_string(),
        ));
    }
    Ok(Some(parsed.as_str().to_string()))
}

fn normalize_filter_currency(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let normalized = value.trim().to_uppercase();
    if !is_supported_currency(&normalized) {
        return Err(AppError::InvalidRequest(format!(
            "currency must be one of {}.",
            SUPPORTED_CURRENCIES.join(", ")
        )));
    }
    Ok(Some(normalized))
}

fn parse_filter_amount(value: Option<&str>, field: &str) -> Result<Option<Decimal>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    value
        .trim()
        .parse::<Decimal>()
        .map(Some)
        .map_err(|_| AppError::InvalidRequest(format!("{field} must be a decimal amount.")))
}

fn like_pattern(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecordResultItem {
    pub reconciliation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub status: String,
    pub explanation: String,
    pub review_required: bool,
    pub result: ResultDto,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecordDetailResponse {
    pub record_type: String,
    pub invoice: Option<InvoiceDto>,
    pub payment: Option<PaymentDto>,
    pub related_results: Vec<RecordResultItem>,
}

#[derive(Debug, FromRow)]
struct RecordResultRow {
    reconciliation_id: Uuid,
    created_at: DateTime<Utc>,
    status: String,
    explanation: String,
    review_required: bool,
    invoice: Option<sqlx::types::Json<reconciliation_core::model::InvoiceRecord>>,
    payment: Option<sqlx::types::Json<reconciliation_core::model::PaymentRecord>>,
    criteria: sqlx::types::Json<reconciliation_core::model::MatchCriteria>,
}

async fn results_for_invoice(
    pool: &sqlx::PgPool,
    organization_id: Uuid,
    invoice_number: &str,
) -> Result<Vec<RecordResultRow>, sqlx::Error> {
    sqlx::query_as::<_, RecordResultRow>(
        "SELECT rr.reconciliation_id, r.created_at, rr.status, rr.explanation,
                rr.review_required, rr.invoice, rr.payment, rr.criteria
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE rr.invoice_number = $1 AND r.organization_id = $2
         ORDER BY r.created_at DESC, rr.result_order",
    )
    .bind(invoice_number)
    .bind(organization_id)
    .fetch_all(pool)
    .await
}

async fn results_for_payment(
    pool: &sqlx::PgPool,
    organization_id: Uuid,
    payment: &reconciliation_core::model::PaymentRecord,
) -> Result<Vec<RecordResultRow>, sqlx::Error> {
    sqlx::query_as::<_, RecordResultRow>(
        "SELECT rr.reconciliation_id, r.created_at, rr.status, rr.explanation,
                rr.review_required, rr.invoice, rr.payment, rr.criteria
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.organization_id = $3
           AND (($1::text IS NOT NULL AND (
                    rr.payment_reference = $1 OR rr.payment ->> 'payment_reference' = $1
                ))
            OR ($2::text IS NOT NULL AND rr.payment ->> 'invoice_reference' = $2))
         ORDER BY r.created_at DESC, rr.result_order",
    )
    .bind(payment.payment_reference.as_deref())
    .bind(payment.invoice_reference.as_deref())
    .bind(organization_id)
    .fetch_all(pool)
    .await
}

#[utoipa::path(
    get,
    path = "/api/v1/records/{record_type}/{id}",
    tag = "search",
    params(
        ("record_type" = String, Path, description = "invoice or payment"),
        ("id" = Uuid, Path, description = "Record identifier")
    ),
    responses((status = 200, body = RecordDetailResponse))
)]
pub async fn record_detail(
    State(state): State<AppState>,
    org: OrgContext,
    Path((record_type, id)): Path<(String, Uuid)>,
) -> Result<Json<RecordDetailResponse>, AppError> {
    org.require("reconciliations.read")?;
    match record_type.to_ascii_lowercase().as_str() {
        "invoice" => {
            let invoice = crate::db::invoice_by_id(&state.pool, org.organization_id, id)
                .await?
                .ok_or_else(|| AppError::NotFound("Invoice was not found.".to_string()))?;
            let results =
                results_for_invoice(&state.pool, org.organization_id, &invoice.invoice_number)
                    .await?;
            Ok(Json(RecordDetailResponse {
                record_type: "invoice".to_string(),
                invoice: Some(InvoiceDto::from(&invoice)),
                payment: None,
                related_results: result_items(results),
            }))
        }
        "payment" => {
            let payment = crate::db::payment_by_id(&state.pool, org.organization_id, id)
                .await?
                .ok_or_else(|| AppError::NotFound("Payment was not found.".to_string()))?;
            let results = results_for_payment(&state.pool, org.organization_id, &payment).await?;
            Ok(Json(RecordDetailResponse {
                record_type: "payment".to_string(),
                invoice: None,
                payment: Some(PaymentDto::from(&payment)),
                related_results: result_items(results),
            }))
        }
        other => Err(AppError::InvalidRequest(format!(
            "record_type must be invoice or payment, not '{other}'."
        ))),
    }
}

fn result_items(rows: Vec<RecordResultRow>) -> Vec<RecordResultItem> {
    rows.into_iter()
        .map(|row| {
            let status = row.status.parse::<ReconciliationStatus>().ok();
            let result = ResultDto {
                status: row.status,
                invoice: row.invoice.as_ref().map(|value| InvoiceDto::from(&value.0)),
                payment: row.payment.as_ref().map(|value| PaymentDto::from(&value.0)),
                criteria: crate::dto::MatchCriteriaDto::from(&row.criteria.0),
                explanation: row.explanation.clone(),
                review_required: row.review_required,
                exception_id: None,
                exception_status: None,
            };
            RecordResultItem {
                reconciliation_id: row.reconciliation_id,
                created_at: row.created_at,
                status: status
                    .map(|value| value.as_str().to_string())
                    .unwrap_or_default(),
                explanation: row.explanation,
                review_required: row.review_required,
                result,
            }
        })
        .collect()
}
