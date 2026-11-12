use std::str::FromStr;

use chrono::NaiveDate;
use proptest::prelude::*;
use reconciliation_core::engine::reconcile;
use reconciliation_core::model::{
    max_amount, InvoiceRecord, PaymentRecord, ReconciliationConfig, ReconciliationReport,
    ReconciliationStatus,
};
use rust_decimal::Decimal;

fn d(value: &str) -> Decimal {
    Decimal::from_str(value).expect("valid decimal literal")
}

fn date(value: &str) -> NaiveDate {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").expect("valid date literal")
}

fn invoice(number: &str, supplier: &str, issued: &str, amount: &str) -> InvoiceRecord {
    InvoiceRecord {
        invoice_number: number.to_string(),
        supplier_name: supplier.to_string(),
        invoice_date: date(issued),
        due_date: None,
        amount: d(amount),
        currency: "GBP".to_string(),
        purchase_order: None,
        source_row: 2,
    }
}

fn payment(
    invoice_reference: Option<&str>,
    reference: Option<&str>,
    supplier: &str,
    paid_on: &str,
    amount: &str,
) -> PaymentRecord {
    PaymentRecord {
        payment_reference: reference.map(str::to_string),
        supplier_name: supplier.to_string(),
        payment_date: date(paid_on),
        amount: d(amount),
        currency: "GBP".to_string(),
        invoice_reference: invoice_reference.map(str::to_string),
        source_row: 2,
    }
}

fn default_config() -> ReconciliationConfig {
    ReconciliationConfig {
        date_window_days: 7,
        amount_tolerance: Decimal::ZERO,
    }
}

fn run(invoices: &[InvoiceRecord], payments: &[PaymentRecord]) -> ReconciliationReport {
    reconcile(invoices, payments, &default_config()).expect("reconciliation succeeds")
}

fn find(
    report: &ReconciliationReport,
    status: ReconciliationStatus,
) -> &reconciliation_core::model::ReconciliationResult {
    report
        .results
        .iter()
        .find(|result| result.status == status)
        .unwrap_or_else(|| panic!("expected a {status:?} result, got {:?}", report.results))
}

#[test]
fn exact_reference_supplier_amount_and_date_match() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Limited",
        "2026-01-03",
        "1200.00",
    )];

    let report = run(&invoices, &payments);

    assert_eq!(report.results.len(), 1);
    let result = &report.results[0];
    assert_eq!(result.status, ReconciliationStatus::Matched);
    assert!(!result.review_required);
    assert!(result.criteria.invoice_reference_matched);
    assert!(result.criteria.supplier_matched);
    assert!(result.criteria.amount_matched);
    assert!(result.criteria.currency_matched);
    assert!(result.criteria.date_within_window);
    assert_eq!(result.criteria.date_difference_days, Some(2));
    assert!(result.explanation.contains("INV-001"));
    assert_eq!(report.summary.matched, 1);
    assert_eq!(
        report.summary.matched_by_currency.get("GBP"),
        Some(&d("1200.00"))
    );
}

#[test]
fn amount_variance_is_flagged_as_discrepancy() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-02",
        "1210.00",
    )];

    let report = run(&invoices, &payments);
    let result = &report.results[0];

    assert_eq!(result.status, ReconciliationStatus::AmountDiscrepancy);
    assert!(result.review_required);
    assert!(!result.criteria.amount_matched);
    assert_eq!(result.criteria.amount_variance, Some(d("10.00")));
    assert!(result.explanation.contains("10.00"));
    assert_eq!(report.summary.amount_discrepancies, 1);
    assert_eq!(
        report.summary.variance_by_currency.get("GBP"),
        Some(&d("10.00"))
    );
}

