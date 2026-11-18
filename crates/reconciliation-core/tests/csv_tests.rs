use std::io::Cursor;
use std::str::FromStr;

use reconciliation_core::csv_import::{
    parse_invoices_csv, parse_payments_csv, ColumnMapping, CsvImportOptions,
};
use reconciliation_core::CoreError;
use rust_decimal::Decimal;

fn d(value: &str) -> Decimal {
    Decimal::from_str(value).expect("valid decimal literal")
}

fn options() -> CsvImportOptions {
    CsvImportOptions::default()
}

#[test]
fn parses_canonical_invoice_csv_and_normalises_values() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,due_date,amount,currency,purchase_order\n",
        "INV-001,  Acme   Ltd ,2026-01-01,2026-01-31,\"1,200.00\",gbp,PO-1\n"
    );

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.errors.len(), 0);
    assert_eq!(result.records.len(), 1);
    let record = &result.records[0];
    assert_eq!(record.invoice_number, "INV-001");
    assert_eq!(record.supplier_name, "Acme Ltd");
    assert_eq!(record.invoice_date.to_string(), "2026-01-01");
    assert_eq!(
        record.due_date.map(|d| d.to_string()),
        Some("2026-01-31".into())
    );
    assert_eq!(record.amount, d("1200.00"));
    assert_eq!(record.currency, "GBP");
    assert_eq!(record.purchase_order.as_deref(), Some("PO-1"));
    assert_eq!(record.source_row, 2);
}

#[test]
fn supports_custom_column_mapping_and_day_first_dates() {
    let csv = concat!(
        "Vendor,Invoice No,Date,Total,CCY,PO\n",
        "Acme Ltd,INV-009,03/01/2026,99.50,GBP,PO-9\n"
    );
    let mapping = ColumnMapping {
        invoice_number: Some("Invoice No".into()),
        supplier_name: Some("Vendor".into()),
        invoice_date: Some("Date".into()),
        amount: Some("Total".into()),
        currency: Some("CCY".into()),
        purchase_order: Some("PO".into()),
        ..ColumnMapping::default()
    };
    let options = CsvImportOptions {
        mapping,
        ..CsvImportOptions::default()
    };

    let result = parse_invoices_csv(Cursor::new(csv), &options).expect("csv parses");

    assert_eq!(result.errors.len(), 0);
    let record = &result.records[0];
    assert_eq!(record.invoice_date.to_string(), "2026-01-03");
    assert_eq!(record.amount, d("99.50"));
}

#[test]
fn supports_explicit_date_format() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme Ltd,01.02.2026,10.00,GBP\n"
    );
    let options = CsvImportOptions {
        date_format: Some("%d.%m.%Y".into()),
        ..CsvImportOptions::default()
    };

    let result = parse_invoices_csv(Cursor::new(csv), &options).expect("csv parses");

    assert_eq!(result.errors.len(), 0);
    assert_eq!(result.records[0].invoice_date.to_string(), "2026-02-01");
}

#[test]
fn collects_row_errors_without_panicking() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,,31/02/2026,abc,GBP\n",
        "INV-002,Acme Ltd,2026-01-02,-5.00,GBP\n",
        "INV-003,Acme Ltd,2026-01-03,1.234,GBP\n"
    );

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.records.len(), 0);
    assert!(result.errors.len() >= 5, "errors: {:?}", result.errors);
    assert!(result
        .errors
        .iter()
        .any(|e| e.field.as_deref() == Some("supplier_name")));
    assert!(result
        .errors
        .iter()
        .any(|e| e.field.as_deref() == Some("invoice_date")));
    assert!(result
        .errors
        .iter()
        .any(|e| e.field.as_deref() == Some("amount")));
    assert_eq!(result.total_rows, 3);
}

