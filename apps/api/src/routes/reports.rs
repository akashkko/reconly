use std::collections::BTreeMap;
use std::io::{BufWriter, Cursor};
use std::str::FromStr;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, NaiveDate, Utc};
use printpdf::*;
use reconciliation_core::model::{
    is_supported_currency, ReconciliationStatus, SUPPORTED_CURRENCIES,
};
use rust_decimal::Decimal;
use rust_xlsxwriter::{Format, Workbook};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::dto::{money, ResultDto};
use crate::error::AppError;
use crate::routes::reconciliations::load_detail;
use crate::AppState;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReportQuery {
    pub format: Option<String>,
    #[serde(rename = "type")]
    pub report_type: Option<String>,
    pub currency: Option<String>,
    pub supplier: Option<String>,
    pub status: Option<String>,
    pub date_from: Option<NaiveDate>,
    pub date_to: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReportFormat {
    Csv,
    Xlsx,
    Pdf,
}

impl ReportFormat {
    fn parse(value: Option<&str>) -> Result<Self, AppError> {
        match value.unwrap_or("csv").trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "xlsx" | "excel" => Ok(Self::Xlsx),
            "pdf" => Ok(Self::Pdf),
            other => Err(AppError::InvalidRequest(format!(
                "format must be csv, xlsx or pdf, not '{other}'."
            ))),
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
            Self::Pdf => "pdf",
        }
    }

    fn content_type(self) -> &'static str {
        match self {
            Self::Csv => "text/csv; charset=utf-8",
            Self::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Self::Pdf => "application/pdf",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReportType {
    Summary,
    Matched,
    UnmatchedInvoices,
    UnmatchedPayments,
    AmountDiscrepancies,
    Duplicates,
    Exceptions,
}

impl ReportType {
    fn parse(value: Option<&str>) -> Result<Self, AppError> {
        match value.unwrap_or("summary").trim().to_ascii_lowercase().as_str() {
            "summary" => Ok(Self::Summary),
            "matched" => Ok(Self::Matched),
            "unmatched_invoices" | "unmatched-invoices" => Ok(Self::UnmatchedInvoices),
            "unmatched_payments" | "unmatched-payments" => Ok(Self::UnmatchedPayments),
            "amount_discrepancies" | "amount-discrepancies" => Ok(Self::AmountDiscrepancies),
            "duplicates" => Ok(Self::Duplicates),
            "exceptions" => Ok(Self::Exceptions),
            other => Err(AppError::InvalidRequest(format!(
                "type must be summary, matched, unmatched_invoices, unmatched_payments, amount_discrepancies, duplicates or exceptions, not '{other}'."
            ))),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Summary => "Reconciliation summary",
            Self::Matched => "Matched transactions",
            Self::UnmatchedInvoices => "Unmatched invoices",
            Self::UnmatchedPayments => "Unmatched payments",
            Self::AmountDiscrepancies => "Amount discrepancies",
            Self::Duplicates => "Duplicate records",
            Self::Exceptions => "Exception report",
        }
    }
}

#[derive(Debug, Clone)]
struct ReportRow {
    status: String,
    review_required: bool,
    invoice_number: String,
    supplier_name: String,
    invoice_date: String,
    invoice_amount: String,
    invoice_currency: String,
    payment_reference: String,
    payment_date: String,
    payment_amount: String,
    payment_currency: String,
    variance: String,
    explanation: String,
    exception_reference: String,
    exception_status: String,
}

#[derive(Debug, Clone)]
struct ReportData {
    title: &'static str,
    period: String,
    generated_at: DateTime<Utc>,
    currency: String,
    source_files: Vec<String>,
    total_invoice_value: Decimal,
    total_payment_value: Decimal,
    matched_amount: Decimal,
    matched_count: usize,
    unmatched_invoice_count: usize,
    unmatched_invoice_amount: Decimal,
    unmatched_payment_count: usize,
    unmatched_payment_amount: Decimal,
    discrepancy_count: usize,
    exception_counts: BTreeMap<String, usize>,
    rows: Vec<ReportRow>,
}

#[utoipa::path(
    get,
    path = "/api/v1/reconciliations/{id}/report",
    tag = "reports",
    params(
        ("id" = Uuid, Path, description = "Reconciliation identifier"),
        ReportQuery
    ),
    responses(
        (status = 200, description = "CSV, XLSX or PDF report"),
        (status = 400, description = "Invalid report filters"),
        (status = 404, description = "Reconciliation not found")
    )
)]
pub async fn generate_report(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, AppError> {
    let format = ReportFormat::parse(query.format.as_deref())?;
    let report_type = ReportType::parse(query.report_type.as_deref())?;
    let status_filter = parse_status(query.status.as_deref())?;
    if let (Some(from), Some(to)) = (query.date_from, query.date_to) {
        if from > to {
            return Err(AppError::InvalidRequest(
                "date_from must be earlier than or equal to date_to.".to_string(),
            ));
        }
    }

    let detail = load_detail(&state, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Reconciliation '{id}' was not found.")))?;
    let currency = resolve_report_currency(query.currency.as_deref(), &detail)?;
    let supplier_pattern = query
        .supplier
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_lowercase());
    let source_files = sqlx::query_scalar::<_, String>(
        "SELECT original_filename FROM import_batches
         WHERE id IN (
             SELECT invoice_import_id FROM reconciliations WHERE id = $1
             UNION ALL
             SELECT payment_import_id FROM reconciliations WHERE id = $1
         )
         ORDER BY created_at",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;

    let criteria = ReportCriteria {
        report_type,
        currency: &currency,
        status_filter,
        supplier_pattern: supplier_pattern.as_deref(),
        date_from: query.date_from,
        date_to: query.date_to,
    };
    let data = build_report_data(&detail, criteria, source_files);
    let bytes = match format {
        ReportFormat::Csv => render_csv(&data).into_bytes(),
        ReportFormat::Xlsx => render_xlsx(&data)?,
        ReportFormat::Pdf => render_pdf(&data)?,
    };

    let mut response = (StatusCode::OK, bytes).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(format.content_type()),
    );
    let disposition = HeaderValue::from_str(&format!(
        "attachment; filename=\"reconly-{}-{}.{}\"",
        report_slug(report_type),
        id,
        format.extension()
    ))
    .map_err(|_| AppError::Internal("The report filename could not be encoded.".to_string()))?;
    response
        .headers_mut()
        .insert(header::CONTENT_DISPOSITION, disposition);
    Ok(response)
}

struct ReportCriteria<'a> {
    report_type: ReportType,
    currency: &'a str,
    status_filter: Option<String>,
    supplier_pattern: Option<&'a str>,
    date_from: Option<NaiveDate>,
    date_to: Option<NaiveDate>,
}

