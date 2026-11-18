use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::NaiveDate;
use regex::Regex;
use rust_decimal::Decimal;

use super::types::{Confidence, PdfError, PdfExtraction, PdfImportRow, PdfKind};

const INVOICE_NUMBER_LABELS: &[&str] = &[
    "invoice number",
    "invoice no",
    "invoice num",
    "invoice id",
    "inv no",
    "document number",
    "bill number",
];
const INVOICE_DATE_LABELS: &[&str] = &[
    "invoice date",
    "issue date",
    "document date",
    "bill date",
    "date",
];
const SUPPLIER_LABELS: &[&str] = &[
    "supplier name",
    "supplier",
    "vendor name",
    "vendor",
    "bill from",
    "seller",
    "from",
];
const INVOICE_AMOUNT_LABELS: &[&str] = &[
    "invoice total",
    "total amount",
    "amount due",
    "grand total",
    "total",
];
const DUE_DATE_LABELS: &[&str] = &["due date", "payment due date", "date due", "due"];
const PO_LABELS: &[&str] = &[
    "purchase order",
    "purchase order number",
    "po number",
    "po no",
    "po",
];
const PAYMENT_REFERENCE_LABELS: &[&str] = &[
    "payment reference",
    "payment ref",
    "transaction reference",
    "transaction id",
    "transaction no",
    "reference",
];
const PAYMENT_DATE_LABELS: &[&str] = &["payment date", "paid on", "transaction date", "date"];
const PAYMENT_AMOUNT_LABELS: &[&str] = &[
    "payment amount",
    "amount paid",
    "total paid",
    "paid amount",
    "amount",
    "total",
];
const INVOICE_REFERENCE_LABELS: &[&str] = &[
    "invoice reference",
    "invoice no",
    "invoice number",
    "inv no",
];
const PAYEE_LABELS: &[&str] = &[
    "supplier name",
    "supplier",
    "vendor",
    "payee",
    "paid to",
    "beneficiary",
];

#[derive(Debug, Clone)]
struct LabeledValue {
    value: String,
    _line_index: usize,
    explicit: bool,
}

pub fn parse(kind: PdfKind, extraction: &PdfExtraction) -> Result<Vec<PdfImportRow>, PdfError> {
    let mut rows = match kind {
        PdfKind::Invoice => parse_invoice(extraction)?,
        PdfKind::Payment => parse_payments(extraction)?,
    };
    if rows.is_empty() {
        return Err(PdfError::NoText);
    }
    for (index, row) in rows.iter_mut().enumerate() {
        row.row_index = index;
    }
    Ok(rows)
}

fn parse_invoice(extraction: &PdfExtraction) -> Result<Vec<PdfImportRow>, PdfError> {
    let pages = normalized_pages(&extraction.pages);
    let all_lines = pages
        .iter()
        .flat_map(|(_, lines)| lines.iter().cloned())
        .collect::<Vec<_>>();
    let text = all_lines.join("\n");
    let mut row = PdfImportRow::empty(0, 1);
    set_if_present(
        &mut row.invoice_number,
        invoice_number(&all_lines),
        "invoice_number",
        &mut row.field_confidence,
    );
    set_if_present(
        &mut row.supplier_name,
        supplier(&all_lines),
        "supplier_name",
        &mut row.field_confidence,
    );
    set_date(
        &mut row.invoice_date,
        labeled_or_fallback_date(&all_lines, INVOICE_DATE_LABELS, &text),
        "invoice_date",
        &mut row.field_confidence,
        &mut row.warnings,
    );
    set_date(
        &mut row.due_date,
        labeled_date(&all_lines, DUE_DATE_LABELS),
        "due_date",
        &mut row.field_confidence,
        &mut row.warnings,
    );
    set_if_present(
        &mut row.purchase_order,
        labeled_value(&all_lines, PO_LABELS),
        "purchase_order",
        &mut row.field_confidence,
    );
    set_amount_and_currency(&mut row, &all_lines, &text, INVOICE_AMOUNT_LABELS);

    row.source_page = page_for_value(&pages, row.invoice_number.as_deref()).unwrap_or(1);
    finalize_required(
        &mut row,
        &[
            "invoice_number",
            "supplier_name",
            "invoice_date",
            "amount",
            "currency",
        ],
    );
    Ok(vec![row])
}