#[test]
fn rejects_csv_without_required_headers() {
    let csv = "invoice_number,supplier_name\nINV-001,Acme Ltd\n";

    let error = parse_invoices_csv(Cursor::new(csv), &options()).expect_err("mapping must fail");

    match error {
        CoreError::InvalidMapping(message) => assert!(message.contains("invoice_date")),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn rejects_conflicting_column_mapping() {
    let csv = "A,B\n1,2\n";
    let mapping = ColumnMapping {
        invoice_number: Some("A".into()),
        supplier_name: Some("A".into()),
        invoice_date: Some("B".into()),
        amount: Some("B".into()),
        currency: Some("B".into()),
        ..ColumnMapping::default()
    };
    let options = CsvImportOptions {
        mapping,
        ..CsvImportOptions::default()
    };

    let error = parse_invoices_csv(Cursor::new(csv), &options).expect_err("mapping must fail");
    assert!(matches!(error, CoreError::InvalidMapping(_)));
}

#[test]
fn enforces_row_limit() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme Ltd,2026-01-01,10.00,GBP\n",
        "INV-002,Acme Ltd,2026-01-01,10.00,GBP\n"
    );
    let options = CsvImportOptions {
        max_rows: 1,
        ..CsvImportOptions::default()
    };

    let error = parse_invoices_csv(Cursor::new(csv), &options).expect_err("row limit must fail");
    match error {
        CoreError::TooManyRows { limit } => assert_eq!(limit, 1),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn parses_payments_with_optional_references() {
    let csv = concat!(
        "payment_reference,supplier_name,payment_date,amount,currency,invoice_reference\n",
        "PAY-001,Acme Ltd,2026-01-03,1200.00,GBP,INV-001\n",
        ",Beta Ltd,2026-01-04,50.00,GBP,\n"
    );

    let result = parse_payments_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.errors.len(), 0);
    assert_eq!(result.records.len(), 2);
    assert_eq!(
        result.records[0].invoice_reference.as_deref(),
        Some("INV-001")
    );
    assert_eq!(result.records[1].payment_reference, None);
    assert_eq!(result.records[1].invoice_reference, None);
}

#[test]
fn rejects_invalid_currency() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme Ltd,2026-01-01,10.00,POUNDS\n"
    );

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.records.len(), 0);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].field.as_deref(), Some("currency"));
}

#[test]
fn rejects_currency_codes_outside_the_supported_set() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme Ltd,2026-01-01,10.00,ABC\n"
    );

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.records.len(), 0);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].field.as_deref(), Some("currency"));
}

#[test]
fn rejects_ambiguous_comma_and_space_amounts() {
    for amount in ["1,50", "1 200,50", "1,2,3", "12,34"] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,\"{amount}\",MYR\n"
        );
        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");
        assert_eq!(result.records.len(), 0, "amount {amount} must not parse");
        assert_eq!(result.errors.len(), 1, "amount {amount} error");
        assert_eq!(result.errors[0].field.as_deref(), Some("amount"));
    }
}

#[test]
fn accepts_valid_thousands_grouping() {
    for (input, expected) in [
        ("1,234.56", "1234.56"),
        ("1,234", "1234"),
        ("999,999.99", "999999.99"),
    ] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,\"{input}\",MYR\n"
        );
        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");
        assert_eq!(
            result.errors,
            Vec::<reconciliation_core::csv_import::CsvRowError>::new()
        );
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0].amount, d(expected));
    }
}

#[test]
fn enforces_the_database_amount_ceiling() {
    let max = "9999999999999999.99";
    let above = "10000000000000000.00";

    let accepted = parse_invoices_csv(
        Cursor::new(format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,{max},MYR\n"
        )),
        &options(),
    )
    .expect("csv parses");
    assert_eq!(accepted.errors.len(), 0);
    assert_eq!(accepted.records.len(), 1);

    let rejected = parse_invoices_csv(
        Cursor::new(format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,{above},MYR\n"
        )),
        &options(),
    )
    .expect("csv parses");
    assert_eq!(rejected.records.len(), 0);
    assert_eq!(rejected.errors[0].field.as_deref(), Some("amount"));
}

#[test]
fn rejects_nul_text_values() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme\u{0000}Ltd,2026-01-01,10.00,MYR\n"
    );

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.records.len(), 0);
    assert_eq!(result.errors.len(), 1);
    assert_eq!(result.errors[0].field.as_deref(), Some("supplier_name"));
}

#[test]
fn rejects_conflicts_between_required_and_optional_mappings() {
    let csv = concat!(
        "Vendor,Date,Amount,CCY\n",
        "Acme Ltd,2026-01-01,10.00,MYR\n"
    );
    let mapping = ColumnMapping {
        invoice_number: Some("Vendor".into()),
        supplier_name: Some("Vendor".into()),
        invoice_date: Some("Date".into()),
        amount: Some("Amount".into()),
        currency: Some("CCY".into()),
        ..ColumnMapping::default()
    };
    let options = CsvImportOptions {
        mapping,
        ..CsvImportOptions::default()
    };

    let error = parse_invoices_csv(Cursor::new(csv), &options).expect_err("mapping must fail");
    assert!(matches!(error, CoreError::InvalidMapping(_)));
}