fn build_report_data(
    detail: &crate::dto::ReconciliationDetailDto,
    criteria: ReportCriteria<'_>,
    source_files: Vec<String>,
) -> ReportData {
    let ReportCriteria {
        report_type,
        currency,
        status_filter,
        supplier_pattern,
        date_from,
        date_to,
    } = criteria;
    let filtered: Vec<&ResultDto> = detail
        .results
        .iter()
        .filter(|result| result_currency(result) == currency)
        .filter(|result| {
            status_filter
                .as_deref()
                .is_none_or(|status| result.status == status)
        })
        .filter(|result| {
            supplier_pattern.is_none_or(|pattern| supplier(result).to_lowercase().contains(pattern))
        })
        .filter(|result| {
            date_from.is_none_or(|from| transaction_date(result).is_some_and(|date| date >= from))
        })
        .filter(|result| {
            date_to.is_none_or(|to| transaction_date(result).is_some_and(|date| date <= to))
        })
        .filter(|result| type_matches(report_type, &result.status))
        .collect();

    let total_invoice_value = checked_sum(filtered.iter().filter_map(|result| {
        result
            .invoice
            .as_ref()
            .and_then(|invoice| parse_money(&invoice.amount))
    }));
    let total_payment_value = checked_sum(filtered.iter().filter_map(|result| {
        result
            .payment
            .as_ref()
            .and_then(|payment| parse_money(&payment.amount))
    }));
    let matched_invoices: Vec<&ResultDto> = filtered
        .iter()
        .copied()
        .filter(|result| result.status == "matched")
        .collect();
    let matched_amount = checked_sum(matched_invoices.iter().filter_map(|result| {
        result
            .invoice
            .as_ref()
            .and_then(|invoice| parse_money(&invoice.amount))
    }));
    let matched_count = matched_invoices.len();
    let unmatched_invoices: Vec<_> = filtered
        .iter()
        .filter(|result| result.status == "missing_payment")
        .collect();
    let unmatched_invoice_amount = checked_sum(unmatched_invoices.iter().filter_map(|result| {
        result
            .invoice
            .as_ref()
            .and_then(|invoice| parse_money(&invoice.amount))
    }));
    let unmatched_payments: Vec<_> = filtered
        .iter()
        .filter(|result| result.status == "unmatched_payment")
        .collect();
    let unmatched_payment_amount = checked_sum(unmatched_payments.iter().filter_map(|result| {
        result
            .payment
            .as_ref()
            .and_then(|payment| parse_money(&payment.amount))
    }));
    let discrepancy_count = filtered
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
    let mut exception_counts = BTreeMap::new();
    for result in &filtered {
        if result.status != "matched" {
            *exception_counts.entry(result.status.clone()).or_insert(0) += 1;
        }
    }

    let rows = filtered
        .iter()
        .copied()
        .map(|result| ReportRow {
            status: result.status.clone(),
            review_required: result.review_required,
            invoice_number: result
                .invoice
                .as_ref()
                .map(|invoice| invoice.invoice_number.clone())
                .unwrap_or_default(),
            supplier_name: supplier(result).to_string(),
            invoice_date: result
                .invoice
                .as_ref()
                .map(|invoice| invoice.invoice_date.clone())
                .unwrap_or_default(),
            invoice_amount: result
                .invoice
                .as_ref()
                .map(|invoice| invoice.amount.clone())
                .unwrap_or_default(),
            invoice_currency: result
                .invoice
                .as_ref()
                .map(|invoice| invoice.currency.clone())
                .unwrap_or_default(),
            payment_reference: result
                .payment
                .as_ref()
                .and_then(|payment| payment.payment_reference.clone())
                .unwrap_or_default(),
            payment_date: result
                .payment
                .as_ref()
                .map(|payment| payment.payment_date.clone())
                .unwrap_or_default(),
            payment_amount: result
                .payment
                .as_ref()
                .map(|payment| payment.amount.clone())
                .unwrap_or_default(),
            payment_currency: result
                .payment
                .as_ref()
                .map(|payment| payment.currency.clone())
                .unwrap_or_default(),
            variance: result.criteria.amount_variance.clone().unwrap_or_default(),
            explanation: result.explanation.clone(),
            exception_reference: result
                .exception_id
                .map(|id| format!("EXC-{}", id.simple().to_string()[..8].to_uppercase()))
                .unwrap_or_default(),
            exception_status: result.exception_status.clone().unwrap_or_default(),
        })
        .collect();

    ReportData {
        title: report_type.title(),
        period: detail
            .period_label
            .clone()
            .unwrap_or_else(|| detail.created_at.to_string()),
        generated_at: Utc::now(),
        currency: currency.to_string(),
        source_files,
        total_invoice_value,
        total_payment_value,
        matched_amount,
        matched_count,
        unmatched_invoice_count: unmatched_invoices.len(),
        unmatched_invoice_amount,
        unmatched_payment_count: unmatched_payments.len(),
        unmatched_payment_amount,
        discrepancy_count,
        exception_counts,
        rows,
    }
}

