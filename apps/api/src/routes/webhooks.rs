use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    Aes256Gcm, Nonce,
};
use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use base64::Engine;
use hmac::{Hmac, Mac};
use rand::RngCore;
use serde_json::{json, Value};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{
    audit::{self, AuditEvent},
    error::AppError,
    AppState,
};

type HmacSha256 = Hmac<Sha256>;
type StoredIds = (Option<String>, Option<String>);
type StoredObjectIds = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);
type FallbackPayload = (Option<Vec<u8>>, Option<chrono::DateTime<chrono::Utc>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EventOutcome {
    Processed,
    AwaitingDependency,
}

pub async fn clerk(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let secret = state
        .auth
        .clerk_webhook_secret()
        .ok_or_else(|| AppError::ServiceUnavailable("Webhooks are not configured.".to_string()))?;
    verify_svix_signature(secret, &headers, &body)?;

    let event: Value = serde_json::from_slice(&body)
        .map_err(|_| AppError::InvalidRequest("Invalid webhook JSON.".to_string()))?;
    let event_type = event
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::InvalidRequest("Webhook event type is missing.".to_string()))?;
    let event_id = header(&headers, "svix-id")
        .ok_or_else(|| AppError::InvalidRequest("svix-id is missing.".to_string()))?;
    let data = event.get("data").cloned().unwrap_or(Value::Null);
    let metadata = event_metadata(event_type, &data);
    let fallback = invitation_fallback(event_type, &data)
        .map(|payload| encrypt_payload(&state, &payload))
        .transpose()?
        .flatten();

    let inserted = sqlx::query(
        "INSERT INTO clerk_webhook_events
         (svix_id, event_type, state, clerk_org_id, clerk_user_id,
          clerk_membership_id, clerk_invitation_id, payload_ciphertext,
          payload_format_version, payload_expires_at)
         VALUES ($1, $2, 'PENDING', $3, $4, $5, $6, $7, $8,
                 CASE WHEN $7::bytea IS NULL THEN NULL ELSE now() + interval '30 days' END)
         ON CONFLICT (svix_id) DO NOTHING",
    )
    .bind(&event_id)
    .bind(event_type)
    .bind(&metadata.clerk_org_id)
    .bind(&metadata.clerk_user_id)
    .bind(&metadata.clerk_membership_id)
    .bind(&metadata.clerk_invitation_id)
    .bind(fallback.as_deref())
    .bind(fallback.as_ref().map(|_| 1i32))
    .execute(&state.pool)
    .await?;

    if inserted.rows_affected() == 0 {
        return Ok(StatusCode::OK);
    }

    process_event(&state, &event_id, event_type, Some(&data)).await
}

#[derive(Default)]
struct EventMetadata {
    clerk_org_id: Option<String>,
    clerk_user_id: Option<String>,
    clerk_membership_id: Option<String>,
    clerk_invitation_id: Option<String>,
}

fn event_metadata(event_type: &str, data: &Value) -> EventMetadata {
    let mut metadata = EventMetadata::default();
    match event_type {
        "user.created" | "user.updated" | "user.deleted" => {
            metadata.clerk_user_id = string_at(data, &["id"]);
        }
        "organization.created" | "organization.updated" | "organization.deleted" => {
            metadata.clerk_org_id = string_at(data, &["id"]);
        }
        "organizationMembership.created"
        | "organizationMembership.updated"
        | "organizationMembership.deleted" => {
            metadata.clerk_membership_id = string_at(data, &["id"]);
            metadata.clerk_user_id = string_at(data, &["public_user_data", "user_id"])
                .or_else(|| string_at(data, &["user_id"]));
            metadata.clerk_org_id = string_at(data, &["organization", "id"])
                .or_else(|| string_at(data, &["organization_id"]));
        }
        "organizationInvitation.created"
        | "organizationInvitation.revoked"
        | "organizationInvitation.accepted" => {
            metadata.clerk_invitation_id = string_at(data, &["id"]);
            metadata.clerk_org_id = string_at(data, &["organization_id"])
                .or_else(|| string_at(data, &["organization", "id"]));
        }
        _ => {}
    }
    metadata
}