#[test]
fn rejects_conflicts_between_invoice_optional_mappings() {
    let csv = concat!(
        "Invoice,Vendor,Date,Amount,CCY\n",
        "INV-1,Acme Ltd,2026-01-01,10.00,MYR\n"
    );
    let mapping = ColumnMapping {
        invoice_number: Some("Invoice".into()),
        supplier_name: Some("Vendor".into()),
        invoice_date: Some("Date".into()),
        amount: Some("Amount".into()),
        due_date: Some("Amount".into()),
        currency: Some("CCY".into()),
        ..ColumnMapping::default()
    };
    let options = CsvImportOptions {
        mapping,
        ..CsvImportOptions::default()
    };

    let error = parse_invoices_csv(Cursor::new(csv), &options).expect_err("mapping must fail");
    assert!(matches!(error, CoreError::InvalidMapping(_)));
}

#[test]
fn rejects_conflicts_between_optional_mappings() {
    let csv = concat!(
        "Vendor,Date,Amount,CCY\n",
        "Acme Ltd,2026-01-01,10.00,MYR\n"
    );
    let mapping = ColumnMapping {
        supplier_name: Some("Vendor".into()),
        payment_reference: Some("Vendor".into()),
        payment_date: Some("Date".into()),
        amount: Some("Amount".into()),
        currency: Some("CCY".into()),
        ..ColumnMapping::default()
    };
    let options = CsvImportOptions {
        mapping,
        ..CsvImportOptions::default()
    };

    let error = parse_payments_csv(Cursor::new(csv), &options).expect_err("mapping must fail");
    assert!(matches!(error, CoreError::InvalidMapping(_)));
}

#[test]
fn rejects_duplicate_normalized_headers() {
    let csv = "invoice_number,supplier_name,invoice_date,amount,currency,Amount\nINV-001,Acme Ltd,2026-01-01,10.00,MYR,11.00\n";

    let error = parse_invoices_csv(Cursor::new(csv), &options()).expect_err("headers must fail");
    assert!(matches!(error, CoreError::InvalidMapping(_)));
}

#[test]
fn rejects_invoice_numbers_that_normalise_to_empty() {
    for number in ["#", "###", " # ", "\"   \""] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\n{number},Acme Ltd,2026-01-01,10.00,GBP\n"
        );

        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

        assert_eq!(result.records.len(), 0, "invoice number {number:?}");
        assert!(
            result
                .errors
                .iter()
                .any(|error| error.field.as_deref() == Some("invoice_number")),
            "invoice number {number:?} should be rejected: {:?}",
            result.errors
        );
    }
}

#[test]
fn blank_payment_invoice_references_are_imported_as_absent() {
    for reference in ["#", "###", " # "] {
        let csv = format!(
            "payment_reference,supplier_name,payment_date,amount,currency,invoice_reference\nPAY-001,Acme Ltd,2026-01-02,10.00,GBP,{reference}\n"
        );

        let result = parse_payments_csv(Cursor::new(csv), &options()).expect("csv parses");

        assert_eq!(result.errors.len(), 0);
        assert_eq!(result.records.len(), 1);
        assert_eq!(
            result.records[0].invoice_reference, None,
            "reference {reference:?} should be treated as absent"
        );
    }
}

#[test]
fn rejects_two_digit_and_truncated_years_in_default_formats() {
    for date in ["03/01/26", "26/01/01", "26-01-01", "31/12/99", "03/01/202"] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,{date},10.00,GBP\n"
        );

        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

        assert_eq!(result.records.len(), 0, "date {date:?} must not parse");
        assert_eq!(
            result.errors.len(),
            1,
            "date {date:?} should produce one error: {:?}",
            result.errors
        );
        assert_eq!(result.errors[0].field.as_deref(), Some("invoice_date"));
    }
}

#[test]
fn accepts_four_digit_years_in_default_formats() {
    for (date, expected) in [
        ("2026-01-01", "2026-01-01"),
        ("03/01/2026", "2026-01-03"),
        ("31-12-2026", "2026-12-31"),
        ("2026/01/01", "2026-01-01"),
        ("31.12.2026", "2026-12-31"),
    ] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,{date},10.00,GBP\n"
        );

        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

        assert_eq!(result.errors, Vec::new(), "date {date:?}");
        assert_eq!(result.records.len(), 1, "date {date:?}");
        assert_eq!(result.records[0].invoice_date.to_string(), expected);
    }
}

