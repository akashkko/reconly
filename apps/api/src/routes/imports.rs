use std::io::Cursor;

use axum::{
    extract::{multipart::MultipartRejection, Multipart, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use reconciliation_core::csv_import::{
    parse_invoices_csv, parse_payments_csv, ColumnMapping, CsvImportOptions,
};
use reconciliation_core::model::{InvoiceRecord, PaymentRecord};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::types::Json as SqlJson;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::audit::{self, AuditEvent};
use crate::auth::context::OrgContext;
use crate::db::ImportBatchRow;
use crate::dto::ImportResponse;
use crate::error::AppError;
use crate::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportKind {
    Invoice,
    Payment,
}

impl ImportKind {
    pub(crate) fn parse(value: &str) -> Result<Self, AppError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "invoice" => Ok(Self::Invoice),
            "payment" => Ok(Self::Payment),
            other => Err(AppError::InvalidRequest(format!(
                "Import kind must be 'invoice' or 'payment', not '{other}'."
            ))),
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Invoice => "invoice",
            Self::Payment => "payment",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ImportSource<'a> {
    pub source_format: &'a str,
    pub extraction_method: Option<&'a str>,
    pub source_page_count: Option<i32>,
}

impl ImportSource<'static> {
    pub(crate) fn csv() -> Self {
        Self {
            source_format: "csv",
            extraction_method: None,
            source_page_count: None,
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/imports",
    tag = "imports",
    request_body(content = String, content_type = "multipart/form-data", description = "Multipart fields: kind, file, optional mapping JSON and date_format"),
    responses(
        (status = 201, body = ImportResponse),
        (status = 422, description = "CSV validation failed")
    )
)]
pub async fn create_import(
    State(state): State<AppState>,
    org: OrgContext,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<(StatusCode, Json<ImportResponse>), AppError> {
    org.require("imports.create")?;
    let mut multipart = multipart.map_err(|_| {
        AppError::InvalidRequest(
            "A valid multipart/form-data upload with kind and file fields is required.".to_string(),
        )
    })?;
    let mut kind: Option<String> = None;
    let mut file: Option<(String, Vec<u8>)> = None;
    let mut mapping: Option<ColumnMapping> = None;
    let mut date_format: Option<String> = None;
    let mut force_duplicate = false;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| AppError::InvalidRequest(format!("Malformed multipart upload: {error}")))?
    {
        let field_name = field.name().unwrap_or_default().to_string();
        match field_name.as_str() {
            "kind" => {
                kind = Some(field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!("Import kind could not be read: {error}"))
                })?);
            }
            "mapping" => {
                let text = field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!("Column mapping could not be read: {error}"))
                })?;
                if !text.trim().is_empty() {
                    mapping = Some(serde_json::from_str(&text).map_err(|error| {
                        AppError::InvalidRequest(format!("Column mapping JSON is invalid: {error}"))
                    })?);
                }
            }
            "date_format" => {
                let text = field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!("Date format could not be read: {error}"))
                })?;
                date_format = if text.trim().is_empty() {
                    None
                } else {
                    Some(text)
                };
            }
            "force_duplicate" => {
                let text = field.text().await.map_err(|error| {
                    AppError::InvalidRequest(format!(
                        "Duplicate confirmation could not be read: {error}"
                    ))
                })?;
                force_duplicate = matches!(text.trim(), "true" | "1" | "yes");
            }
            "file" => {
                if let Some(content_type) = field.content_type() {
                    if !is_csv_content_type(content_type) {
                        return Err(AppError::UnsupportedMediaType(format!(
                            "Unsupported file content type '{content_type}'. Upload a CSV file."
                        )));
                    }
                }

                let filename = field.file_name().unwrap_or("upload.csv").to_string();
                if !filename.to_ascii_lowercase().ends_with(".csv") {
                    return Err(AppError::UnsupportedMediaType(
                        "The uploaded file must have a .csv extension.".to_string(),
                    ));
                }

                let bytes = field.bytes().await.map_err(|error| {
                    AppError::InvalidRequest(format!(
                        "The uploaded file could not be read: {error}"
                    ))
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
        file.ok_or_else(|| AppError::InvalidRequest("A CSV file is required.".to_string()))?;
    let options = CsvImportOptions {
        mapping: mapping.clone().unwrap_or_default(),
        date_format,
        max_rows: state.max_csv_rows,
    };
    let mapping = mapping.unwrap_or_default();
    let file_hash = hex_hash(&bytes);

    if !force_duplicate {
        if let Some((existing_id, existing_filename, existing_created)) =
            sqlx::query_as::<_, (Uuid, String, DateTime<Utc>)>(
                "SELECT id, original_filename, created_at
                 FROM import_batches
                 WHERE organization_id = $1 AND kind = $2 AND file_hash = $3
                 ORDER BY created_at DESC
                 LIMIT 1",
            )
            .bind(org.organization_id)
            .bind(kind.as_str())
            .bind(&file_hash)
            .fetch_optional(&state.pool)
            .await?
        {
            return Err(AppError::Conflict {
                code: "duplicate_import",
                message:
                    "This identical CSV file has already been imported. Confirm to import it again."
                        .to_string(),
                details: Some(json!({
                    "existing_import_id": existing_id,
                    "existing_filename": existing_filename,
                    "existing_created_at": existing_created,
                })),
            });
        }
    }

    match kind {
        ImportKind::Invoice => {
            let parsed = parse_invoices_csv(Cursor::new(bytes), &options)?;
            reject_invalid(&parsed.errors, parsed.total_rows, parsed.records.len())?;
            let row = persist_invoices(
                &state,
                org.organization_id,
                &filename,
                &mapping,
                &file_hash,
                &parsed.records,
                ImportSource::csv(),
            )
            .await?;
            audit_import(&state, &org, &row).await?;
            Ok((StatusCode::CREATED, Json(ImportResponse::from(row))))
        }
        ImportKind::Payment => {
            let parsed = parse_payments_csv(Cursor::new(bytes), &options)?;
            reject_invalid(&parsed.errors, parsed.total_rows, parsed.records.len())?;
            let row = persist_payments(
                &state,
                org.organization_id,
                &filename,
                &mapping,
                &file_hash,
                &parsed.records,
                ImportSource::csv(),
            )
            .await?;
            audit_import(&state, &org, &row).await?;
            Ok((StatusCode::CREATED, Json(ImportResponse::from(row))))
        }
    }
}

pub(crate) async fn audit_import(
    state: &AppState,
    org: &OrgContext,
    row: &ImportBatchRow,
) -> Result<(), AppError> {
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "import.created",
            target_type: Some("import_batch"),
            target_id: Some(&row.id.to_string()),
            metadata: serde_json::json!({
                "kind": row.kind,
                "filename": row.original_filename,
                "row_count": row.row_count,
                "source_format": row.source_format,
                "extraction_method": row.extraction_method,
                "source_page_count": row.source_page_count
            }),
            event_key: Some(format!("import:{}", row.id)),
        },
    )
    .await?;
    Ok(())
}