fn type_matches(report_type: ReportType, status: &str) -> bool {
    match report_type {
        ReportType::Summary => true,
        ReportType::Matched => status == "matched",
        ReportType::UnmatchedInvoices => status == "missing_payment",
        ReportType::UnmatchedPayments => status == "unmatched_payment",
        ReportType::AmountDiscrepancies => status == "amount_discrepancy",
        ReportType::Duplicates => status == "duplicate_invoice" || status == "duplicate_payment",
        ReportType::Exceptions => status != "matched",
    }
}

fn result_currency(result: &ResultDto) -> String {
    result
        .invoice
        .as_ref()
        .map(|invoice| invoice.currency.clone())
        .or_else(|| {
            result
                .payment
                .as_ref()
                .map(|payment| payment.currency.clone())
        })
        .unwrap_or_default()
}

fn supplier(result: &ResultDto) -> &str {
    result
        .invoice
        .as_ref()
        .map(|invoice| invoice.supplier_name.as_str())
        .or_else(|| {
            result
                .payment
                .as_ref()
                .map(|payment| payment.supplier_name.as_str())
        })
        .unwrap_or_default()
}

fn transaction_date(result: &ResultDto) -> Option<NaiveDate> {
    result
        .invoice
        .as_ref()
        .and_then(|invoice| NaiveDate::from_str(&invoice.invoice_date).ok())
        .or_else(|| {
            result
                .payment
                .as_ref()
                .and_then(|payment| NaiveDate::from_str(&payment.payment_date).ok())
        })
}

