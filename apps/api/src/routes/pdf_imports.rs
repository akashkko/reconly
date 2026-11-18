use std::io::Cursor;

use axum::{
    extract::{multipart::MultipartRejection, Multipart, State},
    http::StatusCode,
    Json,
};
use reconciliation_core::csv_import::{parse_invoices_csv, parse_payments_csv, CsvImportOptions};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use crate::auth::context::OrgContext;
use crate::dto::ImportResponse;
use crate::error::AppError;
use crate::pdf::{
    parse, ExtractionMethod, PdfError, PdfExtraction, PdfImportRow, PdfInput, PdfKind,
};
use crate::routes::imports::{
    audit_import, find_duplicate_import, hex_hash, persist_invoices, persist_payments,
    reject_invalid, ImportKind, ImportSource,
};
use crate::AppState;

#[derive(Debug, Serialize, ToSchema)]
pub struct PdfPreviewResponse {
    pub kind: String,
    pub original_filename: String,
    pub file_hash: String,
    pub page_count: u32,
    pub extraction_method: ExtractionMethod,
    pub duplicate: bool,
    pub warnings: Vec<String>,
    pub rows: Vec<PdfImportRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfConfirmRow {
    #[serde(default)]
    pub row_index: Option<usize>,
    #[serde(default)]
    pub source_page: Option<u32>,
    #[serde(default)]
    pub invoice_number: Option<String>,
    #[serde(default)]
    pub supplier_name: Option<String>,
    #[serde(default)]
    pub invoice_date: Option<String>,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub amount: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub purchase_order: Option<String>,
    #[serde(default)]
    pub payment_reference: Option<String>,
    #[serde(default)]
    pub payment_date: Option<String>,
    #[serde(default)]
    pub invoice_reference: Option<String>,
}

struct PdfUpload {
    kind: ImportKind,
    filename: String,
    bytes: Vec<u8>,
    rows: Option<String>,
    extraction_method: Option<String>,
    force_duplicate: bool,
}

#[utoipa::path(
    post,
    path = "/api/v1/imports/pdf/preview",
    tag = "pdf-imports",
    request_body(content = String, content_type = "multipart/form-data", description = "Multipart fields: kind, file"),
    responses(
        (status = 200, body = PdfPreviewResponse),
        (status = 422, description = "PDF could not be parsed")
    )
)]
pub async fn preview_pdf_import(
    State(state): State<AppState>,
    org: OrgContext,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Json<PdfPreviewResponse>, AppError> {
    org.require("imports.create")?;
    let upload = read_pdf_upload(&state, multipart).await?;
    let kind = pdf_kind(upload.kind);
    let file_hash = hex_hash(&upload.bytes);
    let duplicate = find_duplicate_import(&state, org.organization_id, upload.kind, &file_hash)
        .await?
        .map(|(id, filename, created)| {
            json!({
                "existing_import_id": id,
                "existing_filename": filename,
                "existing_created_at": created,
            })
        });
    let extraction = extract(&state, kind, upload.bytes).await?;
    let rows = parse(kind, &extraction).map_err(map_pdf_error)?;
    let mut warnings = extraction.warnings.clone();
    if duplicate.is_some() {
        warnings.push("duplicate_import".to_string());
    }

    Ok(Json(PdfPreviewResponse {
        kind: upload.kind.as_str().to_string(),
        original_filename: upload.filename,
        file_hash,
        page_count: extraction.page_count,
        extraction_method: extraction.method,
        duplicate: duplicate.is_some(),
        warnings,
        rows,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/imports/pdf",
    tag = "pdf-imports",
    request_body(content = String, content_type = "multipart/form-data", description = "Multipart fields: kind, file, rows JSON, extraction_method, force_duplicate"),
    responses(
        (status = 201, body = ImportResponse),
        (status = 422, description = "PDF or reviewed rows failed validation")
    )
)]
pub async fn confirm_pdf_import(
    State(state): State<AppState>,
    org: OrgContext,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<(StatusCode, Json<ImportResponse>), AppError> {
    org.require("imports.create")?;
    let upload = read_pdf_upload(&state, multipart).await?;
    let kind = pdf_kind(upload.kind);
    let extraction_method = ExtractionMethod::parse(
        upload
            .extraction_method
            .as_deref()
            .ok_or_else(|| AppError::InvalidRequest("extraction_method is required.".to_string()))?,
    )
    .map_err(map_pdf_error)?;
    let rows_text = upload
        .rows
        .as_deref()
        .ok_or_else(|| AppError::InvalidRequest("rows JSON is required.".to_string()))?;
    let rows: Vec<PdfConfirmRow> = serde_json::from_str(rows_text)
        .map_err(|error| AppError::InvalidRequest(format!("rows JSON is invalid: {error}")))?;
    if rows.is_empty() {
        return Err(AppError::validation(
            "At least one reviewed PDF row is required.".to_string(),
            Vec::new(),
        ));
    }

    let file_hash = hex_hash(&upload.bytes);
    if !upload.force_duplicate
        && find_duplicate_import(&state, org.organization_id, upload.kind, &file_hash)
            .await?
            .is_some()
    {
        return Err(AppError::Conflict {
            code: "duplicate_import",
            message: "This identical PDF file has already been imported. Confirm to import it again."
                .to_string(),
            details: None,
        });
    }

    let extraction = extract(&state, kind, upload.bytes).await?;
    if extraction_method != extraction.method {
        return Err(AppError::InvalidRequest(
            "extraction_method does not match the server extraction result.".to_string(),
        ));
    }
    let page_count = i32::try_from(extraction.page_count)
        .map_err(|_| AppError::Internal("PDF page count exceeds the supported range.".to_string()))?;
    let mapping_json = rows_to_csv(upload.kind, &rows)?;
    let options = CsvImportOptions {
        mapping: Default::default(),
        date_format: None,
        max_rows: state.max_csv_rows,
    };

    let row = match upload.kind {
        ImportKind::Invoice => {
            let parsed = parse_invoices_csv(Cursor::new(mapping_json), &options)?;
            reject_invalid(&parsed.errors, parsed.total_rows, parsed.records.len())?;
            persist_invoices(
                &state,
                org.organization_id,
                &upload.filename,
                &Default::default(),
                &file_hash,
                &parsed.records,
                ImportSource {
                    source_format: "pdf",
                    extraction_method: Some(extraction.method.as_str()),
                    source_page_count: Some(page_count),
                },
            )
            .await?
        }
        ImportKind::Payment => {
            let parsed = parse_payments_csv(Cursor::new(mapping_json), &options)?;
            reject_invalid(&parsed.errors, parsed.total_rows, parsed.records.len())?;
            persist_payments(
                &state,
                org.organization_id,
                &upload.filename,
                &Default::default(),
                &file_hash,
                &parsed.records,
                ImportSource {
                    source_format: "pdf",
                    extraction_method: Some(extraction.method.as_str()),
                    source_page_count: Some(page_count),
                },
            )
            .await?
        }
    };
    audit_import(&state, &org, &row).await?;
    Ok((StatusCode::CREATED, Json(ImportResponse::from(row))))
}

async fn read_pdf_upload(
    state: &AppState,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<PdfUpload, AppError> {
    let mut multipart = multipart.map_err(|_| {
        AppError::InvalidRequest(
            "A valid multipart/form-data upload with kind and file fields is required.".to_string(),
        )
    })?;
    let mut kind = None;
    let mut file = None;
    let mut rows = None;
    let mut extraction_method = None;
    let mut force_duplicate = false;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| AppError::InvalidRequest(format!("Malformed multipart upload: {error}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "kind" => {
                kind = Some(field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!("Import kind could not be read: {error}"))
                })?);
            }
            "rows" => {
                rows = Some(field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!("PDF rows could not be read: {error}"))
                })?);
            }
            "extraction_method" => {
                extraction_method = Some(field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!(
                        "Extraction method could not be read: {error}"
                    ))
                })?);
            }
            "force_duplicate" => {
                let value = field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!(
                        "Duplicate confirmation could not be read: {error}"
                    ))
                })?;
                force_duplicate = matches!(value.trim(), "true" | "1" | "yes");
            }
            "file" => {
                if let Some(content_type) = field.content_type() {
                    if !is_pdf_content_type(content_type) {
                        return Err(AppError::UnsupportedMediaType(format!(
                            "Unsupported file content type '{content_type}'. Upload a PDF file."
                        )));
                    }
                }
                let filename = field.file_name().unwrap_or("upload.pdf").to_string();
                if !filename.to_ascii_lowercase().ends_with(".pdf") {
                    return Err(AppError::UnsupportedMediaType(
                        "The uploaded file must have a .pdf extension.".to_string(),
                    ));
                }
                let bytes = field.bytes().await.map_err(|error| {
                    AppError::InvalidRequest(format!("The uploaded PDF could not be read: {error}"))
                })?;
                if bytes.len() > state.max_upload_bytes {
                    return Err(AppError::PayloadTooLarge(format!(
                        "The uploaded file exceeds the {} MB limit.",
                        state.max_upload_bytes / (1024 * 1024)
                    )));
                }
                file = Some((filename, bytes.to_vec()));
            }
            _ => {
                field.bytes().await.map_err(|error| {
                    AppError::InvalidRequest(format!("Unexpected multipart field: {error}"))
                })?;
            }
        }
    }

    let kind = ImportKind::parse(kind.as_deref().unwrap_or_default())?;
    let (filename, bytes) =
        file.ok_or_else(|| AppError::InvalidRequest("A PDF file is required.".to_string()))?;
    Ok(PdfUpload {
        kind,
        filename,
        bytes,
        rows,
        extraction_method,
        force_duplicate,
    })
}

