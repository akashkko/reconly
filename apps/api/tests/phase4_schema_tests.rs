use sqlx::PgPool;
use uuid::Uuid;

const LEGACY_ORG_ID: Uuid = Uuid::from_u128(1);

#[sqlx::test(migrations = "../../migrations")]
async fn phase4_schema_has_identity_tenancy_and_legacy_owner(pool: PgPool) {
    let legacy_org: (Uuid, String, String) =
        sqlx::query_as("SELECT id, name, status FROM organizations WHERE id = $1")
            .bind(LEGACY_ORG_ID)
            .fetch_one(&pool)
            .await
            .expect("legacy organization should be created by migration");
    assert_eq!(legacy_org.0, LEGACY_ORG_ID);
    assert_eq!(legacy_org.1, "Legacy Reconly Workspace");
    assert_eq!(legacy_org.2, "pending_owner");

    for table in [
        "import_batches",
        "invoices",
        "payments",
        "reconciliations",
        "reconciliation_results",
        "exceptions",
        "exception_notes",
        "exception_history",
        "import_templates",
    ] {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.columns
             WHERE table_schema = 'public' AND table_name = $1
               AND column_name = 'organization_id' AND is_nullable = 'NO'",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .expect("schema query should succeed");
        assert_eq!(count, 1, "{table} must have a NOT NULL organization_id");
    }

    let required_tables: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables
         WHERE table_schema = 'public'
           AND table_name = ANY($1)",
    )
    .bind(
        &[
            "users",
            "organizations",
            "organization_memberships",
            "audit_logs",
            "clerk_webhook_events",
            "membership_reconciliation_runs",
        ][..],
    )
    .fetch_one(&pool)
    .await
    .expect("schema query should succeed");
    assert_eq!(required_tables, 6);

    let owner_index: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_indexes
         WHERE schemaname = 'public' AND tablename = 'organization_memberships'
           AND indexname = 'organization_memberships_one_active_owner_idx'",
    )
    .fetch_one(&pool)
    .await
    .expect("index query should succeed");
    assert_eq!(owner_index, 1);

    let audit_trigger: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_trigger
         WHERE tgname = 'audit_logs_no_mutation' AND NOT tgisinternal",
    )
    .fetch_one(&pool)
    .await
    .expect("trigger query should succeed");
    assert_eq!(audit_trigger, 1);
}
