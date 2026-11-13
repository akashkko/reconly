use std::collections::HashSet;

use serde_json::Value;
use uuid::Uuid;

use crate::{
    audit::{self, AuditEvent},
    auth::clerk_api::ClerkApiError,
    AppState,
};

pub async fn run_membership_reconciliation(state: &AppState) {
    let Some(clerk) = state.auth.clerk.as_ref() else {
        return;
    };
    let run_id: Uuid = match sqlx::query_scalar(
        "INSERT INTO membership_reconciliation_runs (status) VALUES ('running') RETURNING id",
    )
    .fetch_one(&state.pool)
    .await
    {
        Ok(id) => id,
        Err(error) => {
            tracing::warn!(?error, "could not start membership reconciliation");
            return;
        }
    };

    let organizations: Vec<(Uuid, String)> = match sqlx::query_as(
        "SELECT id, clerk_org_id FROM organizations
         WHERE status = 'active' AND clerk_org_id <> 'legacy-placeholder'",
    )
    .fetch_all(&state.pool)
    .await
    {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(?error, "could not load organizations for reconciliation");
            return;
        }
    };

    let mut complete = true;
    let mut pages = 0;
    let mut seen = 0;
    let mut revocations = 0;

    for (organization_id, clerk_org_id) in &organizations {
        match complete_membership_listing(clerk, clerk_org_id).await {
            Ok(listing) => {
                pages += listing.pages;
                seen += listing.memberships.len() as i32;
                match revoke_missing(state, run_id, *organization_id, &listing.memberships).await {
                    Ok(count) => revocations += count,
                    Err(error) => {
                        tracing::warn!(?error, "membership revocation failed");
                        complete = false;
                    }
                }
            }
            Err(error) => {
                tracing::warn!(?error, %clerk_org_id, "membership listing incomplete");
                complete = false;
            }
        }
    }

    let status = if complete { "complete" } else { "partial" };
    let _ = sqlx::query(
        "UPDATE membership_reconciliation_runs
         SET completed_at = now(), status = $2, organizations_scanned = $3,
             pages_fetched = $4, memberships_seen = $5, revocations = $6
         WHERE id = $1",
    )
    .bind(run_id)
    .bind(status)
    .bind(organizations.len() as i32)
    .bind(pages)
    .bind(seen)
    .bind(revocations)
    .execute(&state.pool)
    .await;

    let _ = audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: organizations
                .first()
                .map(|(id, _)| *id)
                .unwrap_or(crate::auth::LEGACY_ORGANIZATION_ID),
            actor_clerk_user_id: None,
            actor_role: Some("SYSTEM"),
            action: "membership.reconciled",
            target_type: Some("membership_reconciliation_run"),
            target_id: Some(&run_id.to_string()),
            metadata: serde_json::json!({
                "status": status,
                "organizations": organizations.len(),
                "pages": pages,
                "memberships_seen": seen
            }),
            event_key: Some(format!("reconcile:{run_id}")),
        },
    )
    .await;
}

struct CompleteListing {
    pages: i32,
    memberships: HashSet<String>,
}

#[allow(clippy::explicit_counter_loop)]
async fn complete_membership_listing(
    clerk: &crate::auth::clerk_api::ClerkClient,
    organization_id: &str,
) -> Result<CompleteListing, ClerkApiError> {
    let mut memberships = HashSet::new();
    let mut pages = 0;
    for page in 0..100 {
        let offset = page * 100;
        let value = list_memberships_with_retry(clerk, organization_id, offset).await?;
        let items = match value {
            Value::Array(items) => items,
            Value::Object(object) => object
                .get("data")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            _ => return Err(ClerkApiError::InvalidResponse),
        };
        pages += 1;
        if items.is_empty() {
            return Ok(CompleteListing { pages, memberships });
        }
        for item in &items {
            if let Some(user_id) = item
                .get("public_user_data")
                .and_then(|value| value.get("user_id"))
                .and_then(Value::as_str)
            {
                memberships.insert(user_id.to_string());
            }
        }
        if items.len() < 100 {
            return Ok(CompleteListing { pages, memberships });
        }
        if offset >= 10_000 {
            return Err(ClerkApiError::InvalidResponse);
        }
    }
    Err(ClerkApiError::InvalidResponse)
}

async fn list_memberships_with_retry(
    clerk: &crate::auth::clerk_api::ClerkClient,
    organization_id: &str,
    offset: u32,
) -> Result<Value, ClerkApiError> {
    let mut last_error = None;
    for attempt in 0..3 {
        match clerk.list_memberships(organization_id, 100, offset).await {
            Ok(value) => return Ok(value),
            Err(error) => {
                let retryable = match &error {
                    ClerkApiError::Status { status, .. } => *status == 429 || *status >= 500,
                    ClerkApiError::Http(_) => true,
                    _ => false,
                };
                if !retryable {
                    return Err(error);
                }
                last_error = Some(error);
                if attempt < 2 {
                    tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt as u32)))
                        .await;
                }
            }
        }
    }
    Err(last_error.unwrap_or(ClerkApiError::InvalidResponse))
}

async fn revoke_missing(
    state: &AppState,
    run_id: Uuid,
    organization_id: Uuid,
    clerk_user_ids: &HashSet<String>,
) -> Result<i32, sqlx::Error> {
    let local: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT m.id, u.clerk_user_id, m.role
         FROM organization_memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.organization_id = $1 AND m.status = 'active'",
    )
    .bind(organization_id)
    .fetch_all(&state.pool)
    .await?;
    let mut tx = state.pool.begin().await?;
    let mut revoked = 0;
    for (membership_id, clerk_user_id, role) in local {
        if role == "OWNER" || clerk_user_ids.contains(&clerk_user_id) {
            continue;
        }
        sqlx::query(
            "UPDATE organization_memberships
             SET status = 'revoked', revoked_at = now(), updated_at = now()
             WHERE id = $1",
        )
        .bind(membership_id)
        .execute(&mut *tx)
        .await?;
        audit::record_in_transaction(
            &mut tx,
            &AuditEvent {
                organization_id,
                actor_clerk_user_id: None,
                actor_role: Some("SYSTEM"),
                action: "membership.reconciled",
                target_type: Some("membership"),
                target_id: Some(&membership_id.to_string()),
                metadata: serde_json::json!({ "run_id": run_id, "reason": "missing_from_clerk" }),
                event_key: Some(format!(
                    "reconcile:{run_id}:{organization_id}:{membership_id}:revoke"
                )),
            },
        )
        .await?;
        revoked += 1;
    }
    tx.commit().await?;
    Ok(revoked)
}