#[test]
fn payment_outside_date_window_is_flagged() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-20",
        "1200.00",
    )];

    let report = run(&invoices, &payments);
    let result = &report.results[0];

    assert_eq!(result.status, ReconciliationStatus::DateDiscrepancy);
    assert!(result.review_required);
    assert!(result.criteria.amount_matched);
    assert!(!result.criteria.date_within_window);
    assert_eq!(result.criteria.date_difference_days, Some(19));
    assert_eq!(report.summary.date_discrepancies, 1);
}

#[test]
fn supplier_mismatch_is_not_auto_approved() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Other Supplier Ltd",
        "2026-01-02",
        "1200.00",
    )];

    let report = run(&invoices, &payments);
    let result = &report.results[0];

    assert_eq!(result.status, ReconciliationStatus::SupplierMismatch);
    assert!(result.review_required);
    assert!(!result.criteria.supplier_matched);
    assert_eq!(report.summary.supplier_mismatches, 1);
}

#[test]
fn currency_mismatch_is_flagged() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let mut pay = payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-02",
        "1200.00",
    );
    pay.currency = "USD".to_string();

    let report = run(&invoices, &[pay]);
    let result = &report.results[0];

    assert_eq!(result.status, ReconciliationStatus::CurrencyMismatch);
    assert!(result.review_required);
    assert!(!result.criteria.currency_matched);
    assert_eq!(report.summary.currency_mismatches, 1);
}

#[test]
fn unknown_invoice_reference_is_unmatched_payment() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![payment(
        Some("INV-999"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-02",
        "1200.00",
    )];

    let report = run(&invoices, &payments);

    let unmatched = find(&report, ReconciliationStatus::UnmatchedPayment);
    assert!(unmatched.review_required);
    assert!(unmatched.invoice.is_none());
    assert!(unmatched.explanation.contains("INV-999"));
    assert_eq!(report.summary.unmatched_payments, 1);
    assert_eq!(report.summary.missing_payments, 1);
}

#[test]
fn invoice_without_payment_is_reported_missing() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];

    let report = run(&invoices, &[]);

    let missing = &report.results[0];
    assert_eq!(missing.status, ReconciliationStatus::MissingPayment);
    assert!(missing.review_required);
    assert!(missing.payment.is_none());
    assert_eq!(report.summary.missing_payments, 1);
}

#[test]
fn identical_payments_are_flagged_as_duplicates() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![
        payment(
            Some("INV-001"),
            Some("PAY-001"),
            "Acme Ltd",
            "2026-01-02",
            "1200.00",
        ),
        payment(
            Some("INV-001"),
            Some("PAY-001"),
            "Acme Ltd",
            "2026-01-02",
            "1200.00",
        ),
    ];

    let report = run(&invoices, &payments);

    assert_eq!(report.summary.duplicate_payments, 1);
    assert_eq!(report.summary.matched, 1);
    let duplicate = find(&report, ReconciliationStatus::DuplicatePayment);
    assert!(duplicate.review_required);
    assert!(duplicate.explanation.contains("PAY-001"));
}

#[test]
fn duplicate_invoice_numbers_are_flagged() {
    let mut second_invoice = invoice("INV-001", "Acme Ltd", "2026-01-05", "1200.00");
    second_invoice.source_row = 3;
    let invoices = vec![
        invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00"),
        second_invoice,
    ];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-03",
        "1200.00",
    )];

    let report = run(&invoices, &payments);

    assert_eq!(report.summary.duplicate_invoices, 1);
    assert_eq!(report.summary.matched, 1);
    let duplicate = find(&report, ReconciliationStatus::DuplicateInvoice);
    assert!(duplicate.review_required);
    assert_eq!(duplicate.invoice.as_ref().map(|i| i.source_row), Some(3));
}

#[test]
fn reference_less_payment_is_never_auto_matched() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];
    let payments = vec![payment(
        None,
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-03",
        "1200.00",
    )];

    let report = run(&invoices, &payments);

    assert_eq!(report.summary.matched, 0);
    let ambiguous = find(&report, ReconciliationStatus::AmbiguousMatch);
    assert!(ambiguous.review_required);
    assert!(!ambiguous.criteria.invoice_reference_matched);
    assert_eq!(ambiguous.criteria.possible_match_count, 1);
    assert!(ambiguous.explanation.contains("confirm"));
}