pub(crate) async fn find_duplicate_import(
    state: &AppState,
    organization_id: Uuid,
    kind: ImportKind,
    file_hash: &str,
) -> Result<Option<(Uuid, String, DateTime<Utc>)>, sqlx::Error> {
    sqlx::query_as::<_, (Uuid, String, DateTime<Utc>)>(
        "SELECT id, original_filename, created_at
         FROM import_batches
         WHERE organization_id = $1 AND kind = $2 AND file_hash = $3
         ORDER BY created_at DESC
         LIMIT 1",
    )
    .bind(organization_id)
    .bind(kind.as_str())
    .bind(file_hash)
    .fetch_optional(&state.pool)
    .await
}


pub(crate) fn hex_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn is_csv_content_type(content_type: &str) -> bool {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    matches!(
        essence.as_str(),
        "text/csv"
            | "application/csv"
            | "application/vnd.ms-excel"
            | "text/plain"
            | "application/octet-stream"
    )
}

pub(crate) fn reject_invalid(
    errors: &[reconciliation_core::csv_import::CsvRowError],
    total_rows: usize,
    valid_rows: usize,
) -> Result<(), AppError> {
    if !errors.is_empty() {
        return Err(AppError::validation(
            format!(
                "The CSV contains {} validation error(s) across {} data rows. No records were imported.",
                errors.len(),
                total_rows
            ),
            errors.to_vec(),
        ));
    }
    if valid_rows == 0 {
        return Err(AppError::validation(
            "The CSV contains no data rows.".to_string(),
            Vec::new(),
        ));
    }
    Ok(())
}