fn string_at(value: &Value, path: &[&str]) -> Option<String> {
    let mut current = value;
    for segment in path {
        current = current.get(*segment)?;
    }
    current.as_str().map(ToOwned::to_owned)
}

async fn process_event(
    state: &AppState,
    event_id: &str,
    event_type: &str,
    payload: Option<&Value>,
) -> Result<StatusCode, AppError> {
    let resolved_payload;
    let payload = if payload.is_some() {
        payload
    } else {
        resolved_payload = resolve_current_payload(state, event_id, event_type).await?;
        resolved_payload.as_ref()
    };
    let claim = sqlx::query(
        "UPDATE clerk_webhook_events
         SET state = 'PROCESSING', attempts = attempts + 1, processing_started_at = now()
         WHERE svix_id = $1
           AND (state IN ('PENDING', 'AWAITING_DEPENDENCY', 'FAILED')
                OR (state = 'PROCESSING'
                    AND processing_started_at < now() - interval '10 minutes'))",
    )
    .bind(event_id)
    .execute(&state.pool)
    .await?;
    if claim.rows_affected() == 0 {
        let state: Option<String> =
            sqlx::query_scalar("SELECT state FROM clerk_webhook_events WHERE svix_id = $1")
                .bind(event_id)
                .fetch_optional(&state.pool)
                .await?;
        if state.as_deref() == Some("PROCESSING") {
            return Ok(StatusCode::SERVICE_UNAVAILABLE);
        }
        return Ok(StatusCode::OK);
    }

    let result = apply_event(state, event_id, event_type, payload).await;
    match result {
        Ok(EventOutcome::Processed) => {
            sqlx::query(
                "UPDATE clerk_webhook_events
                 SET state = 'PROCESSED', processed_at = now(), outcome = 'applied',
                     next_attempt_at = now()
                 WHERE svix_id = $1",
            )
            .bind(event_id)
            .execute(&state.pool)
            .await?;
            Ok(StatusCode::OK)
        }
        Ok(EventOutcome::AwaitingDependency) => {
            sqlx::query(
                "UPDATE clerk_webhook_events
                 SET state = 'AWAITING_DEPENDENCY',
                     dependency_missing = 'user_or_organization',
                     next_attempt_at = now() + interval '5 minutes'
                 WHERE svix_id = $1",
            )
            .bind(event_id)
            .execute(&state.pool)
            .await?;
            Ok(StatusCode::OK)
        }
        Err(error) => {
            let code = error_code(&error);
            sqlx::query(
                "UPDATE clerk_webhook_events
                 SET state = 'FAILED', last_error_code = $2,
                     last_error_message = 'Webhook processing failed.',
                     next_attempt_at = now() + interval '1 minute'
                 WHERE svix_id = $1",
            )
            .bind(event_id)
            .bind(code)
            .execute(&state.pool)
            .await?;
            tracing::warn!(event_id, error = ?error, "webhook processing failed");
            Ok(StatusCode::SERVICE_UNAVAILABLE)
        }
    }
}