fn checked_sum(values: impl Iterator<Item = Decimal>) -> Decimal {
    values.fold(Decimal::ZERO, |total, value| total + value)
}

fn parse_money(value: &str) -> Option<Decimal> {
    Decimal::from_str(value).ok()
}

fn resolve_report_currency(
    requested: Option<&str>,
    detail: &crate::dto::ReconciliationDetailDto,
) -> Result<String, AppError> {
    if let Some(value) = requested {
        let normalized = value.trim().to_uppercase();
        if !is_supported_currency(&normalized) {
            return Err(AppError::InvalidRequest(format!(
                "currency must be one of {}.",
                SUPPORTED_CURRENCIES.join(", ")
            )));
        }
        return Ok(normalized);
    }
    if detail.summary.matched_by_currency.contains_key("MYR") {
        return Ok("MYR".to_string());
    }
    if let Some(currency) = detail.summary.matched_by_currency.keys().next() {
        return Ok(currency.clone());
    }
    if let Some(currency) = detail
        .results
        .iter()
        .map(result_currency)
        .find(|value| !value.is_empty())
    {
        return Ok(currency);
    }
    Ok("MYR".to_string())
}

fn parse_status(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.trim().is_empty() {
        return Ok(None);
    }
    let parsed = value
        .trim()
        .parse::<ReconciliationStatus>()
        .map_err(|_| AppError::InvalidRequest(format!("Unknown status '{value}'.")))?;
    Ok(Some(parsed.as_str().to_string()))
}

