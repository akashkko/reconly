pub mod config;
pub mod db;
pub mod dto;
pub mod error;
pub mod reporting;
pub mod routes;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method},
    routing::get,
    Router,
};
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
use crate::routes::analytics::{
    ActivityPoint, AnalyticsResponse, AnalyticsTotals, ExposurePoint, FindingItem,
    FindingsResponse, MatchedValueAnalytics, MonthlyPoint, StatusCount, ValuePoint,
};
use crate::routes::exceptions::{
    ExceptionDetail, ExceptionHistoryDto, ExceptionListItem, ExceptionListResponse,
    ExceptionNoteDto,
};
use crate::routes::imports::{ImportHistoryItem, ImportHistoryResponse};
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
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT]);
    let body_limit = state.max_upload_bytes.saturating_add(1024 * 1024);

    Router::new()
        .route("/health", get(routes::health))
        .route("/ready", get(routes::ready))
        .nest(
            "/api/v1",
            Router::new()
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
        )
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(DefaultBodyLimit::max(body_limit))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
