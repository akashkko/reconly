use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use reconciliation_core::model::{
    InvoiceRecord, MatchCriteria, PaymentRecord, ReconciliationConfig, ReconciliationResult,
    ReconciliationStatus, ReconciliationSummary,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

pub fn money(value: Decimal) -> String {
    format!("{:.2}", value.normalize())
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportResponse {
    pub id: Uuid,
    pub kind: String,
    pub original_filename: String,
    pub row_count: i32,
    pub successful_rows: i32,
    pub failed_rows: i32,
    pub status: String,
    pub file_hash: Option<String>,
    pub source_format: String,
    pub extraction_method: Option<String>,
    pub source_page_count: Option<i32>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateReconciliationRequest {
    pub invoice_import_id: Uuid,
    pub payment_import_id: Uuid,
    #[serde(default)]
    pub date_window_days: Option<u32>,
    #[serde(default)]
    pub amount_tolerance: Option<String>,
    #[serde(default)]
    pub period_label: Option<String>,
    #[serde(default)]
    pub period_start: Option<NaiveDate>,
    #[serde(default)]
    pub period_end: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ConfigDto {
    pub date_window_days: u32,
    pub amount_tolerance: String,
}

impl From<&ReconciliationConfig> for ConfigDto {
    fn from(config: &ReconciliationConfig) -> Self {
        Self {
            date_window_days: config.date_window_days,
            amount_tolerance: money(config.amount_tolerance),
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SummaryDto {
    pub invoices_total: usize,
    pub payments_total: usize,
    pub matched: usize,
    pub amount_discrepancies: usize,
    pub date_discrepancies: usize,
    pub supplier_mismatches: usize,
    pub currency_mismatches: usize,
    pub duplicate_payments: usize,
    pub duplicate_invoices: usize,
    pub missing_payments: usize,
    pub unmatched_payments: usize,
    pub ambiguous_matches: usize,
    pub review_required: usize,
    pub matched_by_currency: BTreeMap<String, String>,
    pub variance_by_currency: BTreeMap<String, String>,
}

impl From<&ReconciliationSummary> for SummaryDto {
    fn from(summary: &ReconciliationSummary) -> Self {
        Self {
            invoices_total: summary.invoices_total,
            payments_total: summary.payments_total,
            matched: summary.matched,
            amount_discrepancies: summary.amount_discrepancies,
            date_discrepancies: summary.date_discrepancies,
            supplier_mismatches: summary.supplier_mismatches,
            currency_mismatches: summary.currency_mismatches,
            duplicate_payments: summary.duplicate_payments,
            duplicate_invoices: summary.duplicate_invoices,
            missing_payments: summary.missing_payments,
            unmatched_payments: summary.unmatched_payments,
            ambiguous_matches: summary.ambiguous_matches,
            review_required: summary.review_required,
            matched_by_currency: summary
                .matched_by_currency
                .iter()
                .map(|(currency, amount)| (currency.clone(), money(*amount)))
                .collect(),
            variance_by_currency: summary
                .variance_by_currency
                .iter()
                .map(|(currency, amount)| (currency.clone(), money(*amount)))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct InvoiceDto {
    pub invoice_number: String,
    pub supplier_name: String,
    pub invoice_date: String,
    pub due_date: Option<String>,
    pub amount: String,
    pub currency: String,
    pub purchase_order: Option<String>,
    pub source_row: usize,
}

impl From<&InvoiceRecord> for InvoiceDto {
    fn from(invoice: &InvoiceRecord) -> Self {
        Self {
            invoice_number: invoice.invoice_number.clone(),
            supplier_name: invoice.supplier_name.clone(),
            invoice_date: invoice.invoice_date.to_string(),
            due_date: invoice.due_date.map(|date| date.to_string()),
            amount: money(invoice.amount),
            currency: invoice.currency.clone(),
            purchase_order: invoice.purchase_order.clone(),
            source_row: invoice.source_row,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PaymentDto {
    pub payment_reference: Option<String>,
    pub supplier_name: String,
    pub payment_date: String,
    pub amount: String,
    pub currency: String,
    pub invoice_reference: Option<String>,
    pub source_row: usize,
}

impl From<&PaymentRecord> for PaymentDto {
    fn from(payment: &PaymentRecord) -> Self {
        Self {
            payment_reference: payment.payment_reference.clone(),
            supplier_name: payment.supplier_name.clone(),
            payment_date: payment.payment_date.to_string(),
            amount: money(payment.amount),
            currency: payment.currency.clone(),
            invoice_reference: payment.invoice_reference.clone(),
            source_row: payment.source_row,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MatchCriteriaDto {
    pub invoice_reference_matched: bool,
    pub supplier_matched: bool,
    pub amount_matched: bool,
    pub currency_matched: bool,
    pub date_within_window: bool,
    pub date_difference_days: Option<i64>,
    pub amount_variance: Option<String>,
    pub possible_match_count: usize,
}

impl From<&MatchCriteria> for MatchCriteriaDto {
    fn from(criteria: &MatchCriteria) -> Self {
        Self {
            invoice_reference_matched: criteria.invoice_reference_matched,
            supplier_matched: criteria.supplier_matched,
            amount_matched: criteria.amount_matched,
            currency_matched: criteria.currency_matched,
            date_within_window: criteria.date_within_window,
            date_difference_days: criteria.date_difference_days,
            amount_variance: criteria.amount_variance.map(money),
            possible_match_count: criteria.possible_match_count,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ResultDto {
    pub status: String,
    pub invoice: Option<InvoiceDto>,
    pub payment: Option<PaymentDto>,
    pub criteria: MatchCriteriaDto,
    pub explanation: String,
    pub review_required: bool,
    pub exception_id: Option<Uuid>,
    pub exception_status: Option<String>,
}

impl From<&ReconciliationResult> for ResultDto {
    fn from(result: &ReconciliationResult) -> Self {
        Self {
            status: result.status.as_str().to_string(),
            invoice: result.invoice.as_ref().map(InvoiceDto::from),
            payment: result.payment.as_ref().map(PaymentDto::from),
            criteria: MatchCriteriaDto::from(&result.criteria),
            explanation: result.explanation.clone(),
            review_required: result.review_required,
            exception_id: None,
            exception_status: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReconciliationDetailDto {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub config: ConfigDto,
    pub period_label: Option<String>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub summary: SummaryDto,
    pub results: Vec<ResultDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReconciliationListItemDto {
    pub id: Uuid,
    pub created_at: DateTime<Utc>,
    pub invoice_import_id: Uuid,
    pub payment_import_id: Uuid,
    pub config: ConfigDto,
    pub period_label: Option<String>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub overall_status: String,
    pub summary: SummaryDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ReconciliationListDto {
    pub items: Vec<ReconciliationListItemDto>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

pub fn status_from_str(value: &str) -> Result<ReconciliationStatus, String> {
    value.parse()
}