fn render_csv(data: &ReportData) -> String {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    let _ = writer.write_record(["report", data.title]);
    let _ = writer.write_record(["period", &safe_cell(&data.period)]);
    let _ = writer.write_record(["generated_at", &data.generated_at.to_rfc3339()]);
    let _ = writer.write_record(["currency", &data.currency]);
    let _ = writer.write_record(["source_files", &safe_cell(&data.source_files.join(" | "))]);
    let _ = writer.write_record(["total_invoice_value", &money(data.total_invoice_value)]);
    let _ = writer.write_record(["total_payment_value", &money(data.total_payment_value)]);
    let _ = writer.write_record(["matched_amount", &money(data.matched_amount)]);
    let _ = writer.write_record(["matched_count", &data.matched_count.to_string()]);
    let _ = writer.write_record([
        "unmatched_invoice_count",
        &data.unmatched_invoice_count.to_string(),
    ]);
    let _ = writer.write_record([
        "unmatched_invoice_amount",
        &money(data.unmatched_invoice_amount),
    ]);
    let _ = writer.write_record([
        "unmatched_payment_count",
        &data.unmatched_payment_count.to_string(),
    ]);
    let _ = writer.write_record([
        "unmatched_payment_amount",
        &money(data.unmatched_payment_amount),
    ]);
    let _ = writer.write_record(["discrepancy_count", &data.discrepancy_count.to_string()]);
    for (status, count) in &data.exception_counts {
        let _ = writer.write_record(["exception_count", status, &count.to_string()]);
    }
    let _ = writer.write_record([""]);
    let _ = writer.write_record([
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
        "exception_reference",
        "exception_status",
        "explanation",
    ]);
    for row in &data.rows {
        let _ = writer.write_record([
            safe_cell(&row.status),
            safe_cell(if row.review_required { "true" } else { "false" }),
            safe_cell(&row.invoice_number),
            safe_cell(&row.supplier_name),
            safe_cell(&row.invoice_date),
            safe_cell(&row.invoice_amount),
            safe_cell(&row.invoice_currency),
            safe_cell(&row.payment_reference),
            safe_cell(&row.payment_date),
            safe_cell(&row.payment_amount),
            safe_cell(&row.payment_currency),
            safe_cell(&row.variance),
            safe_cell(&row.exception_reference),
            safe_cell(&row.exception_status),
            safe_cell(&row.explanation),
        ]);
    }
    String::from_utf8(writer.into_inner().unwrap_or_default()).unwrap_or_default()
}

fn render_xlsx(data: &ReportData) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Report")
        .map_err(|error| AppError::Internal(error.to_string()))?;
    let bold = Format::new().set_bold();
    let mut row = 0;
    let metadata = [
        ("Report", data.title.to_string()),
        ("Period", data.period.clone()),
        ("Generated", data.generated_at.to_rfc3339()),
        ("Currency", data.currency.clone()),
        ("Source files", data.source_files.join(" | ")),
        ("Total invoice value", money(data.total_invoice_value)),
        ("Total payment value", money(data.total_payment_value)),
        ("Matched amount", money(data.matched_amount)),
        ("Matched count", data.matched_count.to_string()),
        (
            "Unmatched invoices",
            format!(
                "{} / {}",
                data.unmatched_invoice_count,
                money(data.unmatched_invoice_amount)
            ),
        ),
        (
            "Unmatched payments",
            format!(
                "{} / {}",
                data.unmatched_payment_count,
                money(data.unmatched_payment_amount)
            ),
        ),
        ("Discrepancies", data.discrepancy_count.to_string()),
    ];
    for (label, value) in metadata {
        sheet
            .write_string_with_format(row, 0, label, &bold)
            .map_err(|e| AppError::Internal(e.to_string()))?;
        sheet
            .write_string(row, 1, &value)
            .map_err(|e| AppError::Internal(e.to_string()))?;
        row += 1;
    }
    row += 1;
    let headers = [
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
        "exception_reference",
        "exception_status",
        "explanation",
    ];
    for (column, header) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(row, column as u16, *header, &bold)
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    row += 1;
    for result in &data.rows {
        let values = [
            result.status.as_str(),
            if result.review_required {
                "true"
            } else {
                "false"
            },
            result.invoice_number.as_str(),
            result.supplier_name.as_str(),
            result.invoice_date.as_str(),
            result.invoice_amount.as_str(),
            result.invoice_currency.as_str(),
            result.payment_reference.as_str(),
            result.payment_date.as_str(),
            result.payment_amount.as_str(),
            result.payment_currency.as_str(),
            result.variance.as_str(),
            result.exception_reference.as_str(),
            result.exception_status.as_str(),
            result.explanation.as_str(),
        ];
        for (column, value) in values.iter().enumerate() {
            sheet
                .write_string(row, column as u16, *value)
                .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        row += 1;
    }
    workbook
        .save_to_buffer()
        .map_err(|e| AppError::Internal(e.to_string()))
}