fn parse_payments(extraction: &PdfExtraction) -> Result<Vec<PdfImportRow>, PdfError> {
    let pages = normalized_pages(&extraction.pages);
    let all_lines = pages
        .iter()
        .flat_map(|(_, lines)| lines.iter().cloned())
        .collect::<Vec<_>>();
    let supplier = supplier(&all_lines);
    let mut rows = Vec::new();

    for (page_number, lines) in &pages {
        for line in lines {
            let Some((date, date_confidence, date_warning)) = date_in_text(line) else {
                continue;
            };
            let Some((amount, currency, amount_confidence, currency_warning)) =
                amount_in_text(line)
            else {
                continue;
            };
            if is_header_or_total(line) {
                continue;
            }
            let mut row = PdfImportRow::empty(rows.len(), *page_number);
            row.supplier_name = supplier.clone().map(|value| value.value);
            row.payment_date = Some(date);
            row.amount = Some(amount);
            let currency_present = currency.is_some();
            row.currency = currency;
            row.payment_reference = reference_in_text(
                line,
                PAYMENT_REFERENCE_LABELS,
                r"\b(?:PAY|TXN|TRX)[-/ ]?[A-Z0-9-]{3,}\b",
            );
            row.invoice_reference = reference_in_text(
                line,
                INVOICE_REFERENCE_LABELS,
                r"\bINV[-/ ]?[A-Z0-9-]{2,}\b",
            );
            row.field_confidence.insert(
                "supplier_name".into(),
                if row.supplier_name.is_some() {
                    Confidence::Medium
                } else {
                    Confidence::Low
                },
            );
            row.field_confidence
                .insert("payment_date".into(), date_confidence);
            row.field_confidence
                .insert("amount".into(), amount_confidence);
            row.field_confidence.insert(
                "currency".into(),
                if currency_present {
                    Confidence::High
                } else {
                    Confidence::Low
                },
            );
            if let Some(warning) = date_warning {
                row.warnings.push(warning);
            }
            if let Some(warning) = currency_warning {
                row.warnings.push(warning);
            }
            rows.push(row);
        }
    }

    if rows.is_empty() {
        rows.push(payment_fallback_row(&all_lines));
    }

    for row in &mut rows {
        finalize_required(
            row,
            &["supplier_name", "payment_date", "amount", "currency"],
        );
    }
    Ok(rows)
}

fn payment_fallback_row(lines: &[String]) -> PdfImportRow {
    let text = lines.join("\n");
    let mut row = PdfImportRow::empty(0, 1);
    row.supplier_name = supplier(lines).map(|value| value.value);
    row.payment_reference = reference_in_text(
        &text,
        PAYMENT_REFERENCE_LABELS,
        r"\b(?:PAY|TXN|TRX)[-/ ]?[A-Z0-9-]{3,}\b",
    );
    row.invoice_reference = reference_in_text(
        &text,
        INVOICE_REFERENCE_LABELS,
        r"\bINV[-/ ]?[A-Z0-9-]{2,}\b",
    );
    if let Some((date, confidence, warning)) =
        labeled_or_fallback_date_with_confidence(lines, PAYMENT_DATE_LABELS, &text)
    {
        row.payment_date = Some(date);
        row.field_confidence
            .insert("payment_date".into(), confidence);
        if let Some(warning) = warning {
            row.warnings.push(warning);
        }
    }
    set_amount_and_currency(&mut row, lines, &text, PAYMENT_AMOUNT_LABELS);
    row
}

fn finalize_required(row: &mut PdfImportRow, fields: &[&str]) {
    let mut required_confidence = Vec::new();
    for name in fields {
        let present = field_value(row, name)
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false);
        let stored = row.field_confidence.get(*name).copied();
        let confidence = if present {
            stored.unwrap_or(Confidence::Medium)
        } else {
            row.field_confidence
                .insert((*name).to_string(), Confidence::Low);
            row.warnings.push(format!("missing_{name}"));
            Confidence::Low
        };
        required_confidence.push(confidence);
    }
    row.confidence = Confidence::lowest(required_confidence);
}

