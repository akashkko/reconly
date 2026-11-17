use sqlx::postgres::{PgConnection, PgPoolOptions};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const LEGACY_ORG_ID: &str = "00000000-0000-0000-0000-000000000001";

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

    let mut connection = pool.acquire().await?;
    lock(&mut connection).await?;
    let result = sqlx::migrate!("../../migrations")
        .run(&mut *connection)
        .await;
    let unlock_result = unlock(&mut connection).await;
    result?;
    unlock_result?;
    drop(connection);

    validate(&pool).await?;
    tracing::info!("database migrations complete and validated");
    Ok(())
}

async fn lock(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_lock(hashtext('reconly-migrate'))")
        .execute(&mut *connection)
        .await?;
    Ok(())
}

async fn unlock(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_unlock(hashtext('reconly-migrate'))")
        .execute(&mut *connection)
        .await?;
    Ok(())
}

async fn validate(pool: &sqlx::PgPool) -> Result<(), Box<dyn std::error::Error>> {
    let null_count: i64 = sqlx::query_scalar(
        "SELECT count(*)::bigint FROM (
            SELECT organization_id FROM import_batches
            UNION ALL SELECT organization_id FROM invoices
            UNION ALL SELECT organization_id FROM payments
            UNION ALL SELECT organization_id FROM reconciliations
            UNION ALL SELECT organization_id FROM reconciliation_results
            UNION ALL SELECT organization_id FROM exceptions
            UNION ALL SELECT organization_id FROM exception_notes
            UNION ALL SELECT organization_id FROM exception_history
            UNION ALL SELECT organization_id FROM import_templates
         ) AS owned_rows
         WHERE organization_id IS NULL",
    )
    .fetch_one(pool)
    .await?;
    if null_count != 0 {
        return Err(format!(
            "migration validation failed: {null_count} rows have null organization_id"
        )
        .into());
    }

    let legacy_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM organizations WHERE id = $1::uuid)")
            .bind(LEGACY_ORG_ID)
            .fetch_one(pool)
            .await?;
    if !legacy_exists {
        return Err("migration validation failed: legacy organization is missing".into());
    }

    let ownerless: i64 = sqlx::query_scalar(
        "SELECT count(*)::bigint FROM organizations o
         WHERE o.status = 'active'
           AND NOT EXISTS (
             SELECT 1 FROM organization_memberships m
             WHERE m.organization_id = o.id AND m.role = 'OWNER' AND m.status = 'active'
           )",
    )
    .fetch_one(pool)
    .await?;
    if ownerless != 0 {
        return Err(format!(
            "migration validation failed: {ownerless} active organizations have no owner"
        )
        .into());
    }
    Ok(())
}
