use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;
use uuid::Uuid;

type AuditRow = (
    Uuid,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Value,
    chrono::DateTime<chrono::Utc>,
);

use crate::{
    audit::{self, AuditEvent},
    auth::{
        clerk_api::ClerkApiError,
        context::{AuthUser, OrgContext},
        permissions_for, LEGACY_ORGANIZATION_ID,
    },
    error::AppError,
    AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct MeUser {
    pub id: Uuid,
    pub clerk_user_id: String,
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MeOrganization {
    pub id: Uuid,
    pub clerk_org_id: String,
    pub name: String,
    pub status: String,
    pub role: Option<String>,
    pub permissions: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    pub user: MeUser,
    pub organization: Option<MeOrganization>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MemberDto {
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub clerk_user_id: String,
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub image_url: Option<String>,
    pub role: String,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InviteMemberRequest {
    pub email_address: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateRoleRequest {
    pub role: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TransferOwnershipRequest {
    pub membership_id: Uuid,
}

#[utoipa::path(
    get,
    path = "/api/v1/me",
    tag = "organizations",
    responses((status = 200, body = MeResponse))
)]
pub async fn me(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<MeResponse>, AppError> {
    let me: (
        Uuid,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT id, clerk_user_id, email, first_name, last_name, image_url
             FROM users WHERE id = $1",
    )
    .bind(user.user_id)
    .fetch_one(&state.pool)
    .await?;

    let mut organization = if let Some(clerk_org_id) = user.clerk_org_id.as_deref() {
        let org: Option<(Uuid, String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT o.id, o.clerk_org_id, o.name, o.status, m.role
             FROM organizations o
             LEFT JOIN organization_memberships m
               ON m.organization_id = o.id AND m.user_id = $2 AND m.status = 'active'
             WHERE o.clerk_org_id = $1",
        )
        .bind(clerk_org_id)
        .bind(user.user_id)
        .fetch_optional(&state.pool)
        .await?;
        org.map(|(id, clerk_org_id, name, status, role)| MeOrganization {
            id,
            clerk_org_id,
            name,
            status,
            permissions: role
                .as_deref()
                .map(permissions_for)
                .unwrap_or_default()
                .into_iter()
                .map(ToOwned::to_owned)
                .collect(),
            role,
        })
    } else {
        None
    };

    if organization.is_none() {
        let active: Vec<(Uuid, String, String, String, String)> = sqlx::query_as(
            "SELECT o.id, o.clerk_org_id, o.name, o.status, m.role
             FROM organizations o
             JOIN organization_memberships m ON m.organization_id = o.id
             JOIN users u ON u.id = m.user_id AND u.status = 'active'
             WHERE m.user_id = $1 AND m.status = 'active' AND o.status = 'active'
             ORDER BY m.created_at
             LIMIT 2",
        )
        .bind(user.user_id)
        .fetch_all(&state.pool)
        .await?;
        if active.len() == 1 {
            let (id, clerk_org_id, name, status, role) =
                active.into_iter().next().expect("one active membership");
            organization = Some(MeOrganization {
                id,
                clerk_org_id,
                name,
                status,
                permissions: permissions_for(&role)
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                role: Some(role),
            });
        }
    }

    if let (Some(session_id), Some(org)) = (user.session_id.as_deref(), organization.as_ref()) {
        if org.role.is_none() {
            return Ok(Json(MeResponse {
                user: MeUser {
                    id: me.0,
                    clerk_user_id: me.1,
                    email: me.2,
                    first_name: me.3,
                    last_name: me.4,
                    image_url: me.5,
                },
                organization,
            }));
        }
        let _ = audit::record(
            &state.pool,
            &AuditEvent {
                organization_id: org.id,
                actor_clerk_user_id: Some(&user.clerk_user_id),
                actor_role: org.role.as_deref(),
                action: "user.session_started",
                target_type: Some("session"),
                target_id: Some(session_id),
                metadata: json!({}),
                event_key: Some(format!("session:{session_id}")),
            },
        )
        .await;
    }

    Ok(Json(MeResponse {
        user: MeUser {
            id: me.0,
            clerk_user_id: me.1,
            email: me.2,
            first_name: me.3,
            last_name: me.4,
            image_url: me.5,
        },
        organization,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{clerk_org_id}/provision-owner",
    tag = "organizations",
    params(("clerk_org_id" = String, Path, description = "Clerk organization identifier")),
    responses((status = 200, body = MeResponse))
)]
pub async fn provision_owner(
    State(state): State<AppState>,
    user: AuthUser,
    Path(clerk_org_id): Path<String>,
) -> Result<Json<MeResponse>, AppError> {
    validate_clerk_id(&clerk_org_id, "org_")?;
    let clerk = state
        .auth
        .clerk
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Clerk is not configured.".to_string()))?;
    let organization = clerk
        .get_organization(&clerk_org_id)
        .await
        .map_err(map_clerk_error)?;
    let created_by = organization
        .get("created_by")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Forbidden {
            code: "owner_provisioning_forbidden",
            message: "Only the organization creator can provision the owner.".to_string(),
        })?;
    if created_by != user.clerk_user_id {
        return Err(AppError::Forbidden {
            code: "owner_provisioning_forbidden",
            message: "Only the organization creator can provision the owner.".to_string(),
        });
    }
    let name = organization
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Organization")
        .to_string();

    let mut tx = state.pool.begin().await?;
    let legacy_match = state.auth.legacy_clerk_org_id.as_deref() == Some(clerk_org_id.as_str());
    let existing_by_clerk: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT id, status, clerk_org_id FROM organizations
         WHERE clerk_org_id = $1 FOR UPDATE",
    )
    .bind(&clerk_org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let legacy_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1)")
            .bind(LEGACY_ORGANIZATION_ID)
            .fetch_one(&mut *tx)
            .await?;

    let organization_id = if let Some((id, status, existing_clerk_id)) = existing_by_clerk {
        if status == "active" && existing_clerk_id.as_deref() == Some(clerk_org_id.as_str()) {
            let owner: Option<Uuid> = sqlx::query_scalar(
                "SELECT user_id FROM organization_memberships
                 WHERE organization_id = $1 AND role = 'OWNER' AND status = 'active'",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            if owner != Some(user.user_id) {
                return Err(AppError::Conflict {
                    code: "organization_already_provisioned",
                    message: "This organization already has an owner.".to_string(),
                    details: None,
                });
            }
        }

        let target_id = if legacy_match && id != LEGACY_ORGANIZATION_ID {
            if !legacy_exists || status == "active" {
                return Err(AppError::Conflict {
                    code: "legacy_organization_conflict",
                    message: "The legacy organization could not be mapped safely.".to_string(),
                    details: None,
                });
            }
            sqlx::query(
                "UPDATE organization_memberships
                 SET organization_id = $1, updated_at = now()
                 WHERE organization_id = $2",
            )
            .bind(LEGACY_ORGANIZATION_ID)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE organizations
                 SET clerk_org_id = 'merged-' || id::text, status = 'deleted', updated_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
            LEGACY_ORGANIZATION_ID
        } else {
            id
        };

        sqlx::query(
            "UPDATE organizations
             SET clerk_org_id = $2, name = $3, status = 'pending_owner',
                 created_by_clerk_user_id = $4, updated_at = now()
             WHERE id = $1",
        )
        .bind(target_id)
        .bind(&clerk_org_id)
        .bind(&name)
        .bind(&user.clerk_user_id)
        .execute(&mut *tx)
        .await?;
        target_id
    } else if legacy_match && legacy_exists {
        sqlx::query(
            "UPDATE organizations
             SET clerk_org_id = $2, name = $3, status = 'pending_owner',
                 created_by_clerk_user_id = $4, updated_at = now()
             WHERE id = $1",
        )
        .bind(LEGACY_ORGANIZATION_ID)
        .bind(&clerk_org_id)
        .bind(&name)
        .bind(&user.clerk_user_id)
        .execute(&mut *tx)
        .await?;
        LEGACY_ORGANIZATION_ID
    } else {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO organizations
             (id, clerk_org_id, name, status, created_by_clerk_user_id)
             VALUES ($1, $2, $3, 'pending_owner', $4)",
        )
        .bind(id)
        .bind(&clerk_org_id)
        .bind(&name)
        .bind(&user.clerk_user_id)
        .execute(&mut *tx)
        .await?;
        id
    };

    sqlx::query(
        "INSERT INTO organization_memberships (organization_id, user_id, role, status)
         VALUES ($1, $2, 'OWNER', 'active')
         ON CONFLICT (organization_id, user_id)
         DO UPDATE SET role = 'OWNER', status = 'active', revoked_at = NULL, updated_at = now()",
    )
    .bind(organization_id)
    .bind(user.user_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE organizations
         SET status = 'active', owner_provisioned_at = now(), updated_at = now()
         WHERE id = $1",
    )
    .bind(organization_id)
    .execute(&mut *tx)
    .await?;

    audit::record_in_transaction(
        &mut tx,
        &AuditEvent {
            organization_id,
            actor_clerk_user_id: Some(&user.clerk_user_id),
            actor_role: Some("OWNER"),
            action: "organization.owner_provisioned",
            target_type: Some("organization"),
            target_id: Some(&clerk_org_id),
            metadata: json!({ "clerk_org_id": clerk_org_id }),
            event_key: Some(format!(
                "provision:{organization_id}:{}",
                user.clerk_user_id
            )),
        },
    )
    .await?;
    tx.commit().await?;

    me(State(state), user).await
}

#[utoipa::path(
    get,
    path = "/api/v1/organization/members",
    tag = "organizations",
    responses((status = 200, body = [MemberDto]))
)]
pub async fn list_members(
    State(state): State<AppState>,
    org: OrgContext,
) -> Result<Json<Vec<MemberDto>>, AppError> {
    org.require("members.read")?;
    let rows = sqlx::query_as::<
        _,
        (
            Uuid,
            Uuid,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            String,
            String,
            chrono::DateTime<chrono::Utc>,
        ),
    >(
        "SELECT m.id, u.id, u.clerk_user_id, u.email, u.first_name, u.last_name,
                u.image_url, m.role, m.status, m.created_at
         FROM organization_memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.organization_id = $1
         ORDER BY m.role = 'OWNER' DESC, m.created_at",
    )
    .bind(org.organization_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|row| MemberDto {
                membership_id: row.0,
                user_id: row.1,
                clerk_user_id: row.2,
                email: row.3,
                first_name: row.4,
                last_name: row.5,
                image_url: row.6,
                role: row.7,
                status: row.8,
                created_at: row.9,
            })
            .collect(),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/organization/invitations",
    tag = "organizations",
    responses((status = 200, description = "Clerk organization invitations"))
)]
pub async fn list_invitations(
    State(state): State<AppState>,
    org: OrgContext,
) -> Result<Json<Value>, AppError> {
    org.require("members.read")?;
    let clerk = state
        .auth
        .clerk
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Clerk is not configured.".to_string()))?;
    let invitations = clerk
        .list_invitations(&org.clerk_org_id, 100, 0)
        .await
        .map_err(map_clerk_error)?;
    Ok(Json(invitations))
}

#[utoipa::path(
    post,
    path = "/api/v1/organization/invitations",
    tag = "organizations",
    request_body = InviteMemberRequest,
    responses((status = 201, description = "Invitation created"))
)]
pub async fn create_invitation(
    State(state): State<AppState>,
    org: OrgContext,
    Json(request): Json<InviteMemberRequest>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    org.require("members.invite")?;
    let email = request.email_address.trim();
    if email.is_empty() || !email.contains('@') {
        return Err(AppError::InvalidRequest(
            "A valid email_address is required.".to_string(),
        ));
    }
    let clerk = state
        .auth
        .clerk
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Clerk is not configured.".to_string()))?;
    let invitation = clerk
        .create_invitation(&org.clerk_org_id, email)
        .await
        .map_err(map_clerk_error)?;
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "member.invited",
            target_type: Some("invitation"),
            target_id: invitation.get("id").and_then(Value::as_str),
            metadata: json!({ "email_domain": email.split('@').nth(1) }),
            event_key: invitation
                .get("id")
                .and_then(Value::as_str)
                .map(|id| format!("invite:{id}")),
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(invitation)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organization/invitations/{id}",
    tag = "organizations",
    params(("id" = String, Path, description = "Clerk invitation identifier")),
    responses((status = 204, description = "Invitation revoked"))
)]
pub async fn revoke_invitation(
    State(state): State<AppState>,
    org: OrgContext,
    Path(invitation_id): Path<String>,
) -> Result<StatusCode, AppError> {
    org.require("members.invite")?;
    validate_clerk_id(&invitation_id, "")?;
    let clerk = state
        .auth
        .clerk
        .as_ref()
        .ok_or_else(|| AppError::ServiceUnavailable("Clerk is not configured.".to_string()))?;
    clerk
        .revoke_invitation(&org.clerk_org_id, &invitation_id)
        .await
        .map_err(map_clerk_error)?;
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "member.invitation_revoked",
            target_type: Some("invitation"),
            target_id: Some(&invitation_id),
            metadata: json!({}),
            event_key: Some(format!("invite-revoke:{invitation_id}")),
        },
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/organization/members/{id}",
    tag = "organizations",
    params(("id" = Uuid, Path, description = "Membership identifier")),
    responses((status = 204, description = "Member removed"))
)]
pub async fn remove_member(
    State(state): State<AppState>,
    org: OrgContext,
    Path(membership_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    org.require("members.remove")?;
    let target: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT user_id, role, clerk_membership_id
         FROM organization_memberships
         WHERE id = $1 AND organization_id = $2 AND status = 'active'
         FOR UPDATE",
    )
    .bind(membership_id)
    .bind(org.organization_id)
    .fetch_optional(&state.pool)
    .await?;
    let Some((target_user_id, target_role, clerk_membership_id)) = target else {
        return Err(AppError::NotFound("Member was not found.".to_string()));
    };
    if target_user_id == org.user_id {
        return Err(AppError::InvalidRequest(
            "You cannot remove yourself.".to_string(),
        ));
    }
    if target_role == "OWNER" {
        return Err(AppError::Forbidden {
            code: "owner_transfer_required",
            message: "Use ownership transfer before changing the owner.".to_string(),
        });
    }
    if let (Some(clerk), Some(clerk_membership_id)) =
        (state.auth.clerk.as_ref(), clerk_membership_id.as_deref())
    {
        clerk
            .remove_membership(&org.clerk_org_id, clerk_membership_id)
            .await
            .map_err(map_clerk_error)?;
    }
    sqlx::query(
        "UPDATE organization_memberships
         SET status = 'revoked', revoked_at = now(), updated_at = now()
         WHERE id = $1 AND organization_id = $2",
    )
    .bind(membership_id)
    .bind(org.organization_id)
    .execute(&state.pool)
    .await?;
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "member.removed",
            target_type: Some("membership"),
            target_id: Some(&membership_id.to_string()),
            metadata: json!({ "user_id": target_user_id }),
            event_key: Some(format!("member-remove:{membership_id}")),
        },
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    patch,
    path = "/api/v1/organization/members/{id}/role",
    tag = "organizations",
    params(("id" = Uuid, Path, description = "Membership identifier")),
    request_body = UpdateRoleRequest,
    responses((status = 200, description = "Role updated"))
)]
pub async fn update_member_role(
    State(state): State<AppState>,
    org: OrgContext,
    Path(membership_id): Path<Uuid>,
    Json(request): Json<UpdateRoleRequest>,
) -> Result<Json<Value>, AppError> {
    org.require("roles.manage")?;
    let role = request.role.trim().to_ascii_uppercase();
    if !matches!(
        role.as_str(),
        "ADMIN" | "FINANCE_MANAGER" | "FINANCE_EXECUTIVE" | "VIEWER"
    ) {
        return Err(AppError::InvalidRequest(
            "role must be ADMIN, FINANCE_MANAGER, FINANCE_EXECUTIVE or VIEWER; use ownership transfer for OWNER."
                .to_string(),
        ));
    }
    let current: Option<String> = sqlx::query_scalar(
        "SELECT role FROM organization_memberships
         WHERE id = $1 AND organization_id = $2 AND status = 'active'",
    )
    .bind(membership_id)
    .bind(org.organization_id)
    .fetch_optional(&state.pool)
    .await?;
    match current.as_deref() {
        Some("OWNER") => {
            return Err(AppError::Forbidden {
                code: "owner_transfer_required",
                message: "Use ownership transfer before changing the owner.".to_string(),
            })
        }
        Some(_) => {}
        None => return Err(AppError::NotFound("Member was not found.".to_string())),
    }
    let result = sqlx::query(
        "UPDATE organization_memberships
         SET role = $3, updated_at = now()
         WHERE id = $1 AND organization_id = $2 AND status = 'active'",
    )
    .bind(membership_id)
    .bind(org.organization_id)
    .bind(&role)
    .execute(&state.pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Member was not found.".to_string()));
    }
    audit::record(
        &state.pool,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "member.role_changed",
            target_type: Some("membership"),
            target_id: Some(&membership_id.to_string()),
            metadata: json!({ "role": role }),
            event_key: Some(format!(
                "member-role:{membership_id}:{role}:{}",
                chrono::Utc::now().timestamp_millis()
            )),
        },
    )
    .await?;
    Ok(Json(json!({ "id": membership_id, "role": role })))
}

