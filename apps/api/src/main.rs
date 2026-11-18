use reconly_api::{app, auth::AuthState, config::Config, AppState};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    dotenvy::from_filename_override(".env.local").ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "reconly_api=info,tower_http=info,sqlx=warn"
                    .to_string()
                    .into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;

    let applied_version: Option<i64> =
        sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations WHERE success")
            .fetch_one(&pool)
            .await?;
    if applied_version.unwrap_or_default() < reconly_api::REQUIRED_MIGRATION_VERSION {
        return Err(
            "database schema is behind; run reconly-migrate before starting the API".into(),
        );
    }

    let auth = AuthState::from_config(&config)?;
    let state = AppState {
        pool,
        max_upload_bytes: config.max_upload_bytes,
        max_csv_rows: config.max_csv_rows,
        cors_allowed_origins: config.cors_allowed_origins,
        auth,
        pdf_engine: Some(std::sync::Arc::new(reconly_api::pdf::SystemPdfEngine)),
        pdf_limits: reconly_api::pdf::PdfLimits {
            max_pages: config.max_pdf_pages,
            ocr_dpi: config.pdf_ocr_dpi,
            ocr_languages: config.pdf_ocr_languages,
        },
    };

    let worker_state = state.clone();
    tokio::spawn(async move {
        let mut webhook_interval = tokio::time::interval(std::time::Duration::from_secs(60));
        let mut reconciliation_interval =
            tokio::time::interval(std::time::Duration::from_secs(15 * 60));
        loop {
            tokio::select! {
                _ = webhook_interval.tick() => {
                    reconly_api::routes::webhooks::retry_due_events(&worker_state).await;
                }
                _ = reconciliation_interval.tick() => {
                    reconly_api::reconcile::run_membership_reconciliation(&worker_state).await;
                }
            }
        }
    });

    let listener = TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!(port = config.port, "Reconly API listening");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!("failed to listen for Ctrl-C: {error}");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!("failed to listen for SIGTERM: {error}");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }

    tracing::info!("shutdown signal received");
}
