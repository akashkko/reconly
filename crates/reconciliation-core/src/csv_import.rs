use std::collections::HashMap;
use std::io::Read;
use std::str::FromStr;

use chrono::NaiveDate;
use csv::{ReaderBuilder, StringRecord, Trim};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::model::{max_amount, InvoiceRecord, PaymentRecord};
use crate::normalize::{collapse_whitespace, is_empty_reference, normalize_currency};

const DEFAULT_MAX_ROWS: usize = 10_000;
const HARD_MAX_ROWS: usize = 10_000;
const MAX_TEXT_CHARS: usize = 500;

/// Maps logical fields to CSV header names. When a field is `None`, the
/// canonical header name is used (for example `invoice_number`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnMapping {
    pub invoice_number: Option<String>,
    pub supplier_name: Option<String>,
    pub invoice_date: Option<String>,
    pub due_date: Option<String>,
    pub amount: Option<String>,
    pub currency: Option<String>,
    pub purchase_order: Option<String>,
    pub payment_reference: Option<String>,
    pub payment_date: Option<String>,
    pub invoice_reference: Option<String>,
}

/// Options for a single CSV import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CsvImportOptions {
    pub mapping: ColumnMapping,
    /// Optional `chrono` date format. When absent, ISO and common day-first
    /// formats are tried in a fixed order.
    pub date_format: Option<String>,
    pub max_rows: usize,
}

impl Default for CsvImportOptions {
    fn default() -> Self {
        Self {
            mapping: ColumnMapping::default(),
            date_format: None,
            max_rows: DEFAULT_MAX_ROWS,
        }
    }
}

/// A single row-level validation error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvRowError {
    pub row: usize,
    pub field: Option<String>,
    pub message: String,
}

/// Parsed rows plus all row-level problems found in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImportResult<T> {
    pub records: Vec<T>,
    pub errors: Vec<CsvRowError>,
    pub total_rows: usize,
}