#[utoipa::path(
    post,
    path = "/api/v1/organization/ownership/transfer",
    tag = "organizations",
    request_body = TransferOwnershipRequest,
    responses((status = 200, description = "Ownership transferred"))
)]
pub async fn transfer_ownership(
    State(state): State<AppState>,
    org: OrgContext,
    Json(request): Json<TransferOwnershipRequest>,
) -> Result<Json<Value>, AppError> {
    if org.role != "OWNER" {
        return Err(AppError::Forbidden {
            code: "forbidden",
            message: "Only the current owner can transfer ownership.".to_string(),
        });
    }
    if request.membership_id == org.membership_id {
        return Err(AppError::InvalidRequest(
            "Choose a different member as the new owner.".to_string(),
        ));
    }
    let mut tx = state.pool.begin().await?;
    let target: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, role FROM organization_memberships
         WHERE id = $1 AND organization_id = $2 AND status = 'active'
         FOR UPDATE",
    )
    .bind(request.membership_id)
    .bind(org.organization_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((target_id, target_role)) = target else {
        return Err(AppError::NotFound("Member was not found.".to_string()));
    };
    if target_role == "OWNER" {
        return Err(AppError::Conflict {
            code: "already_owner",
            message: "That member is already the owner.".to_string(),
            details: None,
        });
    }
    sqlx::query(
        "UPDATE organization_memberships SET role = 'ADMIN', updated_at = now()
         WHERE id = $1 AND organization_id = $2",
    )
    .bind(org.membership_id)
    .bind(org.organization_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE organization_memberships SET role = 'OWNER', updated_at = now()
         WHERE id = $1 AND organization_id = $2",
    )
    .bind(target_id)
    .bind(org.organization_id)
    .execute(&mut *tx)
    .await?;
    audit::record_in_transaction(
        &mut tx,
        &AuditEvent {
            organization_id: org.organization_id,
            actor_clerk_user_id: Some(&org.clerk_user_id),
            actor_role: Some(&org.role),
            action: "organization.ownership_transferred",
            target_type: Some("membership"),
            target_id: Some(&target_id.to_string()),
            metadata: json!({ "previous_membership_id": org.membership_id }),
            event_key: Some(format!(
                "owner-transfer:{}:{target_id}:{}",
                org.organization_id,
                chrono::Utc::now().timestamp_millis()
            )),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "owner_membership_id": target_id })))
}