async fn apply_event(
    state: &AppState,
    event_id: &str,
    event_type: &str,
    payload: Option<&Value>,
) -> Result<EventOutcome, AppError> {
    match event_type {
        "user.created" | "user.updated" | "user.deleted" => {
            apply_user(state, event_id, event_type, payload).await
        }
        "organization.created" | "organization.updated" | "organization.deleted" => {
            apply_organization(state, event_id, event_type, payload).await
        }
        "organizationMembership.created"
        | "organizationMembership.updated"
        | "organizationMembership.deleted" => {
            apply_membership(state, event_id, event_type, payload).await
        }
        "organizationInvitation.created"
        | "organizationInvitation.revoked"
        | "organizationInvitation.accepted" => {
            let fallback = if payload.is_none() {
                decrypt_fallback(state, event_id).await?
            } else {
                None
            };
            let event_data = payload.or(fallback.as_ref());
            let org_id = event_data.and_then(|value| {
                string_at(value, &["organization_id"])
                    .or_else(|| string_at(value, &["organization", "id"]))
            });
            if let Some(org_id) = org_id {
                if let Some(local_org) = local_org_id(state, &org_id).await? {
                    audit::record(
                        &state.pool,
                        &AuditEvent {
                            organization_id: local_org,
                            actor_clerk_user_id: None,
                            actor_role: Some("SYSTEM"),
                            action: "clerk_invitation.synchronized",
                            target_type: Some("invitation"),
                            target_id: event_data
                                .and_then(|value| string_at(value, &["id"]))
                                .as_deref(),
                            metadata: json!({ "event_type": event_type }),
                            event_key: Some(format!("webhook:{event_id}:invitation")),
                        },
                    )
                    .await?;
                }
            }
            Ok(EventOutcome::Processed)
        }
        _ => Ok(EventOutcome::Processed),
    }
}

async fn apply_user(
    state: &AppState,
    event_id: &str,
    event_type: &str,
    payload: Option<&Value>,
) -> Result<EventOutcome, AppError> {
    let stored = stored_event_ids(state, event_id).await?;
    let Some(data) = payload else {
        if event_type == "user.deleted" {
            if let Some(clerk_user_id) = stored.1 {
                sqlx::query(
                    "UPDATE users SET status = 'deleted', updated_at = now()
                     WHERE clerk_user_id = $1",
                )
                .bind(&clerk_user_id)
                .execute(&state.pool)
                .await?;
                return Ok(EventOutcome::Processed);
            }
        }
        return Ok(EventOutcome::AwaitingDependency);
    };
    let Some(clerk_user_id) = string_at(data, &["id"]).or(stored.1) else {
        return Ok(EventOutcome::AwaitingDependency);
    };
    if event_type == "user.deleted" {
        sqlx::query(
            "UPDATE users SET status = 'deleted', updated_at = now() WHERE clerk_user_id = $1",
        )
        .bind(&clerk_user_id)
        .execute(&state.pool)
        .await?;
        sqlx::query(
            "UPDATE organization_memberships
             SET status = 'revoked', revoked_at = now(), updated_at = now()
             WHERE user_id = (SELECT id FROM users WHERE clerk_user_id = $1)
               AND role <> 'OWNER'",
        )
        .bind(&clerk_user_id)
        .execute(&state.pool)
        .await?;
        audit::record(
            &state.pool,
            &AuditEvent {
                organization_id: LEGACY_AUDIT_ORG,
                actor_clerk_user_id: None,
                actor_role: Some("SYSTEM"),
                action: "user.deleted",
                target_type: Some("user"),
                target_id: Some(&clerk_user_id),
                metadata: json!({ "event_id": event_id }),
                event_key: Some(format!("webhook:{event_id}:user-deleted")),
            },
        )
        .await?;
        return Ok(EventOutcome::Processed);
    }

    let user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (clerk_user_id, email, first_name, last_name, image_url)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (clerk_user_id) DO UPDATE SET
             email = COALESCE(EXCLUDED.email, users.email),
             first_name = COALESCE(EXCLUDED.first_name, users.first_name),
             last_name = COALESCE(EXCLUDED.last_name, users.last_name),
             image_url = COALESCE(EXCLUDED.image_url, users.image_url),
             updated_at = now()
         RETURNING id",
    )
    .bind(&clerk_user_id)
    .bind(first_email(data))
    .bind(string_at(data, &["first_name"]))
    .bind(string_at(data, &["last_name"]))
    .bind(string_at(data, &["image_url"]))
    .fetch_one(&state.pool)
    .await?;

    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: LEGACY_AUDIT_ORG,
            actor_clerk_user_id: None,
            actor_role: Some("SYSTEM"),
            action: "user.synchronized",
            target_type: Some("user"),
            target_id: Some(&user_id.to_string()),
            metadata: json!({ "event_type": event_type, "event_id": event_id }),
            event_key: Some(format!("webhook:{event_id}:user")),
        },
    )
    .await?;
    Ok(EventOutcome::Processed)
}

