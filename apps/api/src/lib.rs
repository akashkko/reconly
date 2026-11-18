pub mod audit;
pub mod auth;
pub mod config;
pub mod db;

pub const REQUIRED_MIGRATION_VERSION: i64 = 5;
pub mod dto;
pub mod error;
pub mod pdf;
pub mod reconcile;
pub mod reporting;
pub mod routes;

use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use std::sync::Arc;

use sqlx::PgPool;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::dto::{
    ConfigDto, CreateReconciliationRequest, HealthResponse, ImportResponse, InvoiceDto,
    MatchCriteriaDto, PaymentDto, ReconciliationDetailDto, ReconciliationListDto,
    ReconciliationListItemDto, ResultDto, SummaryDto,
};
use crate::pdf::{Confidence, ExtractionMethod, PdfImportRow};
use crate::routes::analytics::{
    ActivityPoint, AnalyticsResponse, AnalyticsTotals, ExposurePoint, FindingItem,
    FindingsResponse, MatchedValueAnalytics, MonthlyPoint, StatusCount, ValuePoint,
};
use crate::routes::exceptions::{
    ExceptionDetail, ExceptionHistoryDto, ExceptionListItem, ExceptionListResponse,
    ExceptionNoteDto,
};
use crate::routes::imports::{ImportHistoryItem, ImportHistoryResponse};
use crate::routes::pdf_imports::PdfPreviewResponse;
use crate::routes::reconciliations::{ComparisonDeltas, ComparisonSide, ReconciliationComparison};
use crate::routes::search::{
    RecordDetailResponse, RecordResultItem, SearchResponse, SearchResultItem,
};
use crate::routes::templates::ImportTemplateDto;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub max_upload_bytes: usize,
    pub max_csv_rows: usize,
    pub cors_allowed_origins: Vec<HeaderValue>,
    pub auth: auth::AuthState,
    pub pdf_engine: Option<Arc<dyn pdf::PdfEngine>>,
    pub pdf_limits: pdf::PdfLimits,
}

#[derive(OpenApi)]
#[openapi(
    paths(
        routes::health,
        routes::ready,
        routes::search::search,
        routes::search::record_detail,
        routes::imports::list_imports,
        routes::templates::list_templates,
        routes::templates::create_template,
        routes::templates::update_template,
        routes::templates::delete_template,
        routes::exceptions::list_exceptions,
        routes::exceptions::get_exception,
        routes::exceptions::update_exception_status,
        routes::exceptions::add_exception_note,
        routes::analytics::get_analytics,
        routes::analytics::list_findings,
        routes::imports::create_import,
        routes::pdf_imports::preview_pdf_import,
        routes::pdf_imports::confirm_pdf_import,
        routes::reconciliations::create_reconciliation,
        routes::reconciliations::list_reconciliations,
        routes::reconciliations::compare_reconciliations,
        routes::reconciliations::get_reconciliation,
        routes::reconciliations::export_reconciliation,
        routes::reports::generate_report
    ),
    components(schemas(
        HealthResponse,
        ImportResponse,
        CreateReconciliationRequest,
        ConfigDto,
        SummaryDto,
        InvoiceDto,
        PaymentDto,
        MatchCriteriaDto,
        ResultDto,
        ReconciliationDetailDto,
        ReconciliationListItemDto,
        ReconciliationListDto,
        AnalyticsResponse,
        AnalyticsTotals,
        MatchedValueAnalytics,
        ValuePoint,
        ActivityPoint,
        StatusCount,
        ExposurePoint,
        MonthlyPoint,
        FindingItem,
        FindingsResponse,
        SearchResponse,
        SearchResultItem,
        RecordDetailResponse,
        RecordResultItem,
        ExceptionListItem,
        ExceptionListResponse,
        ExceptionDetail,
        ExceptionNoteDto,
        ExceptionHistoryDto,
        ImportHistoryItem,
        ImportHistoryResponse,
        PdfPreviewResponse,
        PdfImportRow,
        Confidence,
        ExtractionMethod,
        ImportTemplateDto,
        ComparisonSide,
        ComparisonDeltas,
        ReconciliationComparison
    )),
    tags(
        (name = "system", description = "Health and operational endpoints"),
        (name = "analytics", description = "Aggregated reconciliation analytics and findings"),
        (name = "search", description = "Global search and record details"),
        (name = "exceptions", description = "Exception inbox and investigation workflow"),
        (name = "reports", description = "CSV, XLSX and PDF financial reports"),
        (name = "imports", description = "CSV invoice and payment imports"),
        (name = "pdf-imports", description = "Reviewed PDF invoice and payment imports"),
        (name = "reconciliations", description = "Deterministic reconciliation runs")
    )
)]
pub struct ApiDoc;

