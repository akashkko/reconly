use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use reconly_api::{app, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

fn test_state(pool: PgPool, max_csv_rows: usize) -> AppState {
    AppState {
        pool,
        max_upload_bytes: 1024 * 1024,
        max_csv_rows,
        cors_origin: "http://localhost:5173".to_string(),
    }
}

async fn response_json(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("JSON response")
}

fn push_field(body: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
        .as_bytes(),
    );
}

fn multipart_body(
    kind: &str,
    filename: &str,
    csv: &str,
    mapping: Option<&str>,
) -> (String, Vec<u8>) {
    let boundary = "reconly-test-boundary";
    let mut body = Vec::new();
    push_field(&mut body, boundary, "kind", kind);
    if let Some(mapping) = mapping {
        push_field(&mut body, boundary, "mapping", mapping);
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: text/csv\r\n\r\n{csv}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

async fn upload(
    pool: &PgPool,
    kind: &str,
    filename: &str,
    csv: &str,
    mapping: Option<&str>,
) -> (StatusCode, Value) {
    let (content_type, body) = multipart_body(kind, filename, csv, mapping);
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/imports")
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .expect("request");
    let response = app(test_state(pool.clone(), 1_000))
        .oneshot(request)
        .await
        .expect("response");
    let status = response.status();
    (status, response_json(response).await)
}

async fn create_reconciliation(
    pool: &PgPool,
    invoice_import_id: &str,
    payment_import_id: &str,
    tolerance: Option<&str>,
) -> (StatusCode, Value) {
    let mut payload = json!({
        "invoice_import_id": invoice_import_id,
        "payment_import_id": payment_import_id,
        "date_window_days": 7
    });
    if let Some(tolerance) = tolerance {
        payload["amount_tolerance"] = json!(tolerance);
    }
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/reconciliations")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(payload.to_string()))
        .expect("request");
    let response = app(test_state(pool.clone(), 1_000))
        .oneshot(request)
        .await
        .expect("response");
    let status = response.status();
    (status, response_json(response).await)
}

const INVOICES: &str = concat!(
    "invoice_number,supplier_name,invoice_date,due_date,amount,currency,purchase_order\n",
    "INV-1001,Acme Sdn Bhd,2026-01-02,2026-02-01,5200.00,MYR,PO-1001\n",
    "INV-1002,Beta Sdn Bhd,2026-01-03,2026-02-02,3100.00,MYR,PO-1002\n"
);

const PAYMENTS: &str = concat!(
    "payment_reference,supplier_name,payment_date,amount,currency,invoice_reference\n",
    "PAY-2001,Acme Sdn Bhd,2026-01-04,5200.00,MYR,INV-1001\n"
);

#[sqlx::test(migrations = "../../migrations")]
async fn health_returns_ok(pool: PgPool) {
    let response = app(test_state(pool, 1_000))
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
    let body = response_json(response).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn invoice_upload_persists_validated_records(pool: PgPool) {
    let (status, body) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;

    assert_eq!(status, StatusCode::CREATED, "body: {body}");
    assert_eq!(body["kind"], "invoice");
    assert_eq!(body["row_count"], 2);
    assert_eq!(body["original_filename"], "invoices.csv");

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM invoices")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count, 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn invalid_csv_returns_row_level_errors_and_persists_nothing(pool: PgPool) {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-1001,Acme Sdn Bhd,31/02/2026,abc,MYR\n"
    );

    let (status, body) = upload(&pool, "invoice", "invoices.csv", csv, None).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "body: {body}");
    assert_eq!(body["error"]["code"], "validation_failed");
    let errors = body["error"]["details"]["errors"]
        .as_array()
        .expect("validation errors");
    assert!(errors.len() >= 2, "errors: {errors:?}");

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM import_batches")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn custom_column_mapping_is_applied(pool: PgPool) {
    let csv = concat!(
        "Vendor,Invoice No,Date,Total,CCY\n",
        "Acme Sdn Bhd,INV-9001,03/01/2026,99.50,MYR\n"
    );
    let mapping = r#"{"invoice_number":"Invoice No","supplier_name":"Vendor","invoice_date":"Date","amount":"Total","currency":"CCY"}"#;

    let (status, body) = upload(&pool, "invoice", "invoices.csv", csv, Some(mapping)).await;

    assert_eq!(status, StatusCode::CREATED, "body: {body}");
    assert_eq!(body["row_count"], 1);

    let number: String = sqlx::query_scalar("SELECT invoice_number FROM invoices")
        .fetch_one(&pool)
        .await
        .expect("invoice");
    assert_eq!(number, "INV-9001");
}

#[sqlx::test(migrations = "../../migrations")]
async fn reconciliation_flow_persists_history_and_exports_csv(pool: PgPool) {
    let (invoice_status, invoice) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    assert_eq!(invoice_status, StatusCode::CREATED, "invoice: {invoice}");
    let (payment_status, payment) = upload(&pool, "payment", "payments.csv", PAYMENTS, None).await;
    assert_eq!(payment_status, StatusCode::CREATED, "payment: {payment}");

    let invoice_id = invoice["id"].as_str().expect("invoice id");
    let payment_id = payment["id"].as_str().expect("payment id");
    let (status, created) =
        create_reconciliation(&pool, invoice_id, payment_id, Some("0.00")).await;

    assert_eq!(status, StatusCode::CREATED, "body: {created}");
    assert_eq!(created["summary"]["matched"], 1);
    assert_eq!(created["summary"]["missing_payments"], 1);
    assert_eq!(created["summary"]["matched_by_currency"]["MYR"], "5200.00");
    assert_eq!(created["results"].as_array().expect("results").len(), 2);

    let reconciliation_id = created["id"].as_str().expect("reconciliation id");

    let detail_response = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/reconciliations/{reconciliation_id}"))
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(detail_response.status(), StatusCode::OK);
    let detail = response_json(detail_response).await;
    assert_eq!(detail["config"]["date_window_days"], 7);

    let list_response = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .uri("/api/v1/reconciliations")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(list_response.status(), StatusCode::OK);
    let list = response_json(list_response).await;
    assert_eq!(list["items"].as_array().expect("items").len(), 1);

    let export_response = app(test_state(pool, 1_000))
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/reconciliations/{reconciliation_id}/export.csv"
                ))
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(export_response.status(), StatusCode::OK);
    assert!(export_response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .starts_with("text/csv"));
    let bytes = export_response
        .into_body()
        .collect()
        .await
        .expect("export body")
        .to_bytes();
    let csv = String::from_utf8(bytes.to_vec()).expect("utf8 export");
    assert!(csv.contains("matched"));
    assert!(csv.contains("missing_payment"));
    assert!(csv.contains("MYR"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn export_escapes_spreadsheet_formulas(pool: PgPool) {
    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-3001,=SUM(A1:A2),2026-01-01,10.00,MYR\n"
    );
    let (_, invoice) = upload(&pool, "invoice", "invoices.csv", csv, None).await;
    let (_, payment) = upload(&pool, "payment", "payments.csv", PAYMENTS, None).await;

    let (status, created) = create_reconciliation(
        &pool,
        invoice["id"].as_str().expect("invoice id"),
        payment["id"].as_str().expect("payment id"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {created}");

    let id = created["id"].as_str().expect("reconciliation id");
    let export_response = app(test_state(pool, 1_000))
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/reconciliations/{id}/export.csv"))
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let bytes = export_response
        .into_body()
        .collect()
        .await
        .expect("export body")
        .to_bytes();
    let csv = String::from_utf8(bytes.to_vec()).expect("utf8 export");
    assert!(csv.contains("'=SUM(A1:A2)"), "csv: {csv}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn rejects_wrong_import_kind_and_bad_tolerance(pool: PgPool) {
    let (_, invoice) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    let id = invoice["id"].as_str().expect("invoice id");

    let (status, body) = create_reconciliation(&pool, id, id, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");
    assert!(body["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .contains("payment import"));

    let (status, body) = create_reconciliation(&pool, id, id, Some("0.001")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");
    assert!(body["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .contains("two decimal places"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn rejects_non_csv_uploads_and_excess_rows(pool: PgPool) {
    let (status, body) = upload(&pool, "invoice", "invoices.txt", INVOICES, None).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "body: {body}");

    let csv = concat!(
        "invoice_number,supplier_name,invoice_date,amount,currency\n",
        "INV-1,Acme,2026-01-01,10.00,MYR\n",
        "INV-2,Acme,2026-01-01,10.00,MYR\n"
    );
    let (content_type, multipart) = multipart_body("invoice", "invoices.csv", csv, None);
    let response = app(test_state(pool, 1))
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/imports")
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(multipart))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test(migrations = "../../migrations")]
async fn missing_reconciliation_returns_404(pool: PgPool) {
    let response = app(test_state(pool, 1_000))
        .oneshot(
            Request::builder()
                .uri("/api/v1/reconciliations/00000000-0000-0000-0000-000000000000")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