fn field_value<'a>(row: &'a PdfImportRow, name: &str) -> Option<&'a String> {
    match name {
        "invoice_number" => row.invoice_number.as_ref(),
        "supplier_name" => row.supplier_name.as_ref(),
        "invoice_date" => row.invoice_date.as_ref(),
        "due_date" => row.due_date.as_ref(),
        "amount" => row.amount.as_ref(),
        "currency" => row.currency.as_ref(),
        "payment_reference" => row.payment_reference.as_ref(),
        "payment_date" => row.payment_date.as_ref(),
        "invoice_reference" => row.invoice_reference.as_ref(),
        _ => None,
    }
}

fn set_if_present(
    target: &mut Option<String>,
    value: Option<LabeledValue>,
    field: &str,
    confidence: &mut BTreeMap<String, Confidence>,
) {
    if let Some(value) = value {
        confidence.insert(
            field.to_string(),
            if value.explicit {
                Confidence::High
            } else {
                Confidence::Medium
            },
        );
        *target = Some(value.value);
    }
}

fn set_date(
    target: &mut Option<String>,
    value: Option<(String, Confidence, Option<String>)>,
    field: &str,
    confidence: &mut BTreeMap<String, Confidence>,
    warnings: &mut Vec<String>,
) {
    if let Some((date, field_confidence, warning)) = value {
        confidence.insert(field.to_string(), field_confidence);
        if let Some(warning) = warning {
            warnings.push(warning);
        }
        *target = Some(date);
    }
}

fn set_amount_and_currency(row: &mut PdfImportRow, lines: &[String], text: &str, labels: &[&str]) {
    if let Some((amount, confidence)) = amount_from_labels(lines, labels)
        .or_else(|| amount_in_text(text).map(|(amount, _, confidence, _)| (amount, confidence)))
    {
        row.amount = Some(amount);
        row.field_confidence.insert("amount".into(), confidence);
    }
    if let Some((currency, confidence, warning)) = currency_from_text(text) {
        row.currency = Some(currency);
        row.field_confidence.insert("currency".into(), confidence);
        if let Some(warning) = warning {
            row.warnings.push(warning);
        }
    }
}

