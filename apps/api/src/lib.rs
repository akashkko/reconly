pub mod config;
pub mod db;
pub mod dto;
pub mod error;
pub mod routes;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method},
    routing::{get, post},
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
        routes::analytics::get_analytics,
        routes::analytics::list_findings,
        routes::imports::create_import,
        routes::reconciliations::create_reconciliation,
        routes::reconciliations::list_reconciliations,
        routes::reconciliations::get_reconciliation,
        routes::reconciliations::export_reconciliation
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
        FindingsResponse
    )),
    tags(
        (name = "system", description = "Health and operational endpoints"),
        (name = "analytics", description = "Aggregated reconciliation analytics and findings"),
        (name = "imports", description = "CSV invoice and payment imports"),
        (name = "reconciliations", description = "Deterministic reconciliation runs")
    )
)]
pub struct ApiDoc;

pub fn app(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(state.cors_allowed_origins.clone()))
        .allow_methods([Method::GET, Method::POST])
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
                .route("/imports", post(routes::imports::create_import))
                .route(
                    "/reconciliations",
                    get(routes::reconciliations::list_reconciliations)
                        .post(routes::reconciliations::create_reconciliation),
                )
                .route(
                    "/reconciliations/{id}",
                    get(routes::reconciliations::get_reconciliation),
                )
                .route(
                    "/reconciliations/{id}/export.csv",
                    get(routes::reconciliations::export_reconciliation),
                ),
        )
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(DefaultBodyLimit::max(body_limit))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
