use chrono::{DateTime, NaiveDate, Utc};
use reconciliation_core::model::{
    InvoiceRecord, MatchCriteria, PaymentRecord, ReconciliationSummary,
};
use rust_decimal::Decimal;
use sqlx::types::Json;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow)]
pub struct ImportBatchRow {
    pub id: Uuid,
    pub kind: String,
    pub original_filename: String,
    pub row_count: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct InvoiceRow {
    pub source_row: i32,
    pub invoice_number: String,
    pub supplier_name: String,
    pub invoice_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub amount: Decimal,
    pub currency: String,
    pub purchase_order: Option<String>,
}

impl From<InvoiceRow> for InvoiceRecord {
    fn from(row: InvoiceRow) -> Self {
        Self {
            invoice_number: row.invoice_number,
            supplier_name: row.supplier_name,
            invoice_date: row.invoice_date,
            due_date: row.due_date,
            amount: row.amount,
            currency: row.currency,
            purchase_order: row.purchase_order,
            source_row: usize::try_from(row.source_row).unwrap_or_default(),
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct PaymentRow {
    pub source_row: i32,
    pub payment_reference: Option<String>,
    pub supplier_name: String,
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub currency: String,
    pub invoice_reference: Option<String>,
}

impl From<PaymentRow> for PaymentRecord {
    fn from(row: PaymentRow) -> Self {
        Self {
            payment_reference: row.payment_reference,
            supplier_name: row.supplier_name,
            payment_date: row.payment_date,
            amount: row.amount,
            currency: row.currency,
            invoice_reference: row.invoice_reference,
            source_row: usize::try_from(row.source_row).unwrap_or_default(),
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct ReconciliationRow {
    pub id: Uuid,
    pub invoice_import_id: Uuid,
    pub payment_import_id: Uuid,
    pub date_window_days: i32,
    pub amount_tolerance: Decimal,
    pub summary: Json<ReconciliationSummary>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ResultRow {
    pub result_order: i32,
    pub status: String,
    pub currency: String,
    pub criteria: Json<MatchCriteria>,
    pub explanation: String,
    pub review_required: bool,
    pub invoice: Option<Json<InvoiceRecord>>,
    pub payment: Option<Json<PaymentRecord>>,
}

pub async fn import_kind(pool: &PgPool, id: Uuid) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar::<_, String>("SELECT kind FROM import_batches WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn load_invoices(
    pool: &PgPool,
    import_id: Uuid,
) -> Result<Vec<InvoiceRecord>, sqlx::Error> {
    let rows = sqlx::query_as::<_, InvoiceRow>(
        "SELECT source_row, invoice_number, supplier_name, invoice_date, due_date, amount, currency, purchase_order
         FROM invoices
         WHERE import_id = $1
         ORDER BY source_row",
    )
    .bind(import_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(InvoiceRecord::from).collect())
}

pub async fn load_payments(
    pool: &PgPool,
    import_id: Uuid,
) -> Result<Vec<PaymentRecord>, sqlx::Error> {
    let rows = sqlx::query_as::<_, PaymentRow>(
        "SELECT source_row, payment_reference, supplier_name, payment_date, amount, currency, invoice_reference
         FROM payments
         WHERE import_id = $1
         ORDER BY source_row",
    )
    .bind(import_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(PaymentRecord::from).collect())
}

pub async fn list_reconciliations(
    pool: &PgPool,
    limit: i64,
) -> Result<Vec<ReconciliationRow>, sqlx::Error> {
    sqlx::query_as::<_, ReconciliationRow>(
        "SELECT id, invoice_import_id, payment_import_id, date_window_days, amount_tolerance, summary, created_at
         FROM reconciliations
         ORDER BY created_at DESC
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn load_reconciliation(
    pool: &PgPool,
    id: Uuid,
) -> Result<Option<(ReconciliationRow, Vec<ResultRow>)>, sqlx::Error> {
    let Some(reconciliation) = sqlx::query_as::<_, ReconciliationRow>(
        "SELECT id, invoice_import_id, payment_import_id, date_window_days, amount_tolerance, summary, created_at
         FROM reconciliations
         WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };

    let results = sqlx::query_as::<_, ResultRow>(
        "SELECT result_order, status, currency, criteria, explanation, review_required, invoice, payment
         FROM reconciliation_results
         WHERE reconciliation_id = $1
         ORDER BY result_order",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(Some((reconciliation, results)))
}
