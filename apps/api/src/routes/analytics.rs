use std::collections::HashMap;

use axum::{
    extract::{Query, State},
    Json,
};
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use reconciliation_core::model::{is_supported_currency, ALL_STATUSES, SUPPORTED_CURRENCIES};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};

use uuid::Uuid;

use crate::auth::context::OrgContext;
use crate::dto::money;
use crate::error::AppError;
use crate::AppState;

const DEFAULT_RANGE_DAYS: i64 = 89;
const MAX_RANGE_DAYS: i64 = 365;
const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;

#[derive(Debug, Clone, Copy)]
struct DateRange {
    from: NaiveDate,
    to: NaiveDate,
    from_at: DateTime<Utc>,
    to_exclusive_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AnalyticsQuery {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub currency: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnalyticsTotals {
    pub runs: i64,
    pub matched: i64,
    pub exceptions: i64,
    pub review_required: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ValuePoint {
    pub bucket: String,
    pub value: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MatchedValueAnalytics {
    pub currency: String,
    pub total: String,
    pub series: Vec<ValuePoint>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ActivityPoint {
    pub bucket: String,
    pub matched: i64,
    pub exceptions: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StatusCount {
    pub status: String,
    pub count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ExposurePoint {
    pub status: String,
    pub amount: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MonthlyPoint {
    pub month: String,
    pub matched: i64,
    pub exceptions: i64,
    pub matched_value: String,
    pub unmatched_value: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnalyticsResponse {
    pub from: String,
    pub to: String,
    pub currency: String,
    pub currencies: Vec<String>,
    pub totals: AnalyticsTotals,
    pub matched_value: MatchedValueAnalytics,
    pub activity: Vec<ActivityPoint>,
    pub status_breakdown: Vec<StatusCount>,
    pub discrepancy_breakdown: Vec<StatusCount>,
    pub outstanding_exposure: Vec<ExposurePoint>,
    pub monthly_performance: Vec<MonthlyPoint>,
    pub sufficient_history: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics",
    tag = "analytics",
    params(AnalyticsQuery),
    responses((status = 200, body = AnalyticsResponse))
)]
pub async fn get_analytics(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<AnalyticsQuery>,
) -> Result<Json<AnalyticsResponse>, AppError> {
    org.require("analytics.read")?;
    let range = resolve_range(query.from, query.to)?;
    let currency = resolve_currency(query.currency.as_deref())?;

    let status_counts = fetch_status_counts(&state, org.organization_id, range, &currency).await?;
    let review_required =
        fetch_review_required(&state, org.organization_id, range, &currency).await?;
    let runs = fetch_runs(&state, org.organization_id, range, &currency).await?;
    let matched_value_rows =
        fetch_matched_value(&state, org.organization_id, range, &currency).await?;
    let activity_rows = fetch_activity(&state, org.organization_id, range, &currency).await?;
    let monthly_rows = fetch_monthly(&state, org.organization_id, range, &currency).await?;
    let monthly_values =
        fetch_monthly_values(&state, org.organization_id, range, &currency).await?;
    let exposure_rows = fetch_exposure(&state, org.organization_id, range, &currency).await?;

    let matched = *status_counts.get("matched").unwrap_or(&0);
    let exceptions = status_counts
        .iter()
        .filter(|(status, _)| status.as_str() != "matched")
        .map(|(_, count)| *count)
        .sum::<i64>();

    let matched_value_total = matched_value_rows
        .iter()
        .try_fold(Decimal::ZERO, |total, (_, value)| total.checked_add(*value))
        .ok_or_else(|| AppError::Internal("Matched value total overflowed.".to_string()))?;

    let activity = activity_rows
        .into_iter()
        .map(|(bucket, matched, exceptions)| ActivityPoint {
            bucket: bucket.to_string(),
            matched,
            exceptions,
        })
        .collect::<Vec<_>>();
    let monthly_value_map = monthly_values
        .into_iter()
        .map(|(bucket, matched_value, unmatched_value)| (bucket, (matched_value, unmatched_value)))
        .collect::<HashMap<_, _>>();
    let monthly_performance = monthly_rows
        .into_iter()
        .map(|(bucket, matched, exceptions)| {
            let (matched_value, unmatched_value) = monthly_value_map
                .get(&bucket)
                .copied()
                .unwrap_or((Decimal::ZERO, Decimal::ZERO));
            MonthlyPoint {
                month: bucket.to_string(),
                matched,
                exceptions,
                matched_value: money(matched_value),
                unmatched_value: money(unmatched_value),
            }
        })
        .collect::<Vec<_>>();
    let matched_series = matched_value_rows
        .into_iter()
        .map(|(bucket, value)| ValuePoint {
            bucket: bucket.to_string(),
            value: money(value),
        })
        .collect::<Vec<_>>();

    let status_breakdown = ALL_STATUSES
        .iter()
        .map(|status| StatusCount {
            status: status.as_str().to_string(),
            count: *status_counts.get(status.as_str()).unwrap_or(&0),
        })
        .collect::<Vec<_>>();

    let discrepancy_breakdown = status_breakdown
        .iter()
        .filter(|entry| entry.status != "matched")
        .cloned()
        .collect::<Vec<_>>();

    let exposure_map: HashMap<String, Decimal> = exposure_rows.into_iter().collect();
    let outstanding_exposure = discrepancy_breakdown
        .iter()
        .map(|entry| ExposurePoint {
            status: entry.status.clone(),
            amount: money(
                exposure_map
                    .get(&entry.status)
                    .copied()
                    .unwrap_or(Decimal::ZERO),
            ),
        })
        .collect::<Vec<_>>();

    let sufficient_history = monthly_performance
        .iter()
        .filter(|point| point.matched + point.exceptions > 0)
        .count()
        >= 2;

    Ok(Json(AnalyticsResponse {
        from: range.from.to_string(),
        to: range.to.to_string(),
        currency: currency.clone(),
        currencies: SUPPORTED_CURRENCIES
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
        totals: AnalyticsTotals {
            runs,
            matched,
            exceptions,
            review_required,
        },
        matched_value: MatchedValueAnalytics {
            currency: currency.clone(),
            total: money(matched_value_total),
            series: matched_series,
        },
        activity,
        status_breakdown,
        discrepancy_breakdown,
        outstanding_exposure,
        monthly_performance,
        sufficient_history,
    }))
}

async fn fetch_status_counts(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<HashMap<String, i64>, AppError> {
    let rows = sqlx::query_as::<_, (String, i64)>(
        "SELECT rr.status, COUNT(*)::bigint
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2 AND rr.currency = $3
           AND r.organization_id = $4
         GROUP BY rr.status",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows.into_iter().collect())
}

async fn fetch_review_required(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<i64, AppError> {
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)::bigint
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2
           AND rr.currency = $3 AND rr.review_required
           AND r.organization_id = $4",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(count)
}

async fn fetch_runs(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<i64, AppError> {
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(DISTINCT r.id)::bigint
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2 AND rr.currency = $3
           AND r.organization_id = $4",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(count)
}

async fn fetch_matched_value(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<Vec<(NaiveDate, Decimal)>, AppError> {
    let rows = sqlx::query_as::<_, (NaiveDate, Decimal)>(
        "SELECT date_trunc('day', r.created_at AT TIME ZONE 'UTC')::date AS bucket,
                SUM(COALESCE(jsonb_extract_path_text(r.summary, 'matched_by_currency', $1::text)::numeric, 0)) AS value
         FROM reconciliations r
         WHERE r.created_at >= $2 AND r.created_at < $3
           AND r.organization_id = $4
         GROUP BY bucket
         ORDER BY bucket",
    )
    .bind(currency)
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

async fn fetch_activity(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<Vec<(NaiveDate, i64, i64)>, AppError> {
    let rows = sqlx::query_as::<_, (NaiveDate, i64, i64)>(
        "SELECT date_trunc('day', r.created_at AT TIME ZONE 'UTC')::date AS bucket,
                COUNT(*) FILTER (WHERE rr.status = 'matched')::bigint AS matched,
                COUNT(*) FILTER (WHERE rr.status <> 'matched')::bigint AS exceptions
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2 AND rr.currency = $3
           AND r.organization_id = $4
         GROUP BY bucket
         ORDER BY bucket",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

async fn fetch_monthly(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<Vec<(NaiveDate, i64, i64)>, AppError> {
    let rows = sqlx::query_as::<_, (NaiveDate, i64, i64)>(
        "SELECT date_trunc('month', r.created_at AT TIME ZONE 'UTC')::date AS bucket,
                COUNT(*) FILTER (WHERE rr.status = 'matched')::bigint AS matched,
                COUNT(*) FILTER (WHERE rr.status <> 'matched')::bigint AS exceptions
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2 AND rr.currency = $3
           AND r.organization_id = $4
         GROUP BY bucket
         ORDER BY bucket",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

async fn fetch_monthly_values(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<Vec<(NaiveDate, Decimal, Decimal)>, AppError> {
    let matched_rows = sqlx::query_as::<_, (NaiveDate, Decimal)>(
        "SELECT date_trunc('month', r.created_at AT TIME ZONE 'UTC')::date AS bucket,
                COALESCE(SUM(COALESCE(
                    jsonb_extract_path_text(r.summary, 'matched_by_currency', $1::text)::numeric,
                    0
                )), 0)::numeric AS value
         FROM reconciliations r
         WHERE r.created_at >= $2 AND r.created_at < $3
           AND r.organization_id = $4
         GROUP BY bucket
         ORDER BY bucket",
    )
    .bind(currency)
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;

    let unmatched_rows = sqlx::query_as::<_, (NaiveDate, Decimal)>(
        "SELECT date_trunc('month', r.created_at AT TIME ZONE 'UTC')::date AS bucket,
                COALESCE(SUM(
                    CASE
                        WHEN rr.status = 'amount_discrepancy'
                            THEN ABS(COALESCE(rr.variance, 0))
                        WHEN rr.status IN (
                            'missing_payment', 'duplicate_invoice',
                            'supplier_mismatch', 'currency_mismatch', 'date_discrepancy'
                        ) THEN COALESCE(rr.invoice_amount, 0)
                        WHEN rr.status IN ('unmatched_payment', 'duplicate_payment')
                            THEN COALESCE(rr.payment_amount, 0)
                        WHEN rr.status = 'ambiguous_match'
                            THEN COALESCE(rr.payment_amount, rr.invoice_amount, 0)
                        ELSE 0
                    END
                ), 0)::numeric AS value
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2
           AND rr.currency = $3 AND rr.status <> 'matched'
           AND r.organization_id = $4
         GROUP BY bucket
         ORDER BY bucket",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;

    let mut values: HashMap<NaiveDate, (Decimal, Decimal)> = HashMap::new();
    for (bucket, value) in matched_rows {
        values
            .entry(bucket)
            .or_insert((Decimal::ZERO, Decimal::ZERO))
            .0 = value;
    }
    for (bucket, value) in unmatched_rows {
        values
            .entry(bucket)
            .or_insert((Decimal::ZERO, Decimal::ZERO))
            .1 = value;
    }
    Ok(values
        .into_iter()
        .map(|(bucket, (matched, unmatched))| (bucket, matched, unmatched))
        .collect())
}
async fn fetch_exposure(
    state: &AppState,
    organization_id: Uuid,
    range: DateRange,
    currency: &str,
) -> Result<Vec<(String, Decimal)>, AppError> {
    let rows = sqlx::query_as::<_, (String, Decimal)>(
        "SELECT rr.status,
                COALESCE(SUM(
                    CASE
                        WHEN rr.status = 'amount_discrepancy'
                            THEN ABS(COALESCE(rr.variance, 0))
                        WHEN rr.status IN (
                            'missing_payment', 'duplicate_invoice',
                            'supplier_mismatch', 'currency_mismatch', 'date_discrepancy'
                        ) THEN COALESCE(rr.invoice_amount, 0)
                        WHEN rr.status IN ('unmatched_payment', 'duplicate_payment')
                            THEN COALESCE(rr.payment_amount, 0)
                        WHEN rr.status = 'ambiguous_match'
                            THEN COALESCE(rr.payment_amount, rr.invoice_amount, 0)
                        ELSE 0
                    END
                ), 0)::numeric AS amount
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2
           AND rr.currency = $3 AND rr.status <> 'matched'
           AND r.organization_id = $4
         GROUP BY rr.status",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(currency)
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(rows)
}

fn resolve_range(from: Option<NaiveDate>, to: Option<NaiveDate>) -> Result<DateRange, AppError> {
    let to = to.unwrap_or_else(|| Utc::now().date_naive());
    let from = from.unwrap_or_else(|| to - Duration::days(DEFAULT_RANGE_DAYS));
    if from > to {
        return Err(AppError::InvalidRequest(
            "from must be earlier than or equal to to.".to_string(),
        ));
    }
    if (to - from).num_days() > MAX_RANGE_DAYS {
        return Err(AppError::InvalidRequest(format!(
            "The analytics range must be {MAX_RANGE_DAYS} days or fewer."
        )));
    }
    Ok(DateRange {
        from,
        to,
        from_at: day_start(from),
        to_exclusive_at: day_start(to + Duration::days(1)),
    })
}

fn resolve_currency(value: Option<&str>) -> Result<String, AppError> {
    let currency = value.unwrap_or("MYR").trim().to_uppercase();
    if !is_supported_currency(&currency) {
        return Err(AppError::InvalidRequest(format!(
            "currency must be one of {}.",
            SUPPORTED_CURRENCIES.join(", ")
        )));
    }
    Ok(currency)
}

fn day_start(date: NaiveDate) -> DateTime<Utc> {
    date.and_time(NaiveTime::MIN).and_utc()
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FindingsQuery {
    pub status: Option<String>,
    pub group: Option<String>,
    pub currency: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FindingItem {
    pub reconciliation_id: uuid::Uuid,
    pub created_at: DateTime<Utc>,
    pub status: String,
    pub currency: String,
    pub invoice_number: Option<String>,
    pub payment_reference: Option<String>,
    pub supplier_name: Option<String>,
    pub invoice_amount: Option<String>,
    pub payment_amount: Option<String>,
    pub variance: Option<String>,
    pub explanation: String,
    pub review_required: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FindingsResponse {
    pub items: Vec<FindingItem>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
    pub from: String,
    pub to: String,
    pub currency: String,
}

#[derive(Debug, FromRow)]
struct FindingRow {
    reconciliation_id: uuid::Uuid,
    created_at: DateTime<Utc>,
    status: String,
    currency: String,
    invoice_number: Option<String>,
    payment_reference: Option<String>,
    supplier_name: Option<String>,
    invoice_amount: Option<Decimal>,
    payment_amount: Option<Decimal>,
    variance: Option<Decimal>,
    explanation: String,
    review_required: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/findings",
    tag = "analytics",
    params(FindingsQuery),
    responses((status = 200, body = FindingsResponse))
)]
pub async fn list_findings(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<FindingsQuery>,
) -> Result<Json<FindingsResponse>, AppError> {
    org.require("analytics.read")?;
    let range = resolve_range(query.from, query.to)?;
    let currency = resolve_currency(query.currency.as_deref())?;
    let status = query
        .status
        .as_deref()
        .map(|value| {
            value
                .parse::<reconciliation_core::model::ReconciliationStatus>()
                .map(|status| status.as_str().to_string())
                .map_err(|_| AppError::InvalidRequest(format!("Unknown status '{value}'.")))
        })
        .transpose()?;
    let group = match query.group.as_deref() {
        None => None,
        Some("matched") => Some("matched"),
        Some("exception") => Some("exception"),
        Some(other) => {
            return Err(AppError::InvalidRequest(format!(
                "group must be 'matched' or 'exception', not '{other}'."
            )))
        }
    };
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = query.offset.unwrap_or(0).max(0);

    let total = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*)::bigint
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2 AND rr.currency = $3
           AND ($4::text IS NULL OR rr.status = $4)
           AND ($5::text IS NULL
                OR ($5 = 'matched' AND rr.status = 'matched')
                OR ($5 = 'exception' AND rr.status <> 'matched'))
           AND r.organization_id = $6",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(&currency)
    .bind(status.as_deref())
    .bind(group)
    .bind(org.organization_id)
    .fetch_one(&state.pool)
    .await?;

    let rows = sqlx::query_as::<_, FindingRow>(
        "SELECT rr.reconciliation_id, r.created_at, rr.status, rr.currency,
                rr.invoice_number, rr.payment_reference, rr.supplier_name,
                rr.invoice_amount, rr.payment_amount, rr.variance,
                rr.explanation, rr.review_required
         FROM reconciliation_results rr
         JOIN reconciliations r ON r.id = rr.reconciliation_id
         WHERE r.created_at >= $1 AND r.created_at < $2 AND rr.currency = $3
           AND ($4::text IS NULL OR rr.status = $4)
           AND ($5::text IS NULL
                OR ($5 = 'matched' AND rr.status = 'matched')
                OR ($5 = 'exception' AND rr.status <> 'matched'))
           AND r.organization_id = $8
         ORDER BY r.created_at DESC, rr.reconciliation_id, rr.result_order
         LIMIT $6 OFFSET $7",
    )
    .bind(range.from_at)
    .bind(range.to_exclusive_at)
    .bind(&currency)
    .bind(status.as_deref())
    .bind(group)
    .bind(limit)
    .bind(offset)
    .bind(org.organization_id)
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|row| FindingItem {
            reconciliation_id: row.reconciliation_id,
            created_at: row.created_at,
            status: row.status,
            currency: row.currency,
            invoice_number: row.invoice_number,
            payment_reference: row.payment_reference,
            supplier_name: row.supplier_name,
            invoice_amount: row.invoice_amount.map(money),
            payment_amount: row.payment_amount.map(money),
            variance: row.variance.map(money),
            explanation: row.explanation,
            review_required: row.review_required,
        })
        .collect();

    Ok(Json(FindingsResponse {
        items,
        total,
        limit,
        offset,
        from: range.from.to_string(),
        to: range.to.to_string(),
        currency,
    }))
}