#[test]
fn multiple_reference_less_candidates_remain_ambiguous_and_missing() {
    let invoices = vec![
        invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00"),
        invoice("INV-002", "Acme Ltd", "2026-01-01", "1200.00"),
    ];
    let payments = vec![payment(
        None,
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-03",
        "1200.00",
    )];

    let report = run(&invoices, &payments);

    let ambiguous = find(&report, ReconciliationStatus::AmbiguousMatch);
    assert_eq!(ambiguous.criteria.possible_match_count, 2);
    assert!(ambiguous.invoice.is_none());
    assert_eq!(report.summary.ambiguous_matches, 1);
    assert_eq!(report.summary.missing_payments, 2);
}

#[test]
fn amount_within_tolerance_matches() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-02",
        "100.01",
    )];
    let config = ReconciliationConfig {
        date_window_days: 7,
        amount_tolerance: d("0.01"),
    };

    let report = reconcile(&invoices, &payments, &config).expect("reconciliation succeeds");
    assert_eq!(report.results[0].status, ReconciliationStatus::Matched);
    assert!(report.results[0].criteria.amount_matched);
}

#[test]
fn amount_above_tolerance_is_a_discrepancy() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Acme Ltd",
        "2026-01-02",
        "100.02",
    )];
    let config = ReconciliationConfig {
        date_window_days: 7,
        amount_tolerance: d("0.01"),
    };

    let report = reconcile(&invoices, &payments, &config).expect("reconciliation succeeds");
    assert_eq!(
        report.results[0].status,
        ReconciliationStatus::AmountDiscrepancy
    );
}

#[test]
fn decimal_arithmetic_is_exact() {
    let invoices = vec![
        invoice("INV-001", "Acme Ltd", "2026-01-01", "0.10"),
        invoice("INV-002", "Acme Ltd", "2026-01-01", "0.20"),
    ];
    let payments = vec![
        payment(
            Some("INV-001"),
            Some("PAY-001"),
            "Acme Ltd",
            "2026-01-02",
            "0.10",
        ),
        payment(
            Some("INV-002"),
            Some("PAY-002"),
            "Acme Ltd",
            "2026-01-02",
            "0.20",
        ),
    ];

    let report = run(&invoices, &payments);
    assert_eq!(
        report.summary.matched_by_currency.get("GBP"),
        Some(&d("0.30"))
    );
}

#[test]
fn matched_values_are_kept_separate_per_currency() {
    let mut myr_invoice = invoice("INV-MYR-1", "Acme Ltd", "2026-01-01", "1200.00");
    myr_invoice.currency = "MYR".to_string();
    let mut myr_payment = payment(
        Some("INV-MYR-1"),
        Some("PAY-MYR-1"),
        "Acme Ltd",
        "2026-01-03",
        "1200.00",
    );
    myr_payment.currency = "MYR".to_string();

    let mut usd_invoice = invoice("INV-USD-1", "Acme Ltd", "2026-01-01", "500.00");
    usd_invoice.currency = "USD".to_string();
    let mut usd_payment = payment(
        Some("INV-USD-1"),
        Some("PAY-USD-1"),
        "Acme Ltd",
        "2026-01-02",
        "500.00",
    );
    usd_payment.currency = "USD".to_string();

    let invoices = vec![myr_invoice, usd_invoice];
    let report = run(&invoices, &[myr_payment, usd_payment]);

    assert_eq!(report.summary.matched, 2);
    assert_eq!(
        report.summary.matched_by_currency.get("MYR"),
        Some(&d("1200.00"))
    );
    assert_eq!(
        report.summary.matched_by_currency.get("USD"),
        Some(&d("500.00"))
    );
    assert_eq!(report.summary.matched_by_currency.len(), 2);
}

