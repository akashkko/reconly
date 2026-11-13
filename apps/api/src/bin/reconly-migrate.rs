use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    dotenvy::from_filename_override(".env.local").ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "reconly_migrate=info,sqlx=warn".to_string().into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let database_url = std::env::var("DATABASE_URL_UNPOOLED")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .map_err(|_| "DATABASE_URL or DATABASE_URL_UNPOOLED must be set")?;
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&database_url)
        .await?;

    sqlx::query("SELECT pg_advisory_lock(hashtext('reconly-migrate'))")
        .execute(&pool)
        .await?;
    let result = sqlx::migrate!("../../migrations").run(&pool).await;
    let _ = sqlx::query("SELECT pg_advisory_unlock(hashtext('reconly-migrate'))")
        .execute(&pool)
        .await;
    result?;

    tracing::info!("database migrations complete");
    Ok(())
}
