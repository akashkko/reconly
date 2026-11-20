use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, HeaderValue, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use reconly_api::auth::{jwt::ClerkVerifier, AuthMode};
use reconly_api::{app, auth::AuthState, AppState};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

fn state_with_origin(pool: PgPool, auth: AuthState, origin: &'static str) -> AppState {
    AppState {
        pool,
        max_upload_bytes: 1024 * 1024,
        max_csv_rows: 1_000,
        cors_allowed_origins: vec![HeaderValue::from_static(origin)],
        auth,
        pdf_engine: None,
        pdf_limits: reconly_api::pdf::PdfLimits::defaults(),
    }
}

fn state(pool: PgPool, auth: AuthState) -> AppState {
    state_with_origin(pool, auth, "http://localhost:5173")
}

async fn get(pool: PgPool, auth: AuthState, uri: &str) -> (StatusCode, serde_json::Value) {
    let response = app(state(pool, auth))
        .oneshot(
            Request::builder()
                .uri(uri)
                .header(header::ACCEPT, "application/json")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

#[sqlx::test(migrations = "../../migrations")]
async fn disabled_auth_rejects_business_routes(pool: PgPool) {
    let (status, _) = get(pool, AuthState::disabled(), "/api/v1/imports").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn maintenance_blocks_all_business_routes(pool: PgPool) {
    let mut auth = AuthState::test();
    auth.maintenance = true;
    let (status, body) = get(pool, auth, "/api/v1/imports").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "maintenance");
}

#[sqlx::test(migrations = "../../migrations")]
async fn business_lists_are_scoped_to_the_active_organization(pool: PgPool) {
    let second_org = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO organizations (id, clerk_org_id, name, status)
         VALUES ($1, 'second-org', 'Second Organization', 'pending_owner')",
    )
    .bind(second_org)
    .execute(&pool)
    .await
    .expect("second org");

    sqlx::query(
        "INSERT INTO import_batches
         (id, organization_id, kind, original_filename, row_count, column_mapping,
          status, successful_rows, failed_rows)
         VALUES ($1, $2, 'invoice', 'legacy.csv', 1, '{}'::jsonb, 'completed', 1, 0)",
    )
    .bind(Uuid::new_v4())
    .bind(reconly_api::auth::LEGACY_ORGANIZATION_ID)
    .execute(&pool)
    .await
    .expect("legacy import");

    let (legacy_status, legacy_body) =
        get(pool.clone(), AuthState::test(), "/api/v1/imports").await;
    assert_eq!(legacy_status, StatusCode::OK);
    assert_eq!(legacy_body["total"], 1);

    let (second_status, second_body) = get(
        pool.clone(),
        AuthState::test_for_organization(second_org),
        "/api/v1/imports",
    )
    .await;
    assert_eq!(second_status, StatusCode::OK);
    assert_eq!(second_body["total"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn ops_endpoint_is_hidden_when_no_token_is_configured(pool: PgPool) {
    let mut auth = AuthState::test();
    auth.ops = reconly_api::auth::OpsTokens::from_env(None, None);
    let (status, _) = get(pool, auth, "/api/v1/ops/webhooks").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn ops_endpoint_requires_the_shared_token(pool: PgPool) {
    let (status, _) = get(pool.clone(), AuthState::test(), "/api/v1/ops/webhooks").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let response = app(state(pool, AuthState::test()))
        .oneshot(
            Request::builder()
                .uri("/api/v1/ops/webhooks")
                .header(
                    header::AUTHORIZATION,
                    "Bearer test-ops-token-32-characters-123456",
                )
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
}

async fn post_preview(
    pool: PgPool,
    auth: AuthState,
    bearer: Option<&str>,
) -> (StatusCode, serde_json::Value) {
    let mut request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/imports/pdf/preview")
        .header(header::ORIGIN, "http://localhost:5173")
        .header(header::ACCEPT, "application/json");
    if let Some(token) = bearer {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = app(state(pool, auth))
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

#[sqlx::test(migrations = "../../migrations")]
async fn pdf_preview_rejects_missing_token(pool: PgPool) {
    let mut auth = AuthState::test();
    auth.mode = AuthMode::Clerk;
    auth.verifier = None;

    let (status, body) = post_preview(pool, auth, None).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "unauthorized");
}

#[sqlx::test(migrations = "../../migrations")]
async fn pdf_preview_rejects_invalid_token(pool: PgPool) {
    let mut auth = AuthState::test();
    auth.mode = AuthMode::Clerk;
    auth.verifier = Some(Arc::new(
        ClerkVerifier::new(
            "https://clerk.invalid".to_string(),
            "https://clerk.invalid/jwks.json".to_string(),
            vec!["http://localhost:5173".to_string()],
            None,
        )
        .expect("verifier"),
    ));

    let (status, body) = post_preview(pool, auth, Some("not-a-jwt")).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "unauthorized");
}

#[sqlx::test(migrations = "../../migrations")]
async fn pdf_preview_rejects_valid_membership_without_import_permission(pool: PgPool) {
    let (status, body) = post_preview(pool, AuthState::test_with_role("VIEWER"), None).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["error"]["code"], "forbidden");
    assert!(body["error"]["message"]
        .as_str()
        .is_some_and(|message| message.contains("imports.create")));
}

#[sqlx::test(migrations = "../../migrations")]
async fn authorized_owner_can_reach_import_routes(pool: PgPool) {
    let (status, body) = get(pool, AuthState::test(), "/api/v1/imports").await;

    assert_eq!(status, StatusCode::OK);
    assert!(body.get("items").is_some());
}

#[sqlx::test(migrations = "../../migrations")]
async fn pdf_preview_preflight_allows_vercel_origin_and_authorization(pool: PgPool) {
    let response = app(state_with_origin(
        pool,
        AuthState::test(),
        "https://reconly-mu.vercel.app",
    ))
    .oneshot(
        Request::builder()
            .method(Method::OPTIONS)
            .uri("/api/v1/imports/pdf/preview")
            .header(header::ORIGIN, "https://reconly-mu.vercel.app")
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
            .header(
                header::ACCESS_CONTROL_REQUEST_HEADERS,
                "authorization,content-type",
            )
            .body(Body::empty())
            .expect("request"),
    )
    .await
    .expect("response");

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://reconly-mu.vercel.app"
    );
    let allowed_headers = response.headers()[header::ACCESS_CONTROL_ALLOW_HEADERS]
        .to_str()
        .expect("headers")
        .to_ascii_lowercase();
    assert!(allowed_headers.contains("authorization"));
}