#[test]
fn invalid_configuration_is_rejected() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "1200.00")];

    let negative_tolerance = ReconciliationConfig {
        date_window_days: 7,
        amount_tolerance: d("-0.01"),
    };
    assert!(reconcile(&invoices, &[], &negative_tolerance).is_err());

    let excessive_window = ReconciliationConfig {
        date_window_days: 400,
        amount_tolerance: Decimal::ZERO,
    };
    assert!(reconcile(&invoices, &[], &excessive_window).is_err());
}

fn status_total(report: &ReconciliationReport) -> usize {
    let s = &report.summary;
    s.matched
        + s.amount_discrepancies
        + s.date_discrepancies
        + s.supplier_mismatches
        + s.currency_mismatches
        + s.duplicate_payments
        + s.duplicate_invoices
        + s.missing_payments
        + s.unmatched_payments
        + s.ambiguous_matches
}

proptest! {
    #[test]
    fn date_window_boundary_is_deterministic(
        days_after in 0i64..30,
        amount_cents in 1i64..1_000_000,
    ) {
        let amount = Decimal::new(amount_cents, 2);
        let issued = date("2026-01-01");
        let paid = issued + chrono::Duration::days(days_after);
        let invoice = InvoiceRecord {
            invoice_number: "INV-001".into(),
            supplier_name: "Acme Ltd".into(),
            invoice_date: issued,
            due_date: None,
            amount,
            currency: "GBP".into(),
            purchase_order: None,
            source_row: 2,
        };
        let payment = PaymentRecord {
            payment_reference: Some("PAY-001".into()),
            supplier_name: "Acme Ltd".into(),
            payment_date: paid,
            amount,
            currency: "GBP".into(),
            invoice_reference: Some("INV-001".into()),
            source_row: 2,
        };

        let report = reconcile(&[invoice], &[payment], &default_config()).unwrap();
        let expected = if days_after <= 7 {
            ReconciliationStatus::Matched
        } else {
            ReconciliationStatus::DateDiscrepancy
        };
        prop_assert_eq!(&report.results[0].status, &expected);
        prop_assert_eq!(status_total(&report), report.results.len());
    }

    #[test]
    fn reference_less_payments_are_never_matched(
        amount_cents in 1i64..100_000,
        days_after in 0i64..20,
        supplier_matches in any::<bool>(),
    ) {
        let amount = Decimal::new(amount_cents, 2);
        let issued = date("2026-01-01");
        let invoice = InvoiceRecord {
            invoice_number: "INV-001".into(),
            supplier_name: "Acme Ltd".into(),
            invoice_date: issued,
            due_date: None,
            amount,
            currency: "GBP".into(),
            purchase_order: None,
            source_row: 2,
        };
        let payment = PaymentRecord {
            payment_reference: Some("PAY-001".into()),
            supplier_name: if supplier_matches { "Acme Ltd".into() } else { "Other Ltd".into() },
            payment_date: issued + chrono::Duration::days(days_after),
            amount,
            currency: "GBP".into(),
            invoice_reference: None,
            source_row: 2,
        };

        let report = reconcile(&[invoice], &[payment], &default_config()).unwrap();
        prop_assert_eq!(report.summary.matched, 0);
        prop_assert!(report.results.iter().all(|r| r.status != ReconciliationStatus::Matched));
        prop_assert!(report.results.iter().all(|r| !r.explanation.is_empty()));
        prop_assert_eq!(status_total(&report), report.results.len());
    }
}