pub(crate) async fn persist_invoices(
    state: &AppState,
    organization_id: Uuid,
    filename: &str,
    mapping: &ColumnMapping,
    file_hash: &str,
    records: &[InvoiceRecord],
    source: ImportSource<'_>,
) -> Result<ImportBatchRow, AppError> {
    let mut transaction = state.pool.begin().await?;
    let import_id = Uuid::new_v4();
    let row_count = i32::try_from(records.len())
        .map_err(|_| AppError::Internal("Row count exceeds the supported range.".to_string()))?;

    let row = sqlx::query_as::<_, ImportBatchRow>(
        "INSERT INTO import_batches
         (id, organization_id, kind, original_filename, row_count, column_mapping, file_hash,
          status, successful_rows, failed_rows, source_format, extraction_method, source_page_count)
         VALUES ($1, $2, 'invoice', $3, $4, $5, $6, 'completed', $4, 0, $7, $8, $9)
         RETURNING id, kind, original_filename, row_count, successful_rows,
                   failed_rows, status, file_hash, source_format, extraction_method,
                   source_page_count, created_at",
    )
    .bind(import_id)
    .bind(organization_id)
    .bind(filename)
    .bind(row_count)
    .bind(SqlJson(mapping.clone()))
    .bind(file_hash)
    .bind(source.source_format)
    .bind(source.extraction_method)
    .bind(source.source_page_count)
    .fetch_one(&mut *transaction)
    .await?;

    for record in records {
        let source_row = i32::try_from(record.source_row).map_err(|_| {
            AppError::Internal("Source row exceeds the supported range.".to_string())
        })?;
        sqlx::query(
            "INSERT INTO invoices
             (id, organization_id, import_id, source_row, invoice_number, supplier_name,
              invoice_date, due_date, amount, currency, purchase_order)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(Uuid::new_v4())
        .bind(organization_id)
        .bind(import_id)
        .bind(source_row)
        .bind(&record.invoice_number)
        .bind(&record.supplier_name)
        .bind(record.invoice_date)
        .bind(record.due_date)
        .bind(record.amount)
        .bind(&record.currency)
        .bind(&record.purchase_order)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(row)
}

pub(crate) async fn persist_payments(
    state: &AppState,
    organization_id: Uuid,
    filename: &str,
    mapping: &ColumnMapping,
    file_hash: &str,
    records: &[PaymentRecord],
    source: ImportSource<'_>,
) -> Result<ImportBatchRow, AppError> {
    let mut transaction = state.pool.begin().await?;
    let import_id = Uuid::new_v4();
    let row_count = i32::try_from(records.len())
        .map_err(|_| AppError::Internal("Row count exceeds the supported range.".to_string()))?;

    let row = sqlx::query_as::<_, ImportBatchRow>(
        "INSERT INTO import_batches
         (id, organization_id, kind, original_filename, row_count, column_mapping, file_hash,
          status, successful_rows, failed_rows, source_format, extraction_method, source_page_count)
         VALUES ($1, $2, 'payment', $3, $4, $5, $6, 'completed', $4, 0, $7, $8, $9)
         RETURNING id, kind, original_filename, row_count, successful_rows,
                   failed_rows, status, file_hash, source_format, extraction_method,
                   source_page_count, created_at",
    )
    .bind(import_id)
    .bind(organization_id)
    .bind(filename)
    .bind(row_count)
    .bind(SqlJson(mapping.clone()))
    .bind(file_hash)
    .bind(source.source_format)
    .bind(source.extraction_method)
    .bind(source.source_page_count)
    .fetch_one(&mut *transaction)
    .await?;

    for record in records {
        let source_row = i32::try_from(record.source_row).map_err(|_| {
            AppError::Internal("Source row exceeds the supported range.".to_string())
        })?;
        sqlx::query(
            "INSERT INTO payments
             (id, organization_id, import_id, source_row, payment_reference, supplier_name,
              payment_date, amount, currency, invoice_reference)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(Uuid::new_v4())
        .bind(organization_id)
        .bind(import_id)
        .bind(source_row)
        .bind(&record.payment_reference)
        .bind(&record.supplier_name)
        .bind(record.payment_date)
        .bind(record.amount)
        .bind(&record.currency)
        .bind(&record.invoice_reference)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(row)
}

impl From<ImportBatchRow> for ImportResponse {
    fn from(row: ImportBatchRow) -> Self {
        Self {
            id: row.id,
            kind: row.kind,
            original_filename: row.original_filename,
            row_count: row.row_count,
            successful_rows: row.successful_rows,
            failed_rows: row.failed_rows,
            status: row.status,
            file_hash: row.file_hash,
            source_format: row.source_format,
            extraction_method: row.extraction_method,
            source_page_count: row.source_page_count,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ImportListQuery {
    pub kind: Option<String>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportHistoryItem {
    pub id: Uuid,
    pub kind: String,
    pub original_filename: String,
    pub row_count: i32,
    pub successful_rows: i32,
    pub failed_rows: i32,
    pub status: String,
    pub source_format: String,
    pub extraction_method: Option<String>,
    pub source_page_count: Option<i32>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportHistoryResponse {
    pub items: Vec<ImportHistoryItem>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

#[utoipa::path(
    get,
    path = "/api/v1/imports",
    tag = "imports",
    params(ImportListQuery),
    responses((status = 200, body = ImportHistoryResponse))
)]
pub async fn list_imports(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<ImportListQuery>,
) -> Result<Json<ImportHistoryResponse>, AppError> {
    org.require("imports.read")?;
    let kind = query
        .kind
        .as_deref()
        .map(ImportKind::parse)
        .transpose()?
        .map(ImportKind::as_str);
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(25).clamp(1, 100);
    let offset = (page - 1) * page_size;

    let total = sqlx::query_scalar::<_, i64>(
        "SELECT count(*)::bigint FROM import_batches
         WHERE organization_id = $1 AND ($2::text IS NULL OR kind = $2)",
    )
    .bind(org.organization_id)
    .bind(kind)
    .fetch_one(&state.pool)
    .await?;

    let rows = sqlx::query_as::<_, ImportBatchRow>(
        "SELECT id, kind, original_filename, row_count, successful_rows,
                failed_rows, status, file_hash, source_format, extraction_method,
                source_page_count, created_at
         FROM import_batches
         WHERE organization_id = $1 AND ($2::text IS NULL OR kind = $2)
         ORDER BY created_at DESC, id
         LIMIT $3 OFFSET $4",
    )
    .bind(org.organization_id)
    .bind(kind)
    .bind(page_size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(ImportHistoryResponse {
        items: rows
            .into_iter()
            .map(|row| ImportHistoryItem {
                id: row.id,
                kind: row.kind,
                original_filename: row.original_filename,
                row_count: row.row_count,
                successful_rows: row.successful_rows,
                failed_rows: row.failed_rows,
                status: row.status,
                source_format: row.source_format,
                extraction_method: row.extraction_method,
                source_page_count: row.source_page_count,
                created_at: row.created_at,
            })
            .collect(),
        total,
        page,
        page_size,
    }))
}
