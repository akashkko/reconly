use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AuditEvent<'a> {
    pub organization_id: Uuid,
    pub actor_clerk_user_id: Option<&'a str>,
    pub actor_role: Option<&'a str>,
    pub action: &'a str,
    pub target_type: Option<&'a str>,
    pub target_id: Option<&'a str>,
    pub metadata: Value,
    pub event_key: Option<String>,
}

pub async fn record(pool: &PgPool, event: &AuditEvent<'_>) -> Result<(), sqlx::Error> {
    insert(pool, event).await
}

pub async fn record_in_transaction(
    connection: &mut PgConnection,
    event: &AuditEvent<'_>,
) -> Result<(), sqlx::Error> {
    insert(&mut *connection, event).await
}

async fn insert<'e, E>(executor: E, event: &AuditEvent<'_>) -> Result<(), sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO audit_logs
         (organization_id, actor_clerk_user_id, actor_role, action, target_type, target_id,
          metadata, event_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT DO NOTHING",
    )
    .bind(event.organization_id)
    .bind(event.actor_clerk_user_id)
    .bind(event.actor_role)
    .bind(event.action)
    .bind(event.target_type)
    .bind(event.target_id)
    .bind(&event.metadata)
    .bind(&event.event_key)
    .execute(executor)
    .await?;
    Ok(())
}