#[test]
fn exact_reference_wins_over_earlier_reference_less_candidate() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00")];
    let payments = vec![
        payment(None, Some("PAY-001"), "Acme Ltd", "2026-01-02", "100.00"),
        payment(
            Some("INV-001"),
            Some("PAY-002"),
            "Acme Ltd",
            "2026-01-02",
            "100.00",
        ),
    ];

    let report = run(&invoices, &payments);

    assert_eq!(report.summary.matched, 1);
    assert_eq!(report.summary.ambiguous_matches, 0);
    assert_eq!(report.summary.unmatched_payments, 1);
    assert!(
        report
            .results
            .iter()
            .any(|result| result.status == ReconciliationStatus::Matched
                && result
                    .payment
                    .as_ref()
                    .and_then(|p| p.payment_reference.as_deref())
                    == Some("PAY-002")),
        "the exact-reference payment should win: {:?}",
        report.results
    );
}

#[test]
fn exact_reference_wins_after_an_earlier_supplier_mismatch() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00")];
    let payments = vec![
        payment(
            Some("INV-001"),
            Some("PAY-001"),
            "Other Ltd",
            "2026-01-02",
            "100.00",
        ),
        payment(
            Some("INV-001"),
            Some("PAY-002"),
            "Acme Ltd",
            "2026-01-02",
            "100.00",
        ),
    ];

    let report = run(&invoices, &payments);

    assert_eq!(report.summary.supplier_mismatches, 0);
    assert_eq!(report.summary.unmatched_payments, 1);
    assert_eq!(report.summary.matched, 1);
    assert_eq!(report.summary.missing_payments, 0);
    assert!(report
        .results
        .iter()
        .any(|result| result.status == ReconciliationStatus::Matched
            && result
                .payment
                .as_ref()
                .and_then(|p| p.payment_reference.as_deref())
                == Some("PAY-002")));
}

#[test]
fn supplier_mismatch_leaves_invoice_open_for_missing_payment_review() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00")];
    let payments = vec![payment(
        Some("INV-001"),
        Some("PAY-001"),
        "Other Ltd",
        "2026-01-02",
        "100.00",
    )];

    let report = run(&invoices, &payments);

    assert_eq!(report.summary.supplier_mismatches, 1);
    assert_eq!(report.summary.missing_payments, 1);
    assert_eq!(report.summary.matched, 0);
}

#[test]
fn a_second_exact_payment_reports_the_actual_consumption_reason() {
    let invoices = vec![invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00")];
    let payments = vec![
        payment(
            Some("INV-001"),
            Some("PAY-001"),
            "Acme Ltd",
            "2026-01-02",
            "100.00",
        ),
        payment(
            Some("INV-001"),
            Some("PAY-002"),
            "Acme Ltd",
            "2026-01-02",
            "101.00",
        ),
    ];

    let report = run(&invoices, &payments);
    let second = report
        .results
        .iter()
        .find(|result| {
            result
                .payment
                .as_ref()
                .and_then(|p| p.payment_reference.as_deref())
                == Some("PAY-002")
        })
        .expect("second payment result");

    assert_eq!(second.status, ReconciliationStatus::UnmatchedPayment);
    assert!(second.explanation.contains("already been matched"));
    assert!(!second.explanation.contains("or is a duplicate"));
}

#[test]
fn repeated_runs_are_byte_for_byte_deterministic() {
    let invoices = vec![
        invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00"),
        invoice("INV-002", "Beta Ltd", "2026-01-02", "200.00"),
    ];
    let payments = vec![
        payment(
            Some("INV-001"),
            Some("PAY-001"),
            "Acme Ltd",
            "2026-01-03",
            "100.00",
        ),
        payment(None, Some("PAY-002"), "Beta Ltd", "2026-01-03", "200.00"),
    ];

    let first = run(&invoices, &payments);
    let second = run(&invoices, &payments);
    assert_eq!(first, second);
}

#[test]
fn rejects_amounts_above_the_database_limit() {
    let mut huge = invoice("INV-001", "Acme Ltd", "2026-01-01", "100.00");
    huge.amount = max_amount() + d("0.01");

    let error = reconcile(&[huge], &[], &default_config()).expect_err("amount must be rejected");
    assert!(error.to_string().contains("maximum supported amount"));
}
