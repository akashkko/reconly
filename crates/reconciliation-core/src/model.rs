use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Currencies supported by the MVP. Currencies are never converted.
pub const SUPPORTED_CURRENCIES: [&str; 5] = ["MYR", "USD", "EUR", "INR", "GBP"];

pub const ALL_STATUSES: [ReconciliationStatus; 10] = [
    ReconciliationStatus::Matched,
    ReconciliationStatus::AmountDiscrepancy,
    ReconciliationStatus::DateDiscrepancy,
    ReconciliationStatus::SupplierMismatch,
    ReconciliationStatus::CurrencyMismatch,
    ReconciliationStatus::DuplicatePayment,
    ReconciliationStatus::DuplicateInvoice,
    ReconciliationStatus::MissingPayment,
    ReconciliationStatus::UnmatchedPayment,
    ReconciliationStatus::AmbiguousMatch,
];

/// Largest value representable by the database's `NUMERIC(18,2)` columns.
pub fn max_amount() -> Decimal {
    Decimal::new(999_999_999_999_999_999, 2)
}

pub fn is_supported_currency(value: &str) -> bool {
    SUPPORTED_CURRENCIES.contains(&value)
}

/// A validated invoice row imported from a CSV file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoiceRecord {
    pub invoice_number: String,
    pub supplier_name: String,
    pub invoice_date: NaiveDate,
    pub due_date: Option<NaiveDate>,
    pub amount: Decimal,
    pub currency: String,
    pub purchase_order: Option<String>,
    /// 1-based row number in the original CSV, including the header row.
    pub source_row: usize,
}

/// A validated payment row imported from a CSV file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentRecord {
    /// Bank or internal payment reference. Optional because not every export
    /// includes one.
    pub payment_reference: Option<String>,
    pub supplier_name: String,
    pub payment_date: NaiveDate,
    pub amount: Decimal,
    pub currency: String,
    /// The supplier invoice number quoted on the payment. This is the primary
    /// matching key; payments without one are never auto-approved.
    pub invoice_reference: Option<String>,
    /// 1-based row number in the original CSV, including the header row.
    pub source_row: usize,
}

/// Configuration for a deterministic reconciliation run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationConfig {
    /// Maximum absolute difference, in days, between invoice and payment dates.
    pub date_window_days: u32,
    /// Maximum absolute amount difference considered a match.
    pub amount_tolerance: Decimal,
}

impl Default for ReconciliationConfig {
    fn default() -> Self {
        Self {
            date_window_days: 7,
            amount_tolerance: Decimal::ZERO,
        }
    }
}

/// Outcome of comparing an invoice and/or payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationStatus {
    Matched,
    AmountDiscrepancy,
    DateDiscrepancy,
    SupplierMismatch,
    CurrencyMismatch,
    DuplicatePayment,
    DuplicateInvoice,
    MissingPayment,
    UnmatchedPayment,
    AmbiguousMatch,
}

impl ReconciliationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::AmountDiscrepancy => "amount_discrepancy",
            Self::DateDiscrepancy => "date_discrepancy",
            Self::SupplierMismatch => "supplier_mismatch",
            Self::CurrencyMismatch => "currency_mismatch",
            Self::DuplicatePayment => "duplicate_payment",
            Self::DuplicateInvoice => "duplicate_invoice",
            Self::MissingPayment => "missing_payment",
            Self::UnmatchedPayment => "unmatched_payment",
            Self::AmbiguousMatch => "ambiguous_match",
        }
    }
}

impl FromStr for ReconciliationStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "matched" => Ok(Self::Matched),
            "amount_discrepancy" => Ok(Self::AmountDiscrepancy),
            "date_discrepancy" => Ok(Self::DateDiscrepancy),
            "supplier_mismatch" => Ok(Self::SupplierMismatch),
            "currency_mismatch" => Ok(Self::CurrencyMismatch),
            "duplicate_payment" => Ok(Self::DuplicatePayment),
            "duplicate_invoice" => Ok(Self::DuplicateInvoice),
            "missing_payment" => Ok(Self::MissingPayment),
            "unmatched_payment" => Ok(Self::UnmatchedPayment),
            "ambiguous_match" => Ok(Self::AmbiguousMatch),
            other => Err(format!("unknown reconciliation status '{other}'")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_strings_round_trip() {
        for status in [
            ReconciliationStatus::Matched,
            ReconciliationStatus::AmountDiscrepancy,
            ReconciliationStatus::DateDiscrepancy,
            ReconciliationStatus::SupplierMismatch,
            ReconciliationStatus::CurrencyMismatch,
            ReconciliationStatus::DuplicatePayment,
            ReconciliationStatus::DuplicateInvoice,
            ReconciliationStatus::MissingPayment,
            ReconciliationStatus::UnmatchedPayment,
            ReconciliationStatus::AmbiguousMatch,
        ] {
            assert_eq!(
                ReconciliationStatus::from_str(status.as_str()).unwrap(),
                status
            );
        }
    }
}

/// The evidence behind a result. Every result carries this so users and
/// reviewers can see exactly why a decision was made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchCriteria {
    pub invoice_reference_matched: bool,
    pub supplier_matched: bool,
    pub amount_matched: bool,
    pub currency_matched: bool,
    pub date_within_window: bool,
    pub date_difference_days: Option<i64>,
    pub amount_variance: Option<Decimal>,
    pub possible_match_count: usize,
}

/// A single explainable reconciliation finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationResult {
    pub status: ReconciliationStatus,
    pub invoice: Option<InvoiceRecord>,
    pub payment: Option<PaymentRecord>,
    pub criteria: MatchCriteria,
    pub explanation: String,
    pub review_required: bool,
}

/// Aggregate counts and monetary totals for a run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationSummary {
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
    /// Matched invoice value grouped by ISO currency. Amounts in different
    /// currencies are never summed together.
    pub matched_by_currency: BTreeMap<String, Decimal>,
    /// Absolute variance grouped by the invoice currency. Cross-currency
    /// variances are excluded because they are not meaningful without an FX
    /// rate.
    pub variance_by_currency: BTreeMap<String, Decimal>,
}

/// Full reconciliation output. It is deterministic for the same inputs and
/// configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationReport {
    pub results: Vec<ReconciliationResult>,
    pub summary: ReconciliationSummary,
}