fn normalized_pages(pages: &[String]) -> Vec<(u32, Vec<String>)> {
    pages
        .iter()
        .enumerate()
        .map(|(index, page)| {
            (
                u32::try_from(index + 1).unwrap_or(u32::MAX),
                page.lines()
                    .map(normalize_whitespace)
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

fn normalize_whitespace(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn invoice_number(lines: &[String]) -> Option<LabeledValue> {
    let labeled = labeled_value(lines, INVOICE_NUMBER_LABELS);
    if let Some(value) = labeled {
        if value
            .value
            .chars()
            .any(|character| character.is_ascii_digit())
        {
            return Some(value);
        }
    }
    let pattern = Regex::new(r"(?i)\b(?:INV|INVOICE)[-/ ]?[A-Z0-9][A-Z0-9/-]*\b").ok()?;
    for (index, line) in lines.iter().enumerate() {
        if let Some(found) = pattern.find(line) {
            let value = found.as_str().trim().to_string();
            if value.len() > 4 && value.chars().any(|character| character.is_ascii_digit()) {
                return Some(LabeledValue {
                    value,
                    _line_index: index,
                    explicit: false,
                });
            }
        }
    }
    None
}

fn supplier(lines: &[String]) -> Option<LabeledValue> {
    if let Some(value) =
        labeled_value(lines, SUPPLIER_LABELS).or_else(|| labeled_value(lines, PAYEE_LABELS))
    {
        return Some(value);
    }
    let pattern = Regex::new(r"(?i)\b(?:from|seller|vendor)\b\s*[:\-]?\s*(.+)$").ok()?;
    for (index, line) in lines.iter().enumerate() {
        if let Some(captures) = pattern.captures(line) {
            let value = captures.get(1)?.as_str().trim().to_string();
            if !value.is_empty() {
                return Some(LabeledValue {
                    value,
                    _line_index: index,
                    explicit: false,
                });
            }
        }
    }
    lines
        .iter()
        .enumerate()
        .find(|(_, line)| {
            !line.to_ascii_lowercase().contains("invoice")
                && !line.chars().all(|character| {
                    character.is_ascii_digit() || character == ':' || character == '-'
                })
        })
        .map(|(index, line)| LabeledValue {
            value: line.clone(),
            _line_index: index,
            explicit: false,
        })
}

fn labeled_value(lines: &[String], labels: &[&str]) -> Option<LabeledValue> {
    for (index, line) in lines.iter().enumerate() {
        let lower = line.to_ascii_lowercase();
        for label in labels {
            let Some(position) = lower.find(label) else {
                continue;
            };
            if position != 0 || !is_word_boundary(&lower, position, label.len()) {
                continue;
            }
            let after = &line[position + label.len()..];
            let value = after
                .trim_start_matches(|character: char| {
                    character == ':'
                        || character == '#'
                        || character == '-'
                        || character == '.'
                        || character.is_whitespace()
                })
                .trim()
                .to_string();
            if !value.is_empty() {
                return Some(LabeledValue {
                    value,
                    _line_index: index,
                    explicit: true,
                });
            }
            if let Some(next) = lines.get(index + 1) {
                let next = next.trim();
                if !next.is_empty() && !next.contains(':') {
                    return Some(LabeledValue {
                        value: next.to_string(),
                        _line_index: index + 1,
                        explicit: true,
                    });
                }
            }
        }
    }
    None
}

fn is_word_boundary(value: &str, start: usize, length: usize) -> bool {
    let before = value[..start].chars().next_back();
    let after = value[start + length..].chars().next();
    before.is_none_or(|character| !character.is_alphanumeric())
        && after.is_none_or(|character| !character.is_alphanumeric())
}

fn labeled_date(lines: &[String], labels: &[&str]) -> Option<(String, Confidence, Option<String>)> {
    let value = labeled_value(lines, labels)?;
    parse_date(&value.value).ok().map(|date| {
        let warning = if date != value.value.trim() {
            Some("date_normalized".to_string())
        } else {
            None
        };
        (
            date,
            if value.explicit {
                Confidence::High
            } else {
                Confidence::Medium
            },
            warning,
        )
    })
}

fn labeled_or_fallback_date(
    lines: &[String],
    labels: &[&str],
    text: &str,
) -> Option<(String, Confidence, Option<String>)> {
    labeled_or_fallback_date_with_confidence(lines, labels, text)
}

fn labeled_or_fallback_date_with_confidence(
    lines: &[String],
    labels: &[&str],
    text: &str,
) -> Option<(String, Confidence, Option<String>)> {
    if let Some(value) = labeled_date(lines, labels) {
        return Some(value);
    }
    date_in_text(text)
}

fn date_in_text(text: &str) -> Option<(String, Confidence, Option<String>)> {
    let patterns = [
        r"\b\d{4}-\d{2}-\d{2}\b",
        r"\b\d{1,2}[/-]\d{1,2}[/-]\d{2,4}\b",
        r"\b\d{1,2}\s+[A-Za-z]{3,9}\s+\d{4}\b",
    ];
    for pattern in patterns {
        let regex = Regex::new(pattern).ok()?;
        for found in regex.find_iter(text) {
            if let Ok(date) = parse_date(found.as_str()) {
                let warning = if date != found.as_str() {
                    Some("date_normalized".to_string())
                } else {
                    None
                };
                return Some((date, Confidence::Medium, warning));
            }
        }
    }
    None
}

fn parse_date(value: &str) -> Result<String, ()> {
    let value = value.trim();
    let iso = Regex::new(r"^(\d{4})-(\d{2})-(\d{2})$").map_err(|_| ())?;
    if let Some(captures) = iso.captures(value) {
        let year = captures[1].parse().map_err(|_| ())?;
        let month = captures[2].parse().map_err(|_| ())?;
        let day = captures[3].parse().map_err(|_| ())?;
        return NaiveDate::from_ymd_opt(year, month, day)
            .map(|date| date.format("%Y-%m-%d").to_string())
            .ok_or(());
    }
    let numeric = Regex::new(r"^(\d{1,2})[/-](\d{1,2})[/-](\d{2,4})$").map_err(|_| ())?;
    if let Some(captures) = numeric.captures(value) {
        let first: u32 = captures[1].parse().map_err(|_| ())?;
        let second: u32 = captures[2].parse().map_err(|_| ())?;
        let mut year: i32 = captures[3].parse().map_err(|_| ())?;
        if year < 100 {
            year += 2000;
        }
        let (day, month) = if first > 12 {
            (first, second)
        } else if second > 12 {
            (second, first)
        } else {
            (first, second)
        };
        return NaiveDate::from_ymd_opt(year, month, day)
            .map(|date| date.format("%Y-%m-%d").to_string())
            .ok_or(());
    }
    let named = Regex::new(r"^(\d{1,2})\s+([A-Za-z]{3,9})\s+(\d{4})$").map_err(|_| ())?;
    if let Some(captures) = named.captures(value) {
        let day: u32 = captures[1].parse().map_err(|_| ())?;
        let month = month_number(&captures[2]).ok_or(())?;
        let year: i32 = captures[3].parse().map_err(|_| ())?;
        return NaiveDate::from_ymd_opt(year, month, day)
            .map(|date| date.format("%Y-%m-%d").to_string())
            .ok_or(());
    }
    Err(())
}

fn month_number(value: &str) -> Option<u32> {
    match value.to_ascii_lowercase().as_str() {
        "jan" | "january" => Some(1),
        "feb" | "february" => Some(2),
        "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "may" => Some(5),
        "jun" | "june" => Some(6),
        "jul" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "september" => Some(9),
        "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

fn amount_from_labels(lines: &[String], labels: &[&str]) -> Option<(String, Confidence)> {
    for line in lines {
        for label in labels {
            let Some(value) = value_on_line(line, label) else {
                continue;
            };
            if let Some(amount) = parse_amount(&value) {
                return Some((amount, Confidence::High));
            }
        }
    }
    None
}

fn value_on_line(line: &str, label: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let position = lower.find(label)?;
    if position != 0 || !is_word_boundary(&lower, position, label.len()) {
        return None;
    }
    let value = line[position + label.len()..]
        .trim_start_matches(|character: char| {
            character == ':' || character == '#' || character == '-' || character.is_whitespace()
        })
        .trim()
        .to_string();
    (!value.is_empty()).then_some(value)
}

fn amount_in_text(text: &str) -> Option<(String, Option<String>, Confidence, Option<String>)> {
    let amount = parse_amount(text)?;
    let (currency, confidence, warning) = currency_from_text(text)?;
    Some((amount, Some(currency), confidence, warning))
}

fn parse_amount(value: &str) -> Option<String> {
    let currency_amount = Regex::new(
        r"(?i)(?:\b(?:MYR|USD|EUR|INR|GBP|RM|US\$|S\$)\b|[\p{Sc}])\s*([0-9][0-9,]*(?:\.[0-9]{1,2})?)",
    )
    .ok()?;
    if let Some(amount) = max_amount(currency_amount.captures_iter(value)) {
        return Some(amount);
    }

    let decimal_amount = Regex::new(r"\b([0-9][0-9,]*\.[0-9]{2})\b").ok()?;
    if let Some(amount) = max_amount(decimal_amount.captures_iter(value)) {
        return Some(amount);
    }

    let single_amount = Regex::new(r"^\s*([0-9][0-9,]*(?:\.[0-9]{1,2})?)\s*$").ok()?;
    if let Some(captures) = single_amount.captures(value) {
        return amount_from_capture(&captures);
    }

    None
}

fn max_amount<'a>(captures: impl Iterator<Item = regex::Captures<'a>>) -> Option<String> {
    let mut best: Option<Decimal> = None;
    for captures in captures {
        let Some(amount) =
            amount_from_capture(&captures).and_then(|value| Decimal::from_str(&value).ok())
        else {
            continue;
        };
        if amount <= Decimal::ZERO {
            continue;
        }
        if best.is_none_or(|current| amount > current) {
            best = Some(amount);
        }
    }
    best.map(|amount| format!("{:.2}", amount.normalize()))
}

fn amount_from_capture(captures: &regex::Captures<'_>) -> Option<String> {
    let raw = captures.get(1)?.as_str().replace(',', "");
    Decimal::from_str(&raw)
        .ok()
        .filter(|amount| *amount > Decimal::ZERO)
        .map(|amount| format!("{:.2}", amount.normalize()))
}
fn currency_from_text(text: &str) -> Option<(String, Confidence, Option<String>)> {
    let upper = text.to_ascii_uppercase();
    for currency in ["MYR", "USD", "EUR", "INR", "GBP"] {
        if upper
            .split(|character: char| !character.is_ascii_alphabetic())
            .any(|token| token == currency)
        {
            return Some((currency.to_string(), Confidence::High, None));
        }
    }
    if upper.contains("RM") {
        return Some((
            "MYR".into(),
            Confidence::Medium,
            Some("currency_inferred".into()),
        ));
    }
    if upper.contains("US$") {
        return Some((
            "USD".into(),
            Confidence::Medium,
            Some("currency_inferred".into()),
        ));
    }
    if upper.contains('€') {
        return Some((
            "EUR".into(),
            Confidence::Medium,
            Some("currency_inferred".into()),
        ));
    }
    if upper.contains('£') {
        return Some((
            "GBP".into(),
            Confidence::Medium,
            Some("currency_inferred".into()),
        ));
    }
    if upper.contains('₹') {
        return Some((
            "INR".into(),
            Confidence::Medium,
            Some("currency_inferred".into()),
        ));
    }
    None
}

fn reference_in_text(text: &str, labels: &[&str], fallback: &str) -> Option<String> {
    if let Some(value) = labeled_value(
        &text.lines().map(normalize_whitespace).collect::<Vec<_>>(),
        labels,
    ) {
        return value
            .value
            .split_whitespace()
            .next()
            .map(|token| {
                token
                    .trim_matches(|character: char| {
                        matches!(character, ':' | ',' | ';' | '(' | ')' | '[' | ']')
                    })
                    .to_string()
            })
            .filter(|token| !token.is_empty());
    }
    Regex::new(fallback)
        .ok()?
        .find(text)
        .map(|found| found.as_str().trim().to_string())
}

fn page_for_value(pages: &[(u32, Vec<String>)], value: Option<&str>) -> Option<u32> {
    let value = value?;
    pages
        .iter()
        .find(|(_, lines)| lines.iter().any(|line| line.contains(value)))
        .map(|(page, _)| *page)
}

fn is_header_or_total(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("opening balance")
        || lower.contains("closing balance")
        || lower.contains("statement")
        || lower.contains("subtotal")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::types::ExtractionMethod;
    use reconciliation_core::model::{
        InvoiceRecord, PaymentRecord, ReconciliationConfig, ReconciliationStatus,
    };

    fn extraction(pages: &[&str]) -> PdfExtraction {
        PdfExtraction {
            page_count: pages.len() as u32,
            method: ExtractionMethod::Text,
            pages: pages.iter().map(|page| (*page).to_string()).collect(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn parses_labelled_invoice() {
        let text = "Supplier: Example Supplier Sdn Bhd\nInvoice No: INV-123\nInvoice Date: 15/01/2026\nDue Date: 14/02/2026\nTotal: MYR 1,200.00\n";
        let rows = parse(PdfKind::Invoice, &extraction(&[text])).expect("invoice");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].invoice_number.as_deref(), Some("INV-123"));
        assert_eq!(
            rows[0].supplier_name.as_deref(),
            Some("Example Supplier Sdn Bhd")
        );
        assert_eq!(rows[0].invoice_date.as_deref(), Some("2026-01-15"));
        assert_eq!(rows[0].due_date.as_deref(), Some("2026-02-14"));
        assert_eq!(rows[0].amount.as_deref(), Some("1200.00"));
        assert_eq!(rows[0].currency.as_deref(), Some("MYR"));
        assert_eq!(rows[0].confidence, Confidence::High);
    }

    #[test]
    fn actual_invoice_and_payment_refs_match_after_normalisation() {
        let invoice_text = include_str!("../../tests/fixtures/reconly_test_supplier_invoice.txt");
        let payment_text = include_str!("../../tests/fixtures/reconly_test_payment_advice.txt");
        let invoice = parse(PdfKind::Invoice, &extraction(&[invoice_text]))
            .expect("invoice")
            .remove(0);
        let payment = parse(PdfKind::Payment, &extraction(&[payment_text]))
            .expect("payment")
            .remove(0);

        assert_eq!(invoice.invoice_number.as_deref(), Some("INV-2026-1048"));
        assert_eq!(invoice.amount.as_deref(), Some("12549.60"));
        assert_eq!(invoice.currency.as_deref(), Some("MYR"));
        assert_eq!(invoice.invoice_date.as_deref(), Some("2026-11-05"));
        assert_eq!(payment.invoice_reference.as_deref(), Some("INV-2026-1048"));
        assert_eq!(payment.amount.as_deref(), Some("12549.60"));
        assert_eq!(payment.currency.as_deref(), Some("MYR"));
        assert_eq!(payment.payment_date.as_deref(), Some("2026-11-12"));
        assert_eq!(
            reconciliation_core::normalize::normalize_reference(
                invoice.invoice_number.as_deref().expect("invoice number")
            ),
            reconciliation_core::normalize::normalize_reference(
                payment
                    .invoice_reference
                    .as_deref()
                    .expect("payment reference")
            )
        );
        assert_eq!(
            reconciliation_core::normalize::normalize_supplier(
                invoice.supplier_name.as_deref().expect("invoice supplier")
            ),
            reconciliation_core::normalize::normalize_supplier(
                payment.supplier_name.as_deref().expect("payment supplier")
            )
        );

        let invoice_record = InvoiceRecord {
            invoice_number: invoice.invoice_number.expect("invoice number"),
            supplier_name: invoice.supplier_name.expect("invoice supplier"),
            invoice_date: NaiveDate::parse_from_str(
                invoice.invoice_date.as_deref().expect("invoice date"),
                "%Y-%m-%d",
            )
            .expect("invoice date"),
            due_date: None,
            amount: Decimal::from_str(invoice.amount.as_deref().expect("invoice amount"))
                .expect("invoice amount"),
            currency: invoice.currency.expect("invoice currency"),
            purchase_order: None,
            source_row: 1,
        };
        let payment_record = PaymentRecord {
            payment_reference: payment.payment_reference,
            supplier_name: payment.supplier_name.expect("payment supplier"),
            payment_date: NaiveDate::parse_from_str(
                payment.payment_date.as_deref().expect("payment date"),
                "%Y-%m-%d",
            )
            .expect("payment date"),
            amount: Decimal::from_str(payment.amount.as_deref().expect("payment amount"))
                .expect("payment amount"),
            currency: payment.currency.expect("payment currency"),
            invoice_reference: payment.invoice_reference,
            source_row: 1,
        };
        let report = reconciliation_core::engine::reconcile(
            &[invoice_record],
            &[payment_record],
            &ReconciliationConfig::default(),
        )
        .expect("reconcile");
        assert_eq!(report.results[0].status, ReconciliationStatus::Matched);
    }

    #[test]
    fn parses_invoice_number_with_period_label() {
        let text =
            "Invoice No.: INV-2026-1048\nInvoice Date: 5 Nov 2026\nInvoice Total: MYR 12,549.60\n";
        let rows = parse(PdfKind::Invoice, &extraction(&[text])).expect("invoice");
        assert_eq!(rows[0].invoice_number.as_deref(), Some("INV-2026-1048"));
    }

    #[test]
    fn normalizes_ocr_spacing() {
        let text = "  Example   Supplier\nInvoice   Number :  INV-9  \nDate: 2/1/2026\nAmount Due: RM 75.00";
        let rows = parse(PdfKind::Invoice, &extraction(&[text])).expect("invoice");
        assert_eq!(rows[0].invoice_number.as_deref(), Some("INV-9"));
        assert_eq!(rows[0].amount.as_deref(), Some("75.00"));
        assert_eq!(rows[0].currency.as_deref(), Some("MYR"));
        assert_eq!(rows[0].invoice_date.as_deref(), Some("2026-01-02"));
    }

    #[test]
    fn parses_multiple_payment_rows() {
        let text = "Acme Sdn Bhd\nPayment Date 04/01/2026 PAY-2001 INV-1001 MYR 5,200.00\nPayment Date 05/01/2026 PAY-2002 INV-1002 MYR 3,100.00\n";
        let rows = parse(PdfKind::Payment, &extraction(&[text])).expect("payments");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].payment_reference.as_deref(), Some("PAY-2001"));
        assert_eq!(rows[0].invoice_reference.as_deref(), Some("INV-1001"));
        assert_eq!(rows[1].amount.as_deref(), Some("3100.00"));
    }

    #[test]
    fn payment_advice_full_layout_uses_transferred_amount() {
        let text = "NORTHSTAR INDUSTRIAL SUPPLIES SDN. BHD.\nCompany No. 201901028476 (1338345-M) PAYMENT ADVICE\nNo. 18, Jalan Teknologi 3/6, Taman Sains Selangor 1\nKota Damansara, 47810 Petaling Jaya, Selangor, Malaysia\nTel: +603-6142 8800 | accounts@northstar-industrial.example\n\nTRANSFER CONFIRMATION - 12 NOVEMBER 2026\n\nPAYMENT STATUS: SUCCESSFUL\nTRANSFER COMPLETED\nPayer-side transfer record MYR 12,549.60\n\nPAYMENT DETAILS BENEFICIARY DETAILS\nPayer: Meridian Facilities Management Sdn. Bhd. Payee: Northstar Industrial Supplies Sdn. Bhd.\nCompany No.: 201701014892 (1229672-A) Bank: Maybank Berhad\nPayment date: 12 Nov 2026 Account: **** **** 6732\nTime: 10:42:18 MYT Beneficiary reference: INV-2026-1048\nPayment reference: MFM-TRX-261112-0842 Amount transferred: MYR 12,549.60\nInvoice reference: INV-2026-1048 Status: Successful\nMethod: DuitNow / IBG transfer\nCurrency: MYR\n\nPAYMENT ALLOCATION\nInvoice Number Invoice Date Amount Paid (MYR) Outstanding (MYR)\nINV-2026-1048 5 Nov 2026 12,549.60 0.00\n\nRemittance note\nPayment is allocated in full against supplier invoice INV-2026-1048.\nPage 1\n";
        let rows = parse(PdfKind::Payment, &extraction(&[text])).expect("payment advice");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].amount.as_deref(), Some("12549.60"));
        assert_eq!(rows[0].currency.as_deref(), Some("MYR"));
        assert_eq!(
            rows[0].payment_reference.as_deref(),
            Some("MFM-TRX-261112-0842")
        );
        assert_eq!(rows[0].invoice_reference.as_deref(), Some("INV-2026-1048"));
    }

    #[test]
    fn payment_advice_uses_amount_not_invoice_year() {
        let text = "NORTHSTAR INDUSTRIAL SUPPLIES SDN. BHD.\nPayment date: 12 Nov 2026\nAmount transferred: MYR 12,549.60\nInvoice reference: INV-2026-1048\nAmount Paid (MYR)\n12,549.60\n";
        let rows = parse(PdfKind::Payment, &extraction(&[text])).expect("payment advice");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].amount.as_deref(), Some("12549.60"));
        assert_eq!(rows[0].currency.as_deref(), Some("MYR"));
    }

    #[test]
    fn marks_missing_required_fields_as_low_confidence() {
        let text = "Invoice No: INV-5\nSupplier: Acme Sdn Bhd\n";
        let rows = parse(PdfKind::Invoice, &extraction(&[text])).expect("invoice");
        assert_eq!(rows[0].confidence, Confidence::Low);
        assert!(rows[0]
            .warnings
            .iter()
            .any(|warning| warning == "missing_amount"));
        assert!(rows[0]
            .warnings
            .iter()
            .any(|warning| warning == "missing_currency"));
    }

    #[test]
    fn joins_multi_page_invoice_text() {
        let text = "Invoice No: INV-77\nSupplier: Acme Sdn Bhd\nInvoice Date: 2026-01-15\nTotal: MYR 100.00\n";
        let rows = parse(PdfKind::Invoice, &extraction(&["", text])).expect("invoice");
        assert_eq!(rows[0].invoice_number.as_deref(), Some("INV-77"));
        assert_eq!(rows[0].source_page, 2);
    }
}