fn render_pdf(data: &ReportData) -> Result<Vec<u8>, AppError> {
    let (document, first_page, first_layer) =
        PdfDocument::new("Reconly report", Mm(210.0), Mm(297.0), "Report");
    let font = document
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    let mut page = first_page;
    let mut layer = first_layer;
    let mut y = 280.0;
    let write_line = |text: &str,
                      size: f32,
                      document: &PdfDocumentReference,
                      page: &mut PdfPageIndex,
                      layer: &mut PdfLayerIndex,
                      y: &mut f32| {
        if *y < 16.0 {
            let (next_page, next_layer) = document.add_page(Mm(210.0), Mm(297.0), "Report");
            *page = next_page;
            *layer = next_layer;
            *y = 280.0;
        }
        document.get_page(*page).get_layer(*layer).use_text(
            ascii(text),
            size,
            Mm(14.0),
            Mm(*y),
            &font,
        );
        *y -= size + 3.0;
    };
    write_line(data.title, 16.0, &document, &mut page, &mut layer, &mut y);
    write_line(
        &format!("Period: {}   Currency: {}", data.period, data.currency),
        10.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!("Generated: {}", data.generated_at.to_rfc3339()),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!("Source files: {}", data.source_files.join(" | ")),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!(
            "Total invoice value: {} {}",
            money(data.total_invoice_value),
            data.currency
        ),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!(
            "Total payment value: {} {}",
            money(data.total_payment_value),
            data.currency
        ),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!(
            "Matched: {} transactions / {} {}",
            data.matched_count,
            money(data.matched_amount),
            data.currency
        ),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!(
            "Unmatched invoices: {} / {} {}",
            data.unmatched_invoice_count,
            money(data.unmatched_invoice_amount),
            data.currency
        ),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!(
            "Unmatched payments: {} / {} {}",
            data.unmatched_payment_count,
            money(data.unmatched_payment_amount),
            data.currency
        ),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    write_line(
        &format!("Discrepancies: {}", data.discrepancy_count),
        9.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    for (status, count) in &data.exception_counts {
        write_line(
            &format!("Exception {status}: {count}"),
            9.0,
            &document,
            &mut page,
            &mut layer,
            &mut y,
        );
    }
    y -= 5.0;
    write_line(
        "status | invoice | supplier | amount | payment | variance | exception",
        8.0,
        &document,
        &mut page,
        &mut layer,
        &mut y,
    );
    for row in &data.rows {
        let line = format!(
            "{} | {} | {} | {} {} | {} | {} | {}",
            row.status,
            row.invoice_number,
            row.supplier_name,
            row.invoice_amount,
            row.invoice_currency,
            row.payment_reference,
            row.variance,
            row.exception_reference
        );
        write_line(&line, 7.5, &document, &mut page, &mut layer, &mut y);
    }
    let cursor = Cursor::new(Vec::new());
    let mut writer = BufWriter::new(cursor);
    document
        .save(&mut writer)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    let cursor = writer
        .into_inner()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(cursor.into_inner())
}

fn ascii(value: &str) -> String {
    value
        .chars()
        .map(|ch| if ch.is_ascii() { ch } else { '?' })
        .collect()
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

fn report_slug(report_type: ReportType) -> &'static str {
    match report_type {
        ReportType::Summary => "summary",
        ReportType::Matched => "matched",
        ReportType::UnmatchedInvoices => "unmatched-invoices",
        ReportType::UnmatchedPayments => "unmatched-payments",
        ReportType::AmountDiscrepancies => "amount-discrepancies",
        ReportType::Duplicates => "duplicates",
        ReportType::Exceptions => "exceptions",
    }
}
