use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{error::AppError, AppState};

use super::{jwt::AuthError, permissions_for, AuthMode};

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub clerk_user_id: String,
    pub session_id: Option<String>,
    pub clerk_org_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OrgContext {
    pub user_id: Uuid,
    pub clerk_user_id: String,
    pub organization_id: Uuid,
    pub clerk_org_id: String,
    pub membership_id: Uuid,
    pub role: String,
    pub permissions: Vec<String>,
}

impl OrgContext {
    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.iter().any(|value| value == permission)
    }

    pub fn require(&self, permission: &str) -> Result<(), AppError> {
        if self.has_permission(permission) {
            Ok(())
        } else {
            Err(AppError::Forbidden {
                code: "forbidden",
                message: format!(
                    "You do not have permission to perform this action. Required permission: {permission}."
                ),
            })
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match state.auth.mode {
            AuthMode::Test => Ok(Self {
                user_id: Uuid::nil(),
                clerk_user_id: "test-user".to_string(),
                session_id: None,
                clerk_org_id: Some("test-org".to_string()),
            }),
            AuthMode::Disabled => Err(AppError::Unauthorized),
            AuthMode::Clerk => {
                let token = bearer_token(parts)?;
                let verifier = state.auth.verifier.as_ref().ok_or(AppError::Unauthorized)?;
                let claims = verifier.verify(token).await.map_err(map_auth_error)?;
                let user_id = upsert_user(&state.pool, &claims.sub).await?;
                Ok(Self {
                    user_id,
                    clerk_user_id: claims.sub,
                    session_id: claims.sid,
                    clerk_org_id: claims.org_id,
                })
            }
        }
    }
}

impl FromRequestParts<AppState> for OrgContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;

        if matches!(state.auth.mode, AuthMode::Test) {
            let role = state.auth.test_role.clone();
            return Ok(Self {
                user_id: user.user_id,
                clerk_user_id: user.clerk_user_id,
                organization_id: state.auth.test_organization_id,
                clerk_org_id: "test-org".to_string(),
                membership_id: Uuid::nil(),
                permissions: permissions_for(&role)
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                role,
            });
        }

        let Some(clerk_org_id) = user.clerk_org_id.clone() else {
            let memberships: Vec<(Uuid, String, Uuid, String)> = sqlx::query_as(
                "SELECT o.id, o.clerk_org_id, m.id, m.role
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
            if memberships.len() == 1 {
                let (organization_id, clerk_org_id, membership_id, role) =
                    memberships.into_iter().next().expect("one membership");
                return Ok(Self {
                    user_id: user.user_id,
                    clerk_user_id: user.clerk_user_id,
                    organization_id,
                    clerk_org_id,
                    membership_id,
                    permissions: permissions_for(&role)
                        .into_iter()
                        .map(ToOwned::to_owned)
                        .collect(),
                    role,
                });
            }
            return Err(AppError::Forbidden {
                code: "organization_required",
                message: "Select an organization before continuing.".to_string(),
            });
        };

        let org: Option<(Uuid, String)> =
            sqlx::query_as("SELECT id, status FROM organizations WHERE clerk_org_id = $1")
                .bind(&clerk_org_id)
                .fetch_optional(&state.pool)
                .await?;
        let Some((organization_id, status)) = org else {
            return Err(AppError::Forbidden {
                code: "organization_required",
                message: "The organization has not been provisioned yet.".to_string(),
            });
        };
        if status == "deleted" {
            return Err(AppError::Forbidden {
                code: "organization_deleted",
                message: "This organization is no longer available.".to_string(),
            });
        }
        if status != "active" {
            return Err(AppError::Forbidden {
                code: "organization_pending",
                message: "Complete organization setup before continuing.".to_string(),
            });
        }

        let membership: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT m.id, m.role
             FROM organization_memberships m
             JOIN users u ON u.id = m.user_id AND u.status = 'active'
             WHERE m.organization_id = $1 AND m.user_id = $2 AND m.status = 'active'",
        )
        .bind(organization_id)
        .bind(user.user_id)
        .fetch_optional(&state.pool)
        .await?;
        let Some((membership_id, role)) = membership else {
            return Err(AppError::Forbidden {
                code: "membership_inactive",
                message: "Your organization membership is not active.".to_string(),
            });
        };

        Ok(Self {
            user_id: user.user_id,
            clerk_user_id: user.clerk_user_id,
            organization_id,
            clerk_org_id,
            membership_id,
            permissions: permissions_for(&role)
                .into_iter()
                .map(ToOwned::to_owned)
                .collect(),
            role,
        })
    }
}

fn bearer_token(parts: &Parts) -> Result<&str, AppError> {
    let value = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))
        .ok_or(AppError::Unauthorized)?;
    if token.trim().is_empty() {
        return Err(AppError::Unauthorized);
    }
    Ok(token.trim())
}

async fn upsert_user(pool: &PgPool, clerk_user_id: &str) -> Result<Uuid, AppError> {
    let id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (clerk_user_id)
         VALUES ($1)
         ON CONFLICT (clerk_user_id) DO UPDATE SET updated_at = now()
         RETURNING id",
    )
    .bind(clerk_user_id)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

fn map_auth_error(error: AuthError) -> AppError {
    match error {
        AuthError::MissingToken | AuthError::InvalidToken => AppError::Unauthorized,
        AuthError::NoOrganization => AppError::Forbidden {
            code: "organization_required",
            message: "Select an organization before continuing.".to_string(),
        },
        AuthError::Unavailable => AppError::ServiceUnavailable(
            "The identity provider is temporarily unavailable.".to_string(),
        ),
    }
}