impl<T> CsvImportResult<T> {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

struct InvoiceColumns {
    invoice_number: usize,
    supplier_name: usize,
    invoice_date: usize,
    due_date: Option<usize>,
    amount: usize,
    currency: usize,
    purchase_order: Option<usize>,
}

impl InvoiceColumns {
    fn resolve(index: &HashMap<String, usize>, mapping: &ColumnMapping) -> Result<Self, CoreError> {
        let columns = Self {
            invoice_number: required_column(index, &mapping.invoice_number, "invoice_number")?,
            supplier_name: required_column(index, &mapping.supplier_name, "supplier_name")?,
            invoice_date: required_column(index, &mapping.invoice_date, "invoice_date")?,
            due_date: optional_column(index, &mapping.due_date, "due_date")?,
            amount: required_column(index, &mapping.amount, "amount")?,
            currency: required_column(index, &mapping.currency, "currency")?,
            purchase_order: optional_column(index, &mapping.purchase_order, "purchase_order")?,
        };
        let mut mapped = vec![
            ("invoice_number", columns.invoice_number),
            ("supplier_name", columns.supplier_name),
            ("invoice_date", columns.invoice_date),
            ("amount", columns.amount),
            ("currency", columns.currency),
        ];
        if let Some(position) = columns.due_date {
            mapped.push(("due_date", position));
        }
        if let Some(position) = columns.purchase_order {
            mapped.push(("purchase_order", position));
        }
        ensure_unique_columns(&mapped)?;
        Ok(columns)
    }
}

struct PaymentColumns {
    payment_reference: Option<usize>,
    supplier_name: usize,
    payment_date: usize,
    amount: usize,
    currency: usize,
    invoice_reference: Option<usize>,
}

impl PaymentColumns {
    fn resolve(index: &HashMap<String, usize>, mapping: &ColumnMapping) -> Result<Self, CoreError> {
        let columns = Self {
            payment_reference: optional_column(
                index,
                &mapping.payment_reference,
                "payment_reference",
            )?,
            supplier_name: required_column(index, &mapping.supplier_name, "supplier_name")?,
            payment_date: required_column(index, &mapping.payment_date, "payment_date")?,
            amount: required_column(index, &mapping.amount, "amount")?,
            currency: required_column(index, &mapping.currency, "currency")?,
            invoice_reference: optional_column(
                index,
                &mapping.invoice_reference,
                "invoice_reference",
            )?,
        };
        let mut mapped = vec![
            ("supplier_name", columns.supplier_name),
            ("payment_date", columns.payment_date),
            ("amount", columns.amount),
            ("currency", columns.currency),
        ];
        if let Some(position) = columns.payment_reference {
            mapped.push(("payment_reference", position));
        }
        if let Some(position) = columns.invoice_reference {
            mapped.push(("invoice_reference", position));
        }
        ensure_unique_columns(&mapped)?;
        Ok(columns)
    }
}

/// Parses, validates and normalises an invoice CSV.
///
/// Invalid rows are reported in [`CsvImportResult::errors`]; valid rows are
/// still returned so the caller can show precise feedback. A caller must not
/// persist an import while errors are present.
pub fn parse_invoices_csv<R: Read>(
    reader: R,
    options: &CsvImportOptions,
) -> Result<CsvImportResult<InvoiceRecord>, CoreError> {
    let mut reader = ReaderBuilder::new()
        .flexible(true)
        .trim(Trim::All)
        .from_reader(reader);
    let headers = reader.headers()?.clone();
    let index = header_index(&headers)?;
    let columns = InvoiceColumns::resolve(&index, &options.mapping)?;

    let mut records = Vec::new();
    let mut errors = Vec::new();
    let mut total_rows = 0usize;

    for (offset, record) in reader.records().enumerate() {
        let record = record?;
        if record.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        total_rows += 1;
        let max_rows = options.max_rows.min(HARD_MAX_ROWS);
        if total_rows > max_rows {
            return Err(CoreError::TooManyRows { limit: max_rows });
        }
        let row = offset + 2;
        let mut row_errors = Vec::new();

        let invoice_number = required_text(
            &record,
            columns.invoice_number,
            "invoice_number",
            row,
            &mut row_errors,
        )
        .and_then(|value| {
            if is_empty_reference(&value) {
                row_errors.push(CsvRowError {
                    row,
                    field: Some("invoice_number".to_string()),
                    message: "invoice_number must contain at least one non-punctuation character"
                        .to_string(),
                });
                None
            } else {
                Some(value)
            }
        });
        let supplier_name = required_text(
            &record,
            columns.supplier_name,
            "supplier_name",
            row,
            &mut row_errors,
        );
        let invoice_date = required_text(
            &record,
            columns.invoice_date,
            "invoice_date",
            row,
            &mut row_errors,
        )
        .and_then(|value| {
            parse_date_field(
                &value,
                options.date_format.as_deref(),
                "invoice_date",
                row,
                &mut row_errors,
            )
        });
        let amount = required_text(&record, columns.amount, "amount", row, &mut row_errors)
            .and_then(|value| parse_amount_field(&value, "amount", row, &mut row_errors));
        let currency = required_text(&record, columns.currency, "currency", row, &mut row_errors)
            .and_then(|value| parse_currency_field(&value, "currency", row, &mut row_errors));
        let due_date = optional_text(&record, columns.due_date, "due_date", row, &mut row_errors)
            .and_then(|value| {
                parse_date_field(
                    &value,
                    options.date_format.as_deref(),
                    "due_date",
                    row,
                    &mut row_errors,
                )
            });
        let purchase_order = optional_text(
            &record,
            columns.purchase_order,
            "purchase_order",
            row,
            &mut row_errors,
        )
        .map(|value| collapse_whitespace(&value));

        if row_errors.is_empty() {
            if let (
                Some(invoice_number),
                Some(supplier_name),
                Some(invoice_date),
                Some(amount),
                Some(currency),
            ) = (
                invoice_number,
                supplier_name,
                invoice_date,
                amount,
                currency,
            ) {
                records.push(InvoiceRecord {
                    invoice_number: collapse_whitespace(&invoice_number),
                    supplier_name: collapse_whitespace(&supplier_name),
                    invoice_date,
                    due_date,
                    amount,
                    currency,
                    purchase_order,
                    source_row: row,
                });
            }
        }
        errors.extend(row_errors);
    }

    Ok(CsvImportResult {
        records,
        errors,
        total_rows,
    })
}

/// Parses, validates and normalises a payment CSV.
pub fn parse_payments_csv<R: Read>(
    reader: R,
    options: &CsvImportOptions,
) -> Result<CsvImportResult<PaymentRecord>, CoreError> {
    let mut reader = ReaderBuilder::new()
        .flexible(true)
        .trim(Trim::All)
        .from_reader(reader);
    let headers = reader.headers()?.clone();
    let index = header_index(&headers)?;
    let columns = PaymentColumns::resolve(&index, &options.mapping)?;

    let mut records = Vec::new();
    let mut errors = Vec::new();
    let mut total_rows = 0usize;

    for (offset, record) in reader.records().enumerate() {
        let record = record?;
        if record.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        total_rows += 1;
        let max_rows = options.max_rows.min(HARD_MAX_ROWS);
        if total_rows > max_rows {
            return Err(CoreError::TooManyRows { limit: max_rows });
        }
        let row = offset + 2;
        let mut row_errors = Vec::new();

        let payment_reference = optional_text(
            &record,
            columns.payment_reference,
            "payment_reference",
            row,
            &mut row_errors,
        )
        .map(|value| collapse_whitespace(&value));
        let supplier_name = required_text(
            &record,
            columns.supplier_name,
            "supplier_name",
            row,
            &mut row_errors,
        );
        let payment_date = required_text(
            &record,
            columns.payment_date,
            "payment_date",
            row,
            &mut row_errors,
        )
        .and_then(|value| {
            parse_date_field(
                &value,
                options.date_format.as_deref(),
                "payment_date",
                row,
                &mut row_errors,
            )
        });
        let amount = required_text(&record, columns.amount, "amount", row, &mut row_errors)
            .and_then(|value| parse_amount_field(&value, "amount", row, &mut row_errors));
        let currency = required_text(&record, columns.currency, "currency", row, &mut row_errors)
            .and_then(|value| parse_currency_field(&value, "currency", row, &mut row_errors));
        let invoice_reference = optional_text(
            &record,
            columns.invoice_reference,
            "invoice_reference",
            row,
            &mut row_errors,
        )
        .map(|value| collapse_whitespace(&value))
        .filter(|value| !is_empty_reference(value));

        if row_errors.is_empty() {
            if let (Some(supplier_name), Some(payment_date), Some(amount), Some(currency)) =
                (supplier_name, payment_date, amount, currency)
            {
                records.push(PaymentRecord {
                    payment_reference,
                    supplier_name: collapse_whitespace(&supplier_name),
                    payment_date,
                    amount,
                    currency,
                    invoice_reference,
                    source_row: row,
                });
            }
        }
        errors.extend(row_errors);
    }

    Ok(CsvImportResult {
        records,
        errors,
        total_rows,
    })
}

fn header_index(headers: &StringRecord) -> Result<HashMap<String, usize>, CoreError> {
    if headers.is_empty() || headers.iter().all(|header| header.trim().is_empty()) {
        return Err(CoreError::InvalidMapping(
            "CSV must contain a non-empty header row".to_string(),
        ));
    }
    let mut index: HashMap<String, usize> = HashMap::new();
    for (position, header) in headers.iter().enumerate() {
        let key = normalize_header(header);
        if key.is_empty() {
            continue;
        }
        if let Some(previous) = index.insert(key, position) {
            return Err(CoreError::InvalidMapping(format!(
                "CSV header '{header}' duplicates an earlier column after normalisation (columns {previous} and {position})"
            )));
        }
    }
    Ok(index)
}

fn normalize_header(value: &str) -> String {
    let mut normalized = String::new();
    let mut previous_was_separator = false;
    for ch in value.trim().chars() {
        if ch.is_alphanumeric() {
            normalized.push(ch.to_ascii_lowercase());
            previous_was_separator = false;
        } else if !previous_was_separator && !normalized.is_empty() {
            normalized.push('_');
            previous_was_separator = true;
        }
    }
    normalized.trim_matches('_').to_string()
}

fn required_column(
    index: &HashMap<String, usize>,
    explicit: &Option<String>,
    canonical: &str,
) -> Result<usize, CoreError> {
    optional_column(index, explicit, canonical)?.ok_or_else(|| {
        CoreError::InvalidMapping(format!("required column '{canonical}' was not found"))
    })
}

fn optional_column(
    index: &HashMap<String, usize>,
    explicit: &Option<String>,
    canonical: &str,
) -> Result<Option<usize>, CoreError> {
    if let Some(mapped_name) = explicit {
        let key = normalize_header(mapped_name);
        if key.is_empty() {
            return Err(CoreError::InvalidMapping(format!(
                "mapped column name for '{canonical}' is empty"
            )));
        }
        index.get(&key).copied().map(Some).ok_or_else(|| {
            CoreError::InvalidMapping(format!(
                "mapped column '{mapped_name}' for '{canonical}' was not found in the CSV header"
            ))
        })
    } else {
        Ok(index.get(&normalize_header(canonical)).copied())
    }
}

fn ensure_unique_columns(columns: &[(&str, usize)]) -> Result<(), CoreError> {
    let mut seen: HashMap<usize, &str> = HashMap::new();
    for (field, position) in columns {
        if let Some(previous) = seen.insert(*position, field) {
            return Err(CoreError::InvalidMapping(format!(
                "CSV column {position} is mapped to both '{previous}' and '{field}'"
            )));
        }
    }
    Ok(())
}

fn required_text(
    record: &StringRecord,
    index: usize,
    field: &str,
    row: usize,
    errors: &mut Vec<CsvRowError>,
) -> Option<String> {
    let value = record.get(index).unwrap_or("").trim();
    if value.is_empty() {
        errors.push(CsvRowError {
            row,
            field: Some(field.to_string()),
            message: format!("{field} is required"),
        });
        None
    } else {
        validate_text(value, field, row, errors)
    }
}

fn optional_text(
    record: &StringRecord,
    index: Option<usize>,
    field: &str,
    row: usize,
    errors: &mut Vec<CsvRowError>,
) -> Option<String> {
    let value = index
        .and_then(|position| record.get(position))
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    validate_text(value, field, row, errors)
}

fn validate_text(
    value: &str,
    field: &str,
    row: usize,
    errors: &mut Vec<CsvRowError>,
) -> Option<String> {
    if value.contains('\0') {
        errors.push(CsvRowError {
            row,
            field: Some(field.to_string()),
            message: format!("{field} must not contain NUL characters"),
        });
        return None;
    }
    if value.chars().count() > MAX_TEXT_CHARS {
        errors.push(CsvRowError {
            row,
            field: Some(field.to_string()),
            message: format!("{field} must be {MAX_TEXT_CHARS} characters or fewer"),
        });
        return None;
    }
    Some(value.to_string())
}

fn parse_date_field(
    value: &str,
    explicit_format: Option<&str>,
    field: &str,
    row: usize,
    errors: &mut Vec<CsvRowError>,
) -> Option<NaiveDate> {
    match parse_date(value, explicit_format) {
        Ok(date) => Some(date),
        Err(message) => {
            errors.push(CsvRowError {
                row,
                field: Some(field.to_string()),
                message,
            });
            None
        }
    }
}

fn parse_date(value: &str, explicit_format: Option<&str>) -> Result<NaiveDate, String> {
    if let Some(format) = explicit_format {
        return NaiveDate::parse_from_str(value, format).map_err(|_| {
            format!("date '{value}' does not match the configured format '{format}'")
        });
    }

    const FORMATS: [&str; 5] = ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%Y/%m/%d", "%d.%m.%Y"];
    for format in FORMATS {
        if !has_four_digit_year(value, format) {
            continue;
        }
        if let Ok(date) = NaiveDate::parse_from_str(value, format) {
            return Ok(date);
        }
    }
    Err(format!(
        "date '{value}' is not recognised; use YYYY-MM-DD or DD/MM/YYYY with a four-digit year"
    ))
}

/// Chrono's `%Y` silently accepts two-digit years (for example `26` becomes
/// year 26). Default formats require an unambiguous four-digit year.
fn has_four_digit_year(value: &str, format: &str) -> bool {
    let Some(separator) = format.chars().nth(2) else {
        return false;
    };
    let groups: Vec<&str> = value.split(separator).collect();
    let year_index = if format.starts_with("%Y") { 0 } else { 2 };
    groups
        .get(year_index)
        .is_some_and(|year| year.len() == 4 && year.bytes().all(|byte| byte.is_ascii_digit()))
}

fn parse_amount_field(
    value: &str,
    field: &str,
    row: usize,
    errors: &mut Vec<CsvRowError>,
) -> Option<Decimal> {
    match parse_amount(value) {
        Ok(amount) => Some(amount),
        Err(message) => {
            errors.push(CsvRowError {
                row,
                field: Some(field.to_string()),
                message,
            });
            None
        }
    }
}

fn parse_amount(value: &str) -> Result<Decimal, String> {
    let candidate = value.trim().trim_start_matches(['£', '$', '€', '+']).trim();
    if candidate.is_empty() {
        return Err("amount is empty".to_string());
    }

    let normalized_text = normalize_amount_text(candidate)?;
    let amount = Decimal::from_str(&normalized_text)
        .map_err(|_| format!("amount '{value}' is not a valid decimal number"))?;
    let normalized = amount.normalize();
    if normalized.scale() > 2 {
        return Err(format!("amount '{value}' has more than two decimal places"));
    }
    if amount <= Decimal::ZERO {
        return Err(format!("amount '{value}' must be greater than zero"));
    }
    if amount > max_amount() {
        return Err(format!(
            "amount '{value}' exceeds the maximum supported amount"
        ));
    }
    Ok(normalized)
}

fn normalize_amount_text(value: &str) -> Result<String, String> {
    let (whole, fraction) = match value.split_once('.') {
        Some((whole, fraction)) => {
            if fraction.contains('.') {
                return Err(format!("amount '{value}' is not a valid decimal number"));
            }
            (whole, Some(fraction))
        }
        None => (value, None),
    };

    if whole.is_empty() {
        return Err(format!("amount '{value}' is not a valid decimal number"));
    }

    let whole_digits = if whole.contains(',') {
        let groups: Vec<&str> = whole.split(',').collect();
        if groups.len() < 2
            || groups[0].is_empty()
            || groups[0].len() > 3
            || !groups
                .iter()
                .all(|group| !group.is_empty() && group.chars().all(|c| c.is_ascii_digit()))
            || groups[1..].iter().any(|group| group.len() != 3)
        {
            return Err(format!(
                "amount '{value}' has invalid thousands separators; use 1,234.56"
            ));
        }
        if groups[0].starts_with('0') {
            return Err(format!(
                "amount '{value}' has a leading-zero thousands group; use 1,234.56"
            ));
        }
        groups.concat()
    } else {
        if !whole.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("amount '{value}' is not a valid decimal number"));
        }
        whole.to_string()
    };

    if let Some(fraction) = fraction {
        if fraction.is_empty() {
            return Err(format!("amount '{value}' is not a valid decimal number"));
        }
        if !fraction.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("amount '{value}' is not a valid decimal number"));
        }
        if fraction.len() > 2 {
            return Err(format!("amount '{value}' has more than two decimal places"));
        }
    }

    Ok(match fraction {
        Some(fraction) => format!("{whole_digits}.{fraction}"),
        None => whole_digits,
    })
}

fn parse_currency_field(
    value: &str,
    field: &str,
    row: usize,
    errors: &mut Vec<CsvRowError>,
) -> Option<String> {
    match normalize_currency(value) {
        Ok(currency) => Some(currency),
        Err(message) => {
            errors.push(CsvRowError {
                row,
                field: Some(field.to_string()),
                message,
            });
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_normalisation_handles_spacing_and_case() {
        assert_eq!(normalize_header(" Invoice No "), "invoice_no");
        assert_eq!(normalize_header("Supplier-Name"), "supplier_name");
        assert_eq!(normalize_header("Amount (GBP)"), "amount_gbp");
    }

    #[test]
    fn amounts_with_currency_symbols_and_thousands_parse_exactly() {
        assert_eq!(parse_amount("£1,200.50").unwrap(), Decimal::new(120050, 2));
        assert!(parse_amount("0.001").is_err());
        assert!(parse_amount("-1.00").is_err());
    }
}