#[utoipa::path(
    get,
    path = "/api/v1/organization/audit",
    tag = "organizations",
    responses((status = 200, description = "Organization audit log"))
)]
pub async fn list_audit(
    State(state): State<AppState>,
    org: OrgContext,
) -> Result<Json<Value>, AppError> {
    org.require("audit.read")?;
    let rows: Vec<AuditRow> = sqlx::query_as(
        "SELECT id, actor_clerk_user_id, actor_role, action, target_type, target_id,
                metadata, created_at
         FROM audit_logs
         WHERE organization_id = $1
         ORDER BY created_at DESC
         LIMIT 200",
    )
    .bind(org.organization_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|row| json!({
            "id": row.0,
            "actor_clerk_user_id": row.1,
            "actor_role": row.2,
            "action": row.3,
            "target_type": row.4,
            "target_id": row.5,
            "metadata": row.6,
            "created_at": row.7,
        }))
        .collect::<Vec<_>>())))
}

fn validate_clerk_id(value: &str, prefix: &str) -> Result<(), AppError> {
    let valid = !value.is_empty()
        && value.len() <= 128
        && value.starts_with(prefix)
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::InvalidRequest(
            "Invalid Clerk identifier.".to_string(),
        ))
    }
}

fn map_clerk_error(error: ClerkApiError) -> AppError {
    match error {
        ClerkApiError::NotFound => AppError::NotFound("Clerk resource was not found.".to_string()),
        ClerkApiError::Status { status, message } if status < 500 => {
            AppError::InvalidRequest(format!("Clerk rejected the request: {message}"))
        }
        other => {
            tracing::warn!(error = %other, "Clerk API request failed");
            AppError::ServiceUnavailable("Clerk is temporarily unavailable.".to_string())
        }
    }
}