async fn extract(
    state: &AppState,
    kind: PdfKind,
    bytes: Vec<u8>,
) -> Result<PdfExtraction, AppError> {
    let engine = state
        .pdf_engine
        .clone()
        .ok_or_else(|| AppError::ServiceUnavailable(
            "PDF processing is not configured on this API instance.".to_string(),
        ))?;
    let limits = state.pdf_limits.clone();
    let input = PdfInput { kind, bytes };
    tokio::task::spawn_blocking(move || engine.extract(&input, &limits))
        .await
        .map_err(|error| AppError::Internal(format!("PDF worker failed: {error}")))?
        .map_err(map_pdf_error)
}

fn pdf_kind(kind: ImportKind) -> PdfKind {
    match kind {
        ImportKind::Invoice => PdfKind::Invoice,
        ImportKind::Payment => PdfKind::Payment,
    }
}

fn rows_to_csv(kind: ImportKind, rows: &[PdfConfirmRow]) -> Result<Vec<u8>, AppError> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    match kind {
        ImportKind::Invoice => {
            writer
                .write_record([
                    "invoice_number",
                    "supplier_name",
                    "invoice_date",
                    "due_date",
                    "amount",
                    "currency",
                    "purchase_order",
                ])
                .map_err(|error| AppError::Internal(error.to_string()))?;
            for row in rows {
                writer
                    .write_record([
                        row.invoice_number.as_deref().unwrap_or_default(),
                        row.supplier_name.as_deref().unwrap_or_default(),
                        row.invoice_date.as_deref().unwrap_or_default(),
                        row.due_date.as_deref().unwrap_or_default(),
                        row.amount.as_deref().unwrap_or_default(),
                        row.currency.as_deref().unwrap_or_default(),
                        row.purchase_order.as_deref().unwrap_or_default(),
                    ])
                    .map_err(|error| AppError::Internal(error.to_string()))?;
            }
        }
        ImportKind::Payment => {
            writer
                .write_record([
                    "payment_reference",
                    "supplier_name",
                    "payment_date",
                    "amount",
                    "currency",
                    "invoice_reference",
                ])
                .map_err(|error| AppError::Internal(error.to_string()))?;
            for row in rows {
                writer
                    .write_record([
                        row.payment_reference.as_deref().unwrap_or_default(),
                        row.supplier_name.as_deref().unwrap_or_default(),
                        row.payment_date.as_deref().unwrap_or_default(),
                        row.amount.as_deref().unwrap_or_default(),
                        row.currency.as_deref().unwrap_or_default(),
                        row.invoice_reference.as_deref().unwrap_or_default(),
                    ])
                    .map_err(|error| AppError::Internal(error.to_string()))?;
            }
        }
    }
    writer
        .into_inner()
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn is_pdf_content_type(content_type: &str) -> bool {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    matches!(
        essence.as_str(),
        "application/pdf" | "application/octet-stream" | "binary/octet-stream"
    )
}

fn map_pdf_error(error: PdfError) -> AppError {
    match error {
        PdfError::NotPdf => AppError::UnsupportedMediaType(
            "The uploaded file is not a valid PDF.".to_string(),
        ),
        PdfError::PageLimit(limit) => {
            AppError::PayloadTooLarge(format!("The PDF exceeds the {limit}-page limit."))
        }
        PdfError::Unavailable(message) => AppError::ServiceUnavailable(message),
        PdfError::Timeout => AppError::ServiceUnavailable(
            "PDF processing timed out. Try a smaller document.".to_string(),
        ),
        PdfError::InvalidKind(value) | PdfError::InvalidExtractionMethod(value) => {
            AppError::InvalidRequest(value)
        }
        other @ (PdfError::Encrypted | PdfError::Malformed(_) | PdfError::NoText) => {
            AppError::validation(other.to_string(), Vec::new())
        }
    }
}