#[test]
fn skips_whitespace_only_invoice_lines_without_counting_them() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme Ltd,2026-01-01,10.00,GBP\n",
        "   \n",
        " \t \n",
        "INV-002,Acme Ltd,2026-01-02,20.00,GBP\n",
        "    \n"
    );

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.errors, Vec::new());
    assert_eq!(result.total_rows, 2);
    assert_eq!(result.records.len(), 2);
    assert_eq!(result.records[0].source_row, 2);
    assert_eq!(result.records[1].source_row, 5);
}

#[test]
fn skips_whitespace_only_payment_lines_without_counting_them() {
    let csv = concat!(
        "payment_reference,supplier_name,payment_date,amount,currency,invoice_reference\n",
        "PAY-001,Acme Ltd,2026-01-03,1200.00,GBP,INV-001\n",
        "   \n",
        "PAY-002,Beta Ltd,2026-01-04,50.00,GBP,INV-002\n",
        "\t\n"
    );

    let result = parse_payments_csv(Cursor::new(csv), &options()).expect("csv parses");

    assert_eq!(result.errors, Vec::new());
    assert_eq!(result.total_rows, 2);
    assert_eq!(result.records.len(), 2);
    assert_eq!(result.records[0].source_row, 2);
    assert_eq!(result.records[1].source_row, 4);
}

#[test]
fn allows_ten_thousand_data_rows_with_trailing_whitespace() {
    let mut csv = String::from("invoice_number,supplier_name,invoice_date,amount,currency\n");
    for index in 0..10_000 {
        csv.push_str(&format!("INV-{index},Acme Ltd,2026-01-01,10.00,MYR\n"));
    }
    csv.push_str("   \n\t\n   \n");

    let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv must parse");

    assert_eq!(result.errors, Vec::new());
    assert_eq!(result.total_rows, 10_000);
    assert_eq!(result.records.len(), 10_000);
}

#[test]
fn whitespace_only_lines_do_not_consume_the_configured_row_limit() {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-001,Acme Ltd,2026-01-01,10.00,GBP\n",
        "   \n",
        "   \n"
    );
    let options = CsvImportOptions {
        max_rows: 1,
        ..CsvImportOptions::default()
    };

    let result = parse_invoices_csv(Cursor::new(csv), &options).expect("csv must parse");

    assert_eq!(result.errors, Vec::new());
    assert_eq!(result.total_rows, 1);
    assert_eq!(result.records.len(), 1);
}

#[test]
fn rejects_leading_zero_thousands_groups() {
    for amount in ["0,123", "0,001", "00,001"] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,\"{amount}\",MYR\n"
        );

        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

        assert_eq!(result.records.len(), 0, "amount {amount:?} must not parse");
        assert_eq!(
            result.errors.len(),
            1,
            "amount {amount:?} should produce one error: {:?}",
            result.errors
        );
        assert_eq!(result.errors[0].field.as_deref(), Some("amount"));
    }
}

#[test]
fn accepts_thousands_groups_with_nonzero_leading_digits() {
    for (input, expected) in [
        ("1,234", "1234"),
        ("1,234.56", "1234.56"),
        ("12,345", "12345"),
        ("100,000.00", "100000.00"),
    ] {
        let csv = format!(
            "invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,\"{input}\",MYR\n"
        );

        let result = parse_invoices_csv(Cursor::new(csv), &options()).expect("csv parses");

        assert_eq!(result.errors, Vec::new(), "amount {input:?}");
        assert_eq!(result.records.len(), 1, "amount {input:?}");
        assert_eq!(result.records[0].amount, d(expected));
    }
}

#[test]
fn applies_a_hard_row_cap_even_when_options_allow_more() {
    let mut csv = String::from("invoice_number,supplier_name,invoice_date,amount,currency\n");
    for index in 0..10_001 {
        csv.push_str(&format!("INV-{index},Acme Ltd,2026-01-01,10.00,MYR\n"));
    }
    let options = CsvImportOptions {
        max_rows: 20_000,
        ..CsvImportOptions::default()
    };

    let error = parse_invoices_csv(Cursor::new(csv), &options).expect_err("hard cap must fail");
    match error {
        CoreError::TooManyRows { limit } => assert_eq!(limit, 10_000),
        other => panic!("unexpected error: {other:?}"),
    }
}