pub fn app(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(state.cors_allowed_origins.clone()))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT, header::AUTHORIZATION]);
    let body_limit = state.max_upload_bytes.saturating_add(1024 * 1024);
    let docs_enabled = state.auth.docs_enabled;

    let router = Router::new()
        .route("/health", get(routes::health))
        .route("/ready", get(routes::ready))
        .nest(
            "/api/v1",
            Router::new()
                .route(
                    "/webhooks/clerk",
                    axum::routing::post(routes::webhooks::clerk),
                )
                .route("/me", get(routes::organizations::me))
                .route(
                    "/organizations/{clerk_org_id}/provision-owner",
                    axum::routing::post(routes::organizations::provision_owner),
                )
                .route(
                    "/organization/members",
                    get(routes::organizations::list_members),
                )
                .route(
                    "/organization/members/{id}",
                    axum::routing::delete(routes::organizations::remove_member),
                )
                .route(
                    "/organization/members/{id}/role",
                    axum::routing::patch(routes::organizations::update_member_role),
                )
                .route(
                    "/organization/invitations",
                    get(routes::organizations::list_invitations)
                        .post(routes::organizations::create_invitation),
                )
                .route(
                    "/organization/invitations/{id}",
                    axum::routing::delete(routes::organizations::revoke_invitation),
                )
                .route(
                    "/organization/ownership/transfer",
                    axum::routing::post(routes::organizations::transfer_ownership),
                )
                .route(
                    "/organization/audit",
                    get(routes::organizations::list_audit),
                )
                .route("/ops/webhooks", get(routes::ops::list_webhooks))
                .route(
                    "/ops/webhooks/{svix_id}/retry",
                    axum::routing::post(routes::ops::retry_webhook),
                )
                .route("/analytics", get(routes::analytics::get_analytics))
                .route("/findings", get(routes::analytics::list_findings))
                .route("/search", get(routes::search::search))
                .route(
                    "/records/{record_type}/{id}",
                    get(routes::search::record_detail),
                )
                .route("/exceptions", get(routes::exceptions::list_exceptions))
                .route("/exceptions/{id}", get(routes::exceptions::get_exception))
                .route(
                    "/exceptions/{id}/status",
                    axum::routing::patch(routes::exceptions::update_exception_status),
                )
                .route(
                    "/exceptions/{id}/notes",
                    axum::routing::post(routes::exceptions::add_exception_note),
                )
                .route(
                    "/imports",
                    get(routes::imports::list_imports).post(routes::imports::create_import),
                )
                .route(
                    "/imports/pdf/preview",
                    axum::routing::post(routes::pdf_imports::preview_pdf_import),
                )
                .route(
                    "/imports/pdf",
                    axum::routing::post(routes::pdf_imports::confirm_pdf_import),
                )
                .route(
                    "/import-templates",
                    get(routes::templates::list_templates).post(routes::templates::create_template),
                )
                .route(
                    "/import-templates/{id}",
                    axum::routing::put(routes::templates::update_template)
                        .delete(routes::templates::delete_template),
                )
                .route(
                    "/reconciliations",
                    get(routes::reconciliations::list_reconciliations)
                        .post(routes::reconciliations::create_reconciliation),
                )
                .route(
                    "/reconciliations/compare",
                    get(routes::reconciliations::compare_reconciliations),
                )
                .route(
                    "/reconciliations/{id}",
                    get(routes::reconciliations::get_reconciliation),
                )
                .route(
                    "/reconciliations/{id}/export.csv",
                    get(routes::reconciliations::export_reconciliation),
                )
                .route(
                    "/reconciliations/{id}/report",
                    get(routes::reports::generate_report),
                ),
        );

    let router = if docs_enabled {
        router.merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
    } else {
        router
    };

    router
        .layer(DefaultBodyLimit::max(body_limit))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            maintenance_gate,
        ))
        .with_state(state)
}

async fn maintenance_gate(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if state.auth.maintenance && request.uri().path().starts_with("/api/v1") {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error": {
                    "code": "maintenance",
                    "message": "Reconly is temporarily unavailable while it is upgraded."
                }
            })),
        )
            .into_response();
    }
    next.run(request).await
}
