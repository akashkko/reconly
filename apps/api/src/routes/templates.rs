use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use reconciliation_core::csv_import::ColumnMapping;
use serde::{Deserialize, Serialize};
use sqlx::types::Json as SqlJson;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::auth::context::OrgContext;
use crate::error::AppError;
use crate::AppState;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportTemplateDto {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    #[schema(value_type = Object)]
    pub column_mapping: ColumnMapping,
    pub date_format: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTemplateRequest {
    pub name: String,
    pub kind: String,
    #[schema(value_type = Object)]
    pub column_mapping: ColumnMapping,
    pub date_format: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateTemplateRequest {
    pub name: String,
    #[schema(value_type = Object)]
    pub column_mapping: ColumnMapping,
    pub date_format: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TemplateListQuery {
    pub kind: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct TemplateRow {
    id: Uuid,
    name: String,
    kind: String,
    column_mapping: SqlJson<ColumnMapping>,
    date_format: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<TemplateRow> for ImportTemplateDto {
    fn from(row: TemplateRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            kind: row.kind,
            column_mapping: row.column_mapping.0,
            date_format: row.date_format,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/import-templates",
    tag = "imports",
    params(TemplateListQuery),
    responses((status = 200, body = [ImportTemplateDto]))
)]
pub async fn list_templates(
    State(state): State<AppState>,
    org: OrgContext,
    Query(query): Query<TemplateListQuery>,
) -> Result<Json<Vec<ImportTemplateDto>>, AppError> {
    org.require("imports.read")?;
    let kind = validate_kind(query.kind.as_deref(), false)?;
    let rows = sqlx::query_as::<_, TemplateRow>(
        "SELECT id, name, kind, column_mapping, date_format, created_at, updated_at
         FROM import_templates
         WHERE organization_id = $1 AND ($2::text IS NULL OR kind = $2)
         ORDER BY kind, updated_at DESC",
    )
    .bind(org.organization_id)
    .bind(kind)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter().map(ImportTemplateDto::from).collect(),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/import-templates",
    tag = "imports",
    request_body = CreateTemplateRequest,
    responses((status = 201, body = ImportTemplateDto))
)]
pub async fn create_template(
    State(state): State<AppState>,
    org: OrgContext,
    Json(request): Json<CreateTemplateRequest>,
) -> Result<(StatusCode, Json<ImportTemplateDto>), AppError> {
    org.require("templates.manage")?;
    let name = clean_name(&request.name)?;
    let kind = validate_kind(Some(&request.kind), true)?
        .ok_or_else(|| AppError::InvalidRequest("kind is required.".to_string()))?;
    validate_mapping(kind, &request.column_mapping)?;
    let date_format = clean_date_format(request.date_format)?;
    ensure_name_available(&state, org.organization_id, kind, &name, None).await?;

    let row = sqlx::query_as::<_, TemplateRow>(
        "INSERT INTO import_templates
         (id, organization_id, name, kind, column_mapping, date_format)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, name, kind, column_mapping, date_format, created_at, updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(org.organization_id)
    .bind(&name)
    .bind(kind)
    .bind(SqlJson(request.column_mapping))
    .bind(&date_format)
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(ImportTemplateDto::from(row))))
}

#[utoipa::path(
    put,
    path = "/api/v1/import-templates/{id}",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Template identifier")),
    request_body = UpdateTemplateRequest,
    responses((status = 200, body = ImportTemplateDto))
)]
pub async fn update_template(
    State(state): State<AppState>,
    org: OrgContext,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateTemplateRequest>,
) -> Result<Json<ImportTemplateDto>, AppError> {
    org.require("templates.manage")?;
    let name = clean_name(&request.name)?;
    let date_format = clean_date_format(request.date_format)?;
    let existing = sqlx::query_as::<_, (String,)>(
        "SELECT kind FROM import_templates WHERE id = $1 AND organization_id = $2",
    )
    .bind(id)
    .bind(org.organization_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Import template was not found.".to_string()))?;
    let kind = existing.0.as_str();
    validate_mapping(kind, &request.column_mapping)?;
    ensure_name_available(&state, org.organization_id, kind, &name, Some(id)).await?;

    let row = sqlx::query_as::<_, TemplateRow>(
        "UPDATE import_templates
         SET name = $3, column_mapping = $4, date_format = $5, updated_at = now()
         WHERE id = $1 AND organization_id = $2
         RETURNING id, name, kind, column_mapping, date_format, created_at, updated_at",
    )
    .bind(id)
    .bind(org.organization_id)
    .bind(&name)
    .bind(SqlJson(request.column_mapping))
    .bind(&date_format)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(ImportTemplateDto::from(row)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/import-templates/{id}",
    tag = "imports",
    params(("id" = Uuid, Path, description = "Template identifier")),
    responses((status = 204, description = "Template deleted"))
)]
pub async fn delete_template(
    State(state): State<AppState>,
    org: OrgContext,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    org.require("templates.manage")?;
    let result = sqlx::query("DELETE FROM import_templates WHERE id = $1 AND organization_id = $2")
        .bind(id)
        .bind(org.organization_id)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(
            "Import template was not found.".to_string(),
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

fn validate_kind(value: Option<&str>, required: bool) -> Result<Option<&'static str>, AppError> {
    let Some(value) = value else {
        if required {
            return Err(AppError::InvalidRequest("kind is required.".to_string()));
        }
        return Ok(None);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "invoice" => Ok(Some("invoice")),
        "payment" => Ok(Some("payment")),
        _ => Err(AppError::InvalidRequest(
            "kind must be 'invoice' or 'payment'.".to_string(),
        )),
    }
}

fn clean_name(value: &str) -> Result<String, AppError> {
    let name = value.trim();
    if name.is_empty() {
        return Err(AppError::InvalidRequest(
            "Template name is required.".to_string(),
        ));
    }
    if name.chars().count() > 100 {
        return Err(AppError::InvalidRequest(
            "Template name must be 100 characters or fewer.".to_string(),
        ));
    }
    Ok(name.to_string())
}

fn clean_date_format(value: Option<String>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > 50 {
        return Err(AppError::InvalidRequest(
            "date_format must be 50 characters or fewer.".to_string(),
        ));
    }
    Ok(Some(trimmed.to_string()))
}

fn validate_mapping(kind: &str, mapping: &ColumnMapping) -> Result<(), AppError> {
    let required: &[(&str, &Option<String>)] = if kind == "invoice" {
        &[
            ("invoice_number", &mapping.invoice_number),
            ("supplier_name", &mapping.supplier_name),
            ("invoice_date", &mapping.invoice_date),
            ("amount", &mapping.amount),
            ("currency", &mapping.currency),
        ]
    } else {
        &[
            ("supplier_name", &mapping.supplier_name),
            ("payment_date", &mapping.payment_date),
            ("amount", &mapping.amount),
            ("currency", &mapping.currency),
        ]
    };
    for (field, value) in required {
        if value
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .is_empty()
        {
            return Err(AppError::InvalidRequest(format!(
                "Template is missing required mapping '{field}'."
            )));
        }
    }
    Ok(())
}

async fn ensure_name_available(
    state: &AppState,
    organization_id: Uuid,
    kind: &str,
    name: &str,
    excluding: Option<Uuid>,
) -> Result<(), AppError> {
    let existing = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
            SELECT 1 FROM import_templates
            WHERE organization_id = $1 AND kind = $2 AND lower(name) = lower($3)
              AND ($4::uuid IS NULL OR id <> $4)
         )",
    )
    .bind(organization_id)
    .bind(kind)
    .bind(name)
    .bind(excluding)
    .fetch_one(&state.pool)
    .await?;
    if existing {
        return Err(AppError::Conflict {
            code: "template_name_taken",
            message: "A template with that name already exists for this import type.".to_string(),
            details: None,
        });
    }
    Ok(())
}
