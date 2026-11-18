use axum::{
    body::Body,
    http::{header, HeaderValue, Request, StatusCode},
};
use base64::Engine;
use hmac::{Hmac, Mac};
use reconly_api::{app, auth::AuthState, AppState};
use sha2::Sha256;
use sqlx::PgPool;
use tower::ServiceExt;

type HmacSha256 = Hmac<Sha256>;

const SECRET: &str = "whsec_dGVzdC1zZWNyZXQ=";

fn state(pool: PgPool) -> AppState {
    AppState {
        pool,
        max_upload_bytes: 1024 * 1024,
        max_csv_rows: 1_000,
        cors_allowed_origins: vec![HeaderValue::from_static("http://localhost:5173")],
        auth: AuthState::test(),
        pdf_engine: None,
        pdf_limits: reconly_api::pdf::PdfLimits::defaults(),
    }
}

async fn post_webhook(pool: PgPool, svix_id: &str, event: serde_json::Value) -> StatusCode {
    let body = serde_json::to_vec(&event).expect("body");
    let timestamp = chrono::Utc::now().timestamp().to_string();
    let key = SECRET.strip_prefix("whsec_").expect("prefix");
    let key = base64::engine::general_purpose::STANDARD
        .decode(key)
        .expect("secret");
    let mut mac = HmacSha256::new_from_slice(&key).expect("hmac");
    mac.update(svix_id.as_bytes());
    mac.update(b".");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(&body);
    let signature = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());

    let response = app(state(pool))
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/clerk")
                .header(header::CONTENT_TYPE, "application/json")
                .header("svix-id", svix_id)
                .header("svix-timestamp", &timestamp)
                .header("svix-signature", format!("v1,{signature}"))
                .body(Body::from(body))
                .expect("request"),
        )
        .await
        .expect("response");
    response.status()
}

#[sqlx::test(migrations = "../../migrations")]
async fn valid_user_webhook_is_processed_once(pool: PgPool) {
    let event = serde_json::json!({
        "type": "user.created",
        "data": {
            "id": "user_webhook_1",
            "email_addresses": [{ "email_address": "webhook@example.com" }],
            "first_name": "Webhook"
        }
    });
    assert_eq!(
        post_webhook(pool.clone(), "msg_user_1", event.clone()).await,
        StatusCode::OK
    );
    assert_eq!(
        post_webhook(pool.clone(), "msg_user_1", event).await,
        StatusCode::OK
    );

    let events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM clerk_webhook_events WHERE svix_id = 'msg_user_1'",
    )
    .fetch_one(&pool)
    .await
    .expect("event count");
    assert_eq!(events, 1);
    let state: String =
        sqlx::query_scalar("SELECT state FROM clerk_webhook_events WHERE svix_id = 'msg_user_1'")
            .fetch_one(&pool)
            .await
            .expect("event state");
    assert_eq!(state, "PROCESSED");
    let users: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE clerk_user_id = 'user_webhook_1'")
            .fetch_one(&pool)
            .await
            .expect("user count");
    assert_eq!(users, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn membership_before_user_and_org_awaits_dependencies(pool: PgPool) {
    let event = serde_json::json!({
        "type": "organizationMembership.created",
        "data": {
            "id": "mem_webhook_1",
            "organization": { "id": "org_webhook_1" },
            "public_user_data": { "user_id": "user_webhook_2" }
        }
    });
    assert_eq!(
        post_webhook(pool.clone(), "msg_membership_1", event).await,
        StatusCode::OK
    );
    let state: String = sqlx::query_scalar(
        "SELECT state FROM clerk_webhook_events WHERE svix_id = 'msg_membership_1'",
    )
    .fetch_one(&pool)
    .await
    .expect("event state");
    assert_eq!(state, "AWAITING_DEPENDENCY");
    let memberships: i64 = sqlx::query_scalar("SELECT count(*) FROM organization_memberships")
        .fetch_one(&pool)
        .await
        .expect("membership count");
    assert_eq!(memberships, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn invalid_signature_is_rejected(pool: PgPool) {
    let response = app(state(pool))
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/webhooks/clerk")
                .header(header::CONTENT_TYPE, "application/json")
                .header("svix-id", "msg_bad")
                .header("svix-timestamp", chrono::Utc::now().timestamp().to_string())
                .header("svix-signature", "v1,not-a-signature")
                .body(Body::from(r#"{"type":"user.created","data":{"id":"bad"}}"#))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