async fn apply_organization(
    state: &AppState,
    event_id: &str,
    event_type: &str,
    payload: Option<&Value>,
) -> Result<EventOutcome, AppError> {
    let stored = stored_event_ids(state, event_id).await?;
    let Some(data) = payload else {
        if event_type == "organization.deleted" {
            if let Some(clerk_org_id) = stored.0 {
                sqlx::query(
                    "UPDATE organizations SET status = 'deleted', updated_at = now()
                     WHERE clerk_org_id = $1",
                )
                .bind(&clerk_org_id)
                .execute(&state.pool)
                .await?;
                return Ok(EventOutcome::Processed);
            }
        }
        return Ok(EventOutcome::AwaitingDependency);
    };
    let Some(clerk_org_id) = string_at(data, &["id"]).or(stored.0) else {
        return Ok(EventOutcome::AwaitingDependency);
    };
    if event_type == "organization.deleted" {
        sqlx::query(
            "UPDATE organizations SET status = 'deleted', updated_at = now()
             WHERE clerk_org_id = $1",
        )
        .bind(&clerk_org_id)
        .execute(&state.pool)
        .await?;
        return Ok(EventOutcome::Processed);
    }
    let name = string_at(data, &["name"]).unwrap_or_else(|| "Organization".to_string());
    sqlx::query(
        "INSERT INTO organizations (clerk_org_id, name, status, created_by_clerk_user_id)
         VALUES ($1, $2, 'pending_owner', $3)
         ON CONFLICT (clerk_org_id) DO UPDATE SET
             name = EXCLUDED.name,
             updated_at = now()",
    )
    .bind(&clerk_org_id)
    .bind(&name)
    .bind(string_at(data, &["created_by"]))
    .execute(&state.pool)
    .await?;
    Ok(EventOutcome::Processed)
}

async fn apply_membership(
    state: &AppState,
    event_id: &str,
    event_type: &str,
    payload: Option<&Value>,
) -> Result<EventOutcome, AppError> {
    let stored = stored_event_ids(state, event_id).await?;
    let Some(data) = payload else {
        if event_type == "organizationMembership.deleted" {
            if let (Some(clerk_org_id), Some(clerk_user_id)) = (stored.0, stored.1) {
                if let (Some(organization_id), Some(user_id)) = (
                    local_org_id_including_deleted(state, &clerk_org_id).await?,
                    local_user_id(state, &clerk_user_id).await?,
                ) {
                    sqlx::query(
                        "UPDATE organization_memberships
                         SET status = 'revoked', revoked_at = now(), updated_at = now()
                         WHERE organization_id = $1 AND user_id = $2",
                    )
                    .bind(organization_id)
                    .bind(user_id)
                    .execute(&state.pool)
                    .await?;
                }
                return Ok(EventOutcome::Processed);
            }
        }
        return Ok(EventOutcome::AwaitingDependency);
    };
    let Some(clerk_org_id) = string_at(data, &["organization", "id"])
        .or_else(|| string_at(data, &["organization_id"]))
        .or(stored.0)
    else {
        return Ok(EventOutcome::AwaitingDependency);
    };
    let Some(clerk_user_id) = string_at(data, &["public_user_data", "user_id"])
        .or_else(|| string_at(data, &["user_id"]))
        .or(stored.1)
    else {
        return Ok(EventOutcome::AwaitingDependency);
    };
    let Some((organization_id, user_id)) =
        ensure_membership_parents(state, &clerk_org_id, &clerk_user_id).await?
    else {
        return Ok(EventOutcome::AwaitingDependency);
    };

    if event_type == "organizationMembership.deleted" {
        sqlx::query(
            "UPDATE organization_memberships
             SET status = 'revoked', revoked_at = now(), updated_at = now()
             WHERE organization_id = $1 AND user_id = $2",
        )
        .bind(organization_id)
        .bind(user_id)
        .execute(&state.pool)
        .await?;
        audit_membership(
            state,
            event_id,
            organization_id,
            user_id,
            "membership.revoked",
        )
        .await?;
        return Ok(EventOutcome::Processed);
    }

    sqlx::query(
        "INSERT INTO organization_memberships
         (organization_id, user_id, clerk_membership_id, role, status)
         VALUES ($1, $2, $3, 'VIEWER', 'active')
         ON CONFLICT (organization_id, user_id) DO UPDATE SET
             clerk_membership_id = COALESCE(
                 EXCLUDED.clerk_membership_id,
                 organization_memberships.clerk_membership_id
             ),
             updated_at = now()
         WHERE organization_memberships.status = 'active'",
    )
    .bind(organization_id)
    .bind(user_id)
    .bind(string_at(data, &["id"]))
    .execute(&state.pool)
    .await?;
    audit_membership(
        state,
        event_id,
        organization_id,
        user_id,
        "membership.synchronized",
    )
    .await?;
    Ok(EventOutcome::Processed)
}

