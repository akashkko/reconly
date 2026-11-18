use axum::body::Body;
use axum::http::{header, HeaderValue, Method, Request, StatusCode};
use http_body_util::BodyExt;
use reconly_api::{app, auth::AuthState, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

fn test_state(pool: PgPool, max_csv_rows: usize) -> AppState {
    AppState {
        pool,
        max_upload_bytes: 1024 * 1024,
        max_csv_rows,
        cors_allowed_origins: vec![HeaderValue::from_static("http://localhost:5173")],
        auth: AuthState::test(),
        pdf_engine: None,
        pdf_limits: reconly_api::pdf::PdfLimits::defaults(),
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
async fn import_history_exposes_csv_source_metadata(pool: PgPool) {
    let (status, invoice) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    assert_eq!(status, StatusCode::CREATED, "body: {invoice}");
    assert_eq!(invoice["source_format"], "csv");
    assert!(invoice["extraction_method"].is_null());
    assert!(invoice["source_page_count"].is_null());

    let response = app(test_state(pool, 1_000))
        .oneshot(
            Request::builder()
                .uri("/api/v1/imports")
                .header(header::ACCEPT, "application/json")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let history = response_json(response).await;
    assert_eq!(history["items"][0]["source_format"], "csv");
    assert!(history["items"][0]["extraction_method"].is_null());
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

async fn get_json(pool: &PgPool, uri: &str) -> (StatusCode, Value) {
    let response = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    (status, response_json(response).await)
}

const USD_INVOICES: &str = concat!(
    "invoice_number,supplier_name,invoice_date,due_date,amount,currency,purchase_order\n",
    "USD-001,Acme Sdn Bhd,2026-01-02,2026-02-01,500.00,USD,PO-USD-1\n"
);

const USD_PAYMENTS: &str = concat!(
    "payment_reference,supplier_name,payment_date,amount,currency,invoice_reference\n",
    "PAY-USD-1,Acme Sdn Bhd,2026-01-03,500.00,USD,USD-001\n"
);

#[sqlx::test(migrations = "../../migrations")]
async fn readiness_checks_the_database(pool: PgPool) {
    let response = app(test_state(pool, 1_000))
        .oneshot(
            Request::builder()
                .uri("/ready")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let body = response_json(response).await;
    assert_eq!(body["status"], "ready");
}

#[sqlx::test(migrations = "../../migrations")]
async fn cors_allows_only_configured_origins(pool: PgPool) {
    let allowed = Request::builder()
        .uri("/health")
        .header(header::ORIGIN, "http://localhost:5173")
        .body(Body::empty())
        .expect("request");
    let response = app(test_state(pool.clone(), 1_000))
        .oneshot(allowed)
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("http://localhost:5173")
    );

    let denied = Request::builder()
        .uri("/health")
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::empty())
        .expect("request");
    let response = app(test_state(pool, 1_000))
        .oneshot(denied)
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn cors_preflight_allows_write_methods(pool: PgPool) {
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/v1/exceptions/00000000-0000-0000-0000-000000000000/status")
        .header(header::ORIGIN, "http://localhost:5173")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "PATCH")
        .body(Body::empty())
        .expect("request");
    let response = app(test_state(pool, 1_000))
        .oneshot(request)
        .await
        .expect("response");

    assert!(response.status().is_success());
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|value| value.to_str().ok()),
        Some("http://localhost:5173")
    );
    let methods = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_METHODS)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    for method in ["GET", "POST", "PATCH", "PUT", "DELETE"] {
        assert!(methods.contains(method), "missing {method} in {methods}");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn analytics_empty_state_returns_zeroes_and_no_false_history(pool: PgPool) {
    let today = chrono::Utc::now().date_naive();
    let uri = format!("/api/v1/analytics?from={today}&to={today}&currency=MYR");
    let (status, body) = get_json(&pool, &uri).await;

    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["totals"]["runs"], 0);
    assert_eq!(body["totals"]["matched"], 0);
    assert_eq!(body["totals"]["exceptions"], 0);
    assert_eq!(body["matched_value"]["total"], "0.00");
    assert_eq!(body["matched_value"]["currency"], "MYR");
    assert_eq!(body["sufficient_history"], false);
    assert_eq!(
        body["status_breakdown"].as_array().expect("statuses").len(),
        10
    );
    assert_eq!(body["activity"].as_array().expect("activity").len(), 0);

    let (findings_status, findings) = get_json(
        &pool,
        &format!("/api/v1/findings?from={today}&to={today}&currency=MYR"),
    )
    .await;
    assert_eq!(findings_status, StatusCode::OK);
    assert_eq!(findings["total"], 0);
    assert_eq!(findings["items"].as_array().expect("items").len(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn analytics_isolates_currencies_and_powers_findings_filters(pool: PgPool) {
    let today = chrono::Utc::now().date_naive();
    let (_, myr_invoice) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    let (_, myr_payment) = upload(&pool, "payment", "payments.csv", PAYMENTS, None).await;
    let (_, usd_invoice) = upload(&pool, "invoice", "usd-invoices.csv", USD_INVOICES, None).await;
    let (_, usd_payment) = upload(&pool, "payment", "usd-payments.csv", USD_PAYMENTS, None).await;

    let (_, myr_run) = create_reconciliation(
        &pool,
        myr_invoice["id"].as_str().expect("myr invoice id"),
        myr_payment["id"].as_str().expect("myr payment id"),
        None,
    )
    .await;
    let (_, usd_run) = create_reconciliation(
        &pool,
        usd_invoice["id"].as_str().expect("usd invoice id"),
        usd_payment["id"].as_str().expect("usd payment id"),
        None,
    )
    .await;
    assert_eq!(myr_run["summary"]["matched"], 1);
    assert_eq!(usd_run["summary"]["matched"], 1);

    let (status, myr) = get_json(
        &pool,
        &format!("/api/v1/analytics?from={today}&to={today}&currency=MYR"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {myr}");
    assert_eq!(myr["totals"]["matched"], 1);
    assert_eq!(myr["totals"]["exceptions"], 1);
    assert_eq!(myr["matched_value"]["total"], "5200.00");
    assert_eq!(myr["activity"][0]["matched"], 1);
    assert_eq!(myr["activity"][0]["exceptions"], 1);
    assert_eq!(myr["monthly_performance"][0]["matched_value"], "5200.00");
    assert_eq!(myr["monthly_performance"][0]["unmatched_value"], "3100.00");

    let missing_exposure = myr["outstanding_exposure"]
        .as_array()
        .expect("exposure")
        .iter()
        .find(|entry| entry["status"] == "missing_payment")
        .expect("missing exposure");
    assert_eq!(missing_exposure["amount"], "3100.00");

    let (_, usd) = get_json(
        &pool,
        &format!("/api/v1/analytics?from={today}&to={today}&currency=USD"),
    )
    .await;
    assert_eq!(usd["totals"]["matched"], 1);
    assert_eq!(usd["totals"]["exceptions"], 0);
    assert_eq!(usd["matched_value"]["total"], "500.00");
    assert_eq!(usd["activity"][0]["matched"], 1);
    assert_eq!(usd["activity"][0]["exceptions"], 0);
    assert_eq!(usd["monthly_performance"][0]["matched_value"], "500.00");
    assert_eq!(usd["monthly_performance"][0]["unmatched_value"], "0.00");

    let (findings_status, missing_findings) = get_json(
        &pool,
        &format!("/api/v1/findings?from={today}&to={today}&currency=MYR&status=missing_payment"),
    )
    .await;
    assert_eq!(findings_status, StatusCode::OK);
    assert_eq!(missing_findings["total"], 1);
    assert_eq!(missing_findings["items"][0]["currency"], "MYR");
    assert_eq!(
        missing_findings["items"][0]["reconciliation_id"],
        myr_run["id"]
    );

    let (_, exception_findings) = get_json(
        &pool,
        &format!("/api/v1/findings?from={today}&to={today}&currency=MYR&group=exception"),
    )
    .await;
    assert_eq!(exception_findings["total"], 1);

    let (_, usd_findings) = get_json(
        &pool,
        &format!("/api/v1/findings?from={today}&to={today}&currency=USD&group=matched"),
    )
    .await;
    assert_eq!(usd_findings["total"], 1);
    assert_eq!(usd_findings["items"][0]["currency"], "USD");
}

#[sqlx::test(migrations = "../../migrations")]
async fn analytics_buckets_monthly_performance_from_run_dates(pool: PgPool) {
    let (_, invoice) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    let (_, payment) = upload(&pool, "payment", "payments.csv", PAYMENTS, None).await;
    let invoice_id = invoice["id"].as_str().expect("invoice id");
    let payment_id = payment["id"].as_str().expect("payment id");

    let (_, january_run) = create_reconciliation(&pool, invoice_id, payment_id, None).await;
    let (_, february_run) = create_reconciliation(&pool, invoice_id, payment_id, None).await;
    let january_id = uuid::Uuid::parse_str(january_run["id"].as_str().expect("jan id"))
        .expect("valid january id");
    let february_id = uuid::Uuid::parse_str(february_run["id"].as_str().expect("feb id"))
        .expect("valid february id");

    let january = chrono::DateTime::parse_from_rfc3339("2026-01-15T10:00:00Z")
        .expect("january timestamp")
        .with_timezone(&chrono::Utc);
    let february = chrono::DateTime::parse_from_rfc3339("2026-02-15T10:00:00Z")
        .expect("february timestamp")
        .with_timezone(&chrono::Utc);
    sqlx::query("UPDATE reconciliations SET created_at = $1 WHERE id = $2")
        .bind(january)
        .bind(january_id)
        .execute(&pool)
        .await
        .expect("update january");
    sqlx::query("UPDATE reconciliations SET created_at = $1 WHERE id = $2")
        .bind(february)
        .bind(february_id)
        .execute(&pool)
        .await
        .expect("update february");

    let (status, body) = get_json(
        &pool,
        "/api/v1/analytics?from=2026-01-01&to=2026-02-28&currency=MYR",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["totals"]["runs"], 2);
    assert_eq!(body["matched_value"]["total"], "10400.00");
    assert_eq!(body["sufficient_history"], true);

    let monthly = body["monthly_performance"]
        .as_array()
        .expect("monthly performance");
    assert_eq!(monthly.len(), 2);
    assert_eq!(monthly[0]["month"], "2026-01-01");
    assert_eq!(monthly[0]["matched"], 1);
    assert_eq!(monthly[0]["exceptions"], 1);
    assert_eq!(monthly[0]["matched_value"], "5200.00");
    assert_eq!(monthly[0]["unmatched_value"], "3100.00");
    assert_eq!(monthly[1]["month"], "2026-02-01");
    assert_eq!(monthly[1]["matched"], 1);
    assert_eq!(monthly[1]["exceptions"], 1);
    assert_eq!(monthly[1]["matched_value"], "5200.00");
    assert_eq!(monthly[1]["unmatched_value"], "3100.00");

    let activity = body["activity"].as_array().expect("activity");
    assert_eq!(activity.len(), 2);
    let january_bucket = activity
        .iter()
        .find(|entry| entry["bucket"] == "2026-01-15")
        .expect("january bucket");
    assert_eq!(january_bucket["matched"], 1);
    assert_eq!(january_bucket["exceptions"], 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn analytics_rejects_unsupported_currency_and_invalid_ranges(pool: PgPool) {
    let (status, body) = get_json(
        &pool,
        "/api/v1/analytics?from=2026-01-01&to=2026-01-02&currency=ABC",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");

    let (status, body) = get_json(&pool, "/api/v1/analytics?from=2026-02-01&to=2026-01-01").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {body}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn malformed_http_inputs_use_the_json_error_envelope(pool: PgPool) {
    let bad_json = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/reconciliations")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(bad_json.status(), StatusCode::BAD_REQUEST);
    assert!(bad_json
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .starts_with("application/json"));
    let bad_json_body = response_json(bad_json).await;
    assert_eq!(bad_json_body["error"]["code"], "invalid_request");

    let bad_uuid = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .uri("/api/v1/reconciliations/not-a-uuid")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(bad_uuid.status(), StatusCode::BAD_REQUEST);
    let bad_uuid_body = response_json(bad_uuid).await;
    assert_eq!(bad_uuid_body["error"]["code"], "invalid_request");

    let bad_multipart = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/imports")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(bad_multipart.status(), StatusCode::BAD_REQUEST);
    let bad_multipart_body = response_json(bad_multipart).await;
    assert_eq!(bad_multipart_body["error"]["code"], "invalid_request");

    let (status, body) = upload(
        &pool,
        "invoice",
        "invoices.csv",
        "invoice_number,supplier_name\nINV-1,Acme\n",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "body: {body}");
    assert_eq!(body["error"]["code"], "validation_failed");
}

async fn send_json(pool: &PgPool, method: &str, uri: &str, payload: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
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

async fn get_bytes(pool: &PgPool, uri: &str) -> (StatusCode, String, Vec<u8>) {
    let response = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body")
        .to_bytes()
        .to_vec();
    (status, content_type, bytes)
}

async fn seed_reconciliation(pool: &PgPool) -> (String, String) {
    let (invoice_status, invoice) = upload(pool, "invoice", "invoices.csv", INVOICES, None).await;
    assert_eq!(invoice_status, StatusCode::CREATED, "body: {invoice}");
    let (payment_status, payment) = upload(pool, "payment", "payments.csv", PAYMENTS, None).await;
    assert_eq!(payment_status, StatusCode::CREATED, "body: {payment}");
    let invoice_id = invoice["id"].as_str().expect("invoice id");
    let payment_id = payment["id"].as_str().expect("payment id");
    let (status, detail) = create_reconciliation(pool, invoice_id, payment_id, Some("0.00")).await;
    assert_eq!(status, StatusCode::CREATED, "body: {detail}");
    (
        detail["id"]
            .as_str()
            .expect("reconciliation id")
            .to_string(),
        invoice_id.to_string(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn search_and_record_detail_cover_invoices_exceptions_and_currency(pool: PgPool) {
    let (_, _) = seed_reconciliation(&pool).await;

    let (status, search) = get_json(&pool, "/api/v1/search?q=INV-1001&types=invoice").await;
    assert_eq!(status, StatusCode::OK, "body: {search}");
    assert!(search["total"].as_i64().unwrap_or_default() >= 1);
    let item = &search["items"][0];
    assert_eq!(item["record_type"], "invoice");
    assert_eq!(item["reference"], "INV-1001");
    assert_eq!(item["currency"], "MYR");

    let invoice_id = item["id"].as_str().expect("invoice id");
    let (status, record) = get_json(&pool, &format!("/api/v1/records/invoice/{invoice_id}")).await;
    assert_eq!(status, StatusCode::OK, "body: {record}");
    assert_eq!(record["invoice"]["invoice_number"], "INV-1001");
    assert_eq!(record["invoice"]["currency"], "MYR");
    assert!(!record["related_results"].as_array().unwrap().is_empty());

    let (status, exceptions) = get_json(&pool, "/api/v1/search?types=exception").await;
    assert_eq!(status, StatusCode::OK, "body: {exceptions}");
    assert!(exceptions["total"].as_i64().unwrap_or_default() >= 1);
    assert_eq!(exceptions["items"][0]["record_type"], "exception");
}

#[sqlx::test(migrations = "../../migrations")]
async fn exception_workflow_records_notes_and_status_history(pool: PgPool) {
    let (_, _) = seed_reconciliation(&pool).await;
    let (status, list) = get_json(&pool, "/api/v1/exceptions?page_size=10").await;
    assert_eq!(status, StatusCode::OK, "body: {list}");
    assert!(list["total"].as_i64().unwrap_or_default() >= 1);
    let period = list["items"][0]["period_label"]
        .as_str()
        .expect("period label");
    let (status, by_period) = get_json(
        &pool,
        &format!("/api/v1/exceptions?period={period}&status=open"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {by_period}");
    assert!(by_period["total"].as_i64().unwrap_or_default() >= 1);
    let id = list["items"][0]["id"].as_str().expect("exception id");

    let (status, note) = send_json(
        &pool,
        "POST",
        &format!("/api/v1/exceptions/{id}/notes"),
        json!({"body": "Checking the payment advice."}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {note}");
    assert_eq!(note["body"], "Checking the payment advice.");

    let (status, updated) = send_json(
        &pool,
        "PATCH",
        &format!("/api/v1/exceptions/{id}/status"),
        json!({"status": "under_investigation", "note": "Reviewing documents."}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {updated}");
    assert_eq!(updated["status"], "under_investigation");
    assert!(updated["history"].as_array().unwrap().len() >= 2);
    assert_eq!(updated["notes"].as_array().unwrap().len(), 1);

    let (status, invalid) = send_json(
        &pool,
        "PATCH",
        &format!("/api/v1/exceptions/{id}/status"),
        json!({"status": "open"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {invalid}");
    assert_eq!(invalid["status"], "open");
}

#[sqlx::test(migrations = "../../migrations")]
async fn duplicate_imports_and_templates_are_managed(pool: PgPool) {
    let (status, first) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    assert_eq!(status, StatusCode::CREATED, "body: {first}");
    let (status, duplicate) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    assert_eq!(status, StatusCode::CONFLICT, "body: {duplicate}");
    assert_eq!(duplicate["error"]["code"], "duplicate_import");

    let mapping = json!({
        "invoice_number": "invoice_number",
        "supplier_name": "supplier_name",
        "invoice_date": "invoice_date",
        "due_date": "due_date",
        "amount": "amount",
        "currency": "currency",
        "purchase_order": "purchase_order"
    });
    let (status, created) = send_json(
        &pool,
        "POST",
        "/api/v1/import-templates",
        json!({"name": "Monthly invoices", "kind": "invoice", "column_mapping": mapping}),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {created}");
    let template_id = created["id"].as_str().expect("template id");

    let (status, templates) = get_json(&pool, "/api/v1/import-templates?kind=invoice").await;
    assert_eq!(status, StatusCode::OK, "body: {templates}");
    assert_eq!(templates.as_array().unwrap().len(), 1);

    let (status, updated) = send_json(
        &pool,
        "PUT",
        &format!("/api/v1/import-templates/{template_id}"),
        json!({"name": "Monthly invoice mapping", "column_mapping": mapping, "date_format": "%d/%m/%Y"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {updated}");
    assert_eq!(updated["name"], "Monthly invoice mapping");

    let response = app(test_state(pool.clone(), 1_000))
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/import-templates/{template_id}"))
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../../migrations")]
async fn reports_and_comparisons_generate_all_formats(pool: PgPool) {
    let (reconciliation_id, _) = seed_reconciliation(&pool).await;
    let (status, second) = create_reconciliation(
        &pool,
        "00000000-0000-0000-0000-000000000000",
        "00000000-0000-0000-0000-000000000000",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "body: {second}");

    let (status, content_type, body) = get_bytes(
        &pool,
        &format!("/api/v1/reconciliations/{reconciliation_id}/report?format=csv&type=summary&currency=MYR"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.contains("text/csv"));
    assert!(String::from_utf8_lossy(&body).contains("matched_amount"));

    let (status, xlsx_type, xlsx_body) = get_bytes(
        &pool,
        &format!("/api/v1/reconciliations/{reconciliation_id}/report?format=xlsx&type=matched&currency=MYR"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(xlsx_type.contains("spreadsheet") && xlsx_body.starts_with(b"PK"));

    let (status, pdf_type, pdf_body) = get_bytes(
        &pool,
        &format!("/api/v1/reconciliations/{reconciliation_id}/report?format=pdf&type=exceptions&currency=MYR"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(pdf_type.contains("application/pdf") && pdf_body.starts_with(b"%PDF"));

    let (status, comparison) = get_json(
        &pool,
        &format!("/api/v1/reconciliations/compare?base={reconciliation_id}&compare={reconciliation_id}&currency=MYR"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body: {comparison}");
    assert_eq!(comparison["currency"], "MYR");
    assert_eq!(comparison["deltas"]["matched_count"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn reconciliation_periods_are_stored_and_filterable(pool: PgPool) {
    let (invoice_status, invoice) = upload(&pool, "invoice", "invoices.csv", INVOICES, None).await;
    assert_eq!(invoice_status, StatusCode::CREATED);
    let (payment_status, payment) = upload(&pool, "payment", "payments.csv", PAYMENTS, None).await;
    assert_eq!(payment_status, StatusCode::CREATED);
    let (status, detail) = send_json(
        &pool,
        "POST",
        "/api/v1/reconciliations",
        json!({
            "invoice_import_id": invoice["id"],
            "payment_import_id": payment["id"],
            "date_window_days": 7,
            "amount_tolerance": "0.00",
            "period_label": "2026-08",
            "period_start": "2026-08-01",
            "period_end": "2026-08-31"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body: {detail}");
    assert_eq!(detail["period_label"], "2026-08");

    let (status, list) =
        get_json(&pool, "/api/v1/reconciliations?period=2026-08&currency=MYR").await;
    assert_eq!(status, StatusCode::OK, "body: {list}");
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["period_label"], "2026-08");
}
