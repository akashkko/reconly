use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, HeaderValue, Request, StatusCode};
use http_body_util::BodyExt;
use reconly_api::auth::AuthState;
use reconly_api::pdf::{ExtractionMethod, PdfEngine, PdfError, PdfExtraction, PdfInput, PdfLimits};
use reconly_api::{app, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

struct StubPdfEngine;

impl PdfEngine for StubPdfEngine {
    fn extract(&self, _input: &PdfInput, _limits: &PdfLimits) -> Result<PdfExtraction, PdfError> {
        Ok(PdfExtraction {
            page_count: 1,
            method: ExtractionMethod::Text,
            pages: vec![
                "Supplier: Acme Sdn Bhd\nInvoice No: INV-1\nInvoice Date: 2026-01-15\nTotal: MYR 100.00\n"
                    .to_string(),
            ],
            warnings: Vec::new(),
        })
    }
}

fn state(pool: PgPool, with_engine: bool) -> AppState {
    AppState {
        pool,
        max_upload_bytes: 1024 * 1024,
        max_csv_rows: 1_000,
        cors_allowed_origins: vec![HeaderValue::from_static("http://localhost:5173")],
        auth: AuthState::test(),
        pdf_engine: with_engine.then(|| Arc::new(StubPdfEngine) as Arc<dyn PdfEngine>),
        pdf_limits: PdfLimits::defaults(),
    }
}

fn push_field(body: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
        .as_bytes(),
    );
}

fn preview_body(kind: &str) -> (String, Vec<u8>) {
    let boundary = "reconly-pdf-boundary";
    let mut body = Vec::new();
    push_field(&mut body, boundary, "kind", kind);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"invoice.pdf\"\r\nContent-Type: application/pdf\r\n\r\n%PDF-1.7 test\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn confirm_body(kind: &str, rows: Value) -> (String, Vec<u8>) {
    let boundary = "reconly-pdf-confirm-boundary";
    let mut body = Vec::new();
    push_field(&mut body, boundary, "kind", kind);
    push_field(&mut body, boundary, "extraction_method", "text");
    push_field(&mut body, boundary, "rows", &rows.to_string());
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"invoice.pdf\"\r\nContent-Type: application/pdf\r\n\r\n%PDF-1.7 test\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

async fn request_json(
    state: AppState,
    uri: &str,
    content_type: String,
    body: Vec<u8>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .expect("request");
    let response = app(state).oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn preview_returns_rows_without_persisting(pool: PgPool) {
    let (content_type, body) = preview_body("invoice");
    let (status, response) = request_json(
        state(pool.clone(), true),
        "/api/v1/imports/pdf/preview",
        content_type,
        body,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {response}");
    assert_eq!(response["kind"], "invoice");
    assert_eq!(response["page_count"], 1);
    assert_eq!(response["extraction_method"], "text");
    assert_eq!(response["rows"][0]["invoice_number"], "INV-1");
    assert_eq!(response["rows"][0]["supplier_name"], "Acme Sdn Bhd");
    assert_eq!(response["rows"][0]["amount"], "100.00");

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM import_batches")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn confirm_persists_pdf_metadata_and_detects_duplicates(pool: PgPool) {
    let rows = json!([{
        "row_index": 0,
        "source_page": 1,
        "invoice_number": "INV-1",
        "supplier_name": "Acme Sdn Bhd",
        "invoice_date": "2026-01-15",
        "due_date": null,
        "amount": "100.00",
        "currency": "MYR",
        "purchase_order": null
    }]);
    let (content_type, body) = confirm_body("invoice", rows);
    let (status, response) = request_json(
        state(pool.clone(), true),
        "/api/v1/imports/pdf",
        content_type,
        body,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {response}");
    assert_eq!(response["source_format"], "pdf");
    assert_eq!(response["extraction_method"], "text");
    assert_eq!(response["source_page_count"], 1);

    let import_id =
        uuid::Uuid::parse_str(response["id"].as_str().expect("id")).expect("valid import id");
    let metadata: (String, Option<String>, Option<i32>) = sqlx::query_as(
        "SELECT source_format, extraction_method, source_page_count
         FROM import_batches
         WHERE id = $1",
    )
    .bind(import_id)
    .fetch_one(&pool)
    .await
    .expect("metadata");
    assert_eq!(
        metadata,
        ("pdf".to_string(), Some("text".to_string()), Some(1))
    );

    let (content_type, body) = preview_body("invoice");
    let (preview_status, preview) = request_json(
        state(pool, true),
        "/api/v1/imports/pdf/preview",
        content_type,
        body,
    )
    .await;
    assert_eq!(preview_status, StatusCode::OK);
    assert_eq!(preview["duplicate"], true);
}

#[sqlx::test(migrations = "../../migrations")]
async fn preview_requires_a_configured_engine(pool: PgPool) {
    let (content_type, body) = preview_body("invoice");
    let (status, response) = request_json(
        state(pool, false),
        "/api/v1/imports/pdf/preview",
        content_type,
        body,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response["error"]["code"], "service_unavailable");
}

#[sqlx::test(migrations = "../../migrations")]
async fn confirm_rejects_invalid_reviewed_rows(pool: PgPool) {
    let rows = json!([{
        "invoice_number": "INV-1",
        "supplier_name": "Acme Sdn Bhd",
        "invoice_date": "2026-01-15",
        "amount": "not-a-number",
        "currency": "MYR"
    }]);
    let (content_type, body) = confirm_body("invoice", rows);
    let (status, response) = request_json(
        state(pool.clone(), true),
        "/api/v1/imports/pdf",
        content_type,
        body,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(response["error"]["code"], "validation_failed");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM import_batches")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
}