async fn audit_membership(
    state: &AppState,
    event_id: &str,
    organization_id: Uuid,
    user_id: Uuid,
    action: &str,
) -> Result<(), AppError> {
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id,
            actor_clerk_user_id: None,
            actor_role: Some("SYSTEM"),
            action,
            target_type: Some("membership"),
            target_id: Some(&user_id.to_string()),
            metadata: json!({ "event_id": event_id }),
            event_key: Some(format!("webhook:{event_id}:{action}:{user_id}")),
        },
    )
    .await?;
    Ok(())
}

async fn stored_event_ids(
    state: &AppState,
    event_id: &str,
) -> Result<(Option<String>, Option<String>), AppError> {
    let row: Option<StoredIds> = sqlx::query_as(
        "SELECT clerk_org_id, clerk_user_id FROM clerk_webhook_events WHERE svix_id = $1",
    )
    .bind(event_id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(row.unwrap_or((None, None)))
}

async fn local_org_id_including_deleted(
    state: &AppState,
    clerk_org_id: &str,
) -> Result<Option<Uuid>, AppError> {
    Ok(
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM organizations WHERE clerk_org_id = $1")
            .bind(clerk_org_id)
            .fetch_optional(&state.pool)
            .await?,
    )
}

async fn local_org_id(state: &AppState, clerk_org_id: &str) -> Result<Option<Uuid>, AppError> {
    Ok(sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM organizations WHERE clerk_org_id = $1 AND status <> 'deleted'",
    )
    .bind(clerk_org_id)
    .fetch_optional(&state.pool)
    .await?)
}

async fn local_user_id(state: &AppState, clerk_user_id: &str) -> Result<Option<Uuid>, AppError> {
    Ok(sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM users WHERE clerk_user_id = $1 AND status = 'active'",
    )
    .bind(clerk_user_id)
    .fetch_optional(&state.pool)
    .await?)
}

async fn ensure_membership_parents(
    state: &AppState,
    clerk_org_id: &str,
    clerk_user_id: &str,
) -> Result<Option<(Uuid, Uuid)>, AppError> {
    let organization_id = match local_org_id(state, clerk_org_id).await? {
        Some(id) => id,
        None => {
            let Some(clerk) = state.auth.clerk.as_ref() else {
                return Ok(None);
            };
            let organization = match clerk.get_organization(clerk_org_id).await {
                Ok(value) => value,
                Err(crate::auth::clerk_api::ClerkApiError::NotFound) => return Ok(None),
                Err(error) => return Err(map_clerk_api(error)),
            };
            let name = organization
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Organization");
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO organizations
                 (clerk_org_id, name, status, created_by_clerk_user_id)
                 VALUES ($1, $2, 'pending_owner', $3)
                 ON CONFLICT (clerk_org_id) DO UPDATE SET name = EXCLUDED.name
                 RETURNING id",
            )
            .bind(clerk_org_id)
            .bind(name)
            .bind(string_at(&organization, &["created_by"]))
            .fetch_one(&state.pool)
            .await?
        }
    };

    let user_id = match local_user_id(state, clerk_user_id).await? {
        Some(id) => id,
        None => {
            let Some(clerk) = state.auth.clerk.as_ref() else {
                return Ok(None);
            };
            let user = match clerk.get_user(clerk_user_id).await {
                Ok(value) => value,
                Err(crate::auth::clerk_api::ClerkApiError::NotFound) => return Ok(None),
                Err(error) => return Err(map_clerk_api(error)),
            };
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO users (clerk_user_id, email, first_name, last_name, image_url)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (clerk_user_id) DO UPDATE SET updated_at = now()
                 RETURNING id",
            )
            .bind(clerk_user_id)
            .bind(first_email(&user))
            .bind(string_at(&user, &["first_name"]))
            .bind(string_at(&user, &["last_name"]))
            .bind(string_at(&user, &["image_url"]))
            .fetch_one(&state.pool)
            .await?
        }
    };
    Ok(Some((organization_id, user_id)))
}

async fn resolve_current_payload(
    state: &AppState,
    event_id: &str,
    event_type: &str,
) -> Result<Option<Value>, AppError> {
    let row: Option<StoredObjectIds> = sqlx::query_as(
        "SELECT clerk_org_id, clerk_user_id, clerk_membership_id, clerk_invitation_id
             FROM clerk_webhook_events WHERE svix_id = $1",
    )
    .bind(event_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((org_id, user_id, membership_id, _invitation_id)) = row else {
        return Ok(None);
    };
    let Some(clerk) = state.auth.clerk.as_ref() else {
        return Ok(None);
    };
    let result = match event_type {
        "user.created" | "user.updated" | "user.deleted" => match user_id {
            Some(user_id) => clerk.get_user(&user_id).await,
            None => return Ok(None),
        },
        "organization.created" | "organization.updated" | "organization.deleted" => match org_id {
            Some(org_id) => clerk.get_organization(&org_id).await,
            None => return Ok(None),
        },
        "organizationMembership.created"
        | "organizationMembership.updated"
        | "organizationMembership.deleted" => match (org_id, membership_id) {
            (Some(org_id), Some(membership_id)) => {
                clerk.get_membership(&org_id, &membership_id).await
            }
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };
    match result {
        Ok(value) => Ok(Some(value)),
        Err(crate::auth::clerk_api::ClerkApiError::NotFound) => Ok(None),
        Err(error) => Err(map_clerk_api(error)),
    }
}

fn first_email(value: &Value) -> Option<String> {
    value
        .get("email_addresses")
        .and_then(Value::as_array)
        .and_then(|addresses| addresses.first())
        .and_then(|address| address.get("email_address"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn map_clerk_api(error: crate::auth::clerk_api::ClerkApiError) -> AppError {
    match error {
        crate::auth::clerk_api::ClerkApiError::NotFound => {
            AppError::NotFound("Clerk resource was not found.".to_string())
        }
        crate::auth::clerk_api::ClerkApiError::Status { status, message } if status < 500 => {
            AppError::InvalidRequest(format!("Clerk rejected the request: {message}"))
        }
        other => {
            tracing::warn!(error = ?other, "Clerk recovery request failed");
            AppError::ServiceUnavailable("Clerk is temporarily unavailable.".to_string())
        }
    }
}

fn verify_svix_signature(secret: &str, headers: &HeaderMap, body: &[u8]) -> Result<(), AppError> {
    let svix_id = header(headers, "svix-id")
        .ok_or_else(|| AppError::InvalidRequest("svix-id is missing.".to_string()))?;
    let timestamp = header(headers, "svix-timestamp")
        .ok_or_else(|| AppError::InvalidRequest("svix-timestamp is missing.".to_string()))?;
    let signatures = header(headers, "svix-signature")
        .ok_or_else(|| AppError::InvalidRequest("svix-signature is missing.".to_string()))?;
    let timestamp_value: i64 = timestamp
        .parse()
        .map_err(|_| AppError::InvalidRequest("Invalid svix-timestamp.".to_string()))?;
    let now = chrono::Utc::now().timestamp();
    if (now - timestamp_value).abs() > 300 {
        return Err(AppError::Unauthorized);
    }
    let key = secret.strip_prefix("whsec_").unwrap_or(secret);
    let key = base64::engine::general_purpose::STANDARD
        .decode(key)
        .map_err(|_| AppError::Internal("Invalid webhook signing secret.".to_string()))?;
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&key)
        .map_err(|_| AppError::Internal("Invalid webhook signing key.".to_string()))?;
    mac.update(svix_id.as_bytes());
    mac.update(b".");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);
    let expected = mac.finalize().into_bytes();
    let valid = signatures.split_whitespace().any(|signature| {
        let Some(value) = signature.strip_prefix("v1,") else {
            return false;
        };
        let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(value) else {
            return false;
        };
        bool::from(decoded.ct_eq(expected.as_slice()))
    });
    if !valid {
        return Err(AppError::Unauthorized);
    }
    Ok(())
}

fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(ToOwned::to_owned)
}

fn error_code(error: &AppError) -> &'static str {
    match error {
        AppError::Unauthorized => "unauthorized",
        AppError::Forbidden { code, .. } => code,
        AppError::NotFound(_) => "not_found",
        AppError::Database(_) => "database_error",
        _ => "webhook_error",
    }
}

pub async fn retry_due_events(state: &AppState) {
    let events: Vec<(String, String)> = sqlx::query_as(
        "SELECT svix_id, event_type FROM clerk_webhook_events
         WHERE next_attempt_at <= now()
           AND state IN ('PENDING', 'AWAITING_DEPENDENCY', 'FAILED')
         ORDER BY next_attempt_at
         LIMIT 20",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap_or_default();
    for (event_id, event_type) in events {
        let _ = process_event(state, &event_id, &event_type, None).await;
    }
}

fn invitation_fallback(event_type: &str, data: &Value) -> Option<Value> {
    if !event_type.starts_with("organizationInvitation.") {
        return None;
    }
    Some(json!({
        "id": string_at(data, &["id"]),
        "organization_id": string_at(data, &["organization_id"])
            .or_else(|| string_at(data, &["organization", "id"])),
        "role": string_at(data, &["role"]),
        "status": string_at(data, &["status"]),
    }))
}

fn encrypt_payload(state: &AppState, payload: &Value) -> Result<Option<Vec<u8>>, AppError> {
    let Some(key) = state.auth.payload_key else {
        return Ok(None);
    };
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| AppError::Internal("Invalid webhook encryption key.".to_string()))?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let plaintext = serde_json::to_vec(payload)?;
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_slice())
        .map_err(|_| AppError::Internal("Webhook payload encryption failed.".to_string()))?;
    let mut result = nonce_bytes.to_vec();
    result.extend(encrypted);
    Ok(Some(result))
}

async fn decrypt_fallback(state: &AppState, event_id: &str) -> Result<Option<Value>, AppError> {
    let Some(key) = state.auth.payload_key else {
        return Ok(None);
    };
    let row: Option<FallbackPayload> = sqlx::query_as(
        "SELECT payload_ciphertext, payload_expires_at
         FROM clerk_webhook_events WHERE svix_id = $1",
    )
    .bind(event_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((Some(ciphertext), expires_at)) = row else {
        return Ok(None);
    };
    if expires_at.is_some_and(|expires_at| expires_at < chrono::Utc::now()) || ciphertext.len() < 12
    {
        return Ok(None);
    }
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| AppError::Internal("Invalid webhook encryption key.".to_string()))?;
    let (nonce, encrypted) = ciphertext.split_at(12);
    let plaintext = cipher
        .decrypt(Nonce::from_slice(nonce), encrypted)
        .map_err(|_| AppError::Internal("Webhook payload decryption failed.".to_string()))?;
    Ok(Some(serde_json::from_slice(&plaintext)?))
}

const LEGACY_AUDIT_ORG: Uuid = Uuid::from_u128(1);
