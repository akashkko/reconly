-- Phase 4 identity, tenancy, audit and durable webhook processing.
-- This migration is safe on an empty test database and on the existing
-- single-tenant production database.

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    clerk_user_id TEXT NOT NULL UNIQUE,
    email TEXT,
    first_name TEXT,
    last_name TEXT,
    image_url TEXT,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'deleted')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE organizations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    clerk_org_id TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending_owner'
        CHECK (status IN ('pending_owner', 'active', 'deleted')),
    created_by_clerk_user_id TEXT,
    owner_provisioned_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT organizations_active_requires_owner_flag
        CHECK (status <> 'active' OR owner_provisioned_at IS NOT NULL)
);

-- The legacy workspace remains unclaimable until the explicit provisioning
-- transaction replaces this placeholder with the real Clerk organization ID.
INSERT INTO organizations (id, clerk_org_id, name, status)
VALUES (
    '00000000-0000-0000-0000-000000000001',
    'legacy-placeholder',
    'Legacy Reconly Workspace',
    'pending_owner'
);

CREATE TABLE organization_memberships (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    clerk_membership_id TEXT UNIQUE,
    role TEXT NOT NULL
        CHECK (role IN ('OWNER', 'ADMIN', 'FINANCE_MANAGER', 'FINANCE_EXECUTIVE', 'VIEWER')),
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'revoked')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ,
    UNIQUE (organization_id, user_id)
);

CREATE TABLE audit_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    actor_clerk_user_id TEXT,
    actor_role TEXT,
    action TEXT NOT NULL,
    target_type TEXT,
    target_id TEXT,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    event_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX audit_logs_event_key_idx
    ON audit_logs (event_key) WHERE event_key IS NOT NULL;
CREATE INDEX audit_logs_org_created_idx
    ON audit_logs (organization_id, created_at DESC);

CREATE TABLE clerk_webhook_events (
    svix_id TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    event_created_at TIMESTAMPTZ,
    state TEXT NOT NULL DEFAULT 'PENDING'
        CHECK (state IN ('PENDING', 'AWAITING_DEPENDENCY', 'PROCESSING', 'PROCESSED', 'FAILED')),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    next_attempt_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    processing_started_at TIMESTAMPTZ,
    processed_at TIMESTAMPTZ,
    dependency_missing TEXT,
    outcome TEXT,
    clerk_org_id TEXT,
    clerk_user_id TEXT,
    clerk_membership_id TEXT,
    clerk_invitation_id TEXT,
    last_error_code TEXT,
    last_error_message TEXT,
    payload_ciphertext BYTEA,
    payload_format_version INTEGER,
    payload_expires_at TIMESTAMPTZ
);

CREATE INDEX clerk_webhook_events_due_idx
    ON clerk_webhook_events (state, next_attempt_at);
CREATE INDEX clerk_webhook_events_processing_idx
    ON clerk_webhook_events (state, processing_started_at);
CREATE INDEX clerk_webhook_events_received_idx
    ON clerk_webhook_events (received_at);
CREATE INDEX clerk_webhook_events_org_idx
    ON clerk_webhook_events (clerk_org_id);
CREATE INDEX clerk_webhook_events_user_idx
    ON clerk_webhook_events (clerk_user_id);

CREATE TABLE membership_reconciliation_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    status TEXT NOT NULL DEFAULT 'running'
        CHECK (status IN ('running', 'complete', 'partial', 'failed')),
    organizations_scanned INTEGER NOT NULL DEFAULT 0,
    pages_fetched INTEGER NOT NULL DEFAULT 0,
    memberships_seen INTEGER NOT NULL DEFAULT 0,
    revocations INTEGER NOT NULL DEFAULT 0,
    error_code TEXT
);

CREATE INDEX membership_reconciliation_runs_completed_idx
    ON membership_reconciliation_runs (completed_at DESC);
CREATE INDEX membership_reconciliation_runs_last_complete_idx
    ON membership_reconciliation_runs (completed_at DESC)
    WHERE status = 'complete';

CREATE UNIQUE INDEX organization_memberships_one_active_owner_idx
    ON organization_memberships (organization_id)
    WHERE role = 'OWNER' AND status = 'active';

CREATE OR REPLACE FUNCTION ensure_active_org_has_owner()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.status = 'active' THEN
        IF NEW.owner_provisioned_at IS NULL THEN
            RAISE EXCEPTION 'active organization % must have owner_provisioned_at', NEW.id;
        END IF;
        IF NOT EXISTS (
            SELECT 1 FROM organization_memberships
            WHERE organization_id = NEW.id
              AND role = 'OWNER'
              AND status = 'active'
        ) THEN
            RAISE EXCEPTION 'active organization % must have an active owner', NEW.id;
        END IF;
    END IF;
    RETURN NEW;
END;
$$;

CREATE CONSTRAINT TRIGGER organizations_active_owner_check
    AFTER INSERT OR UPDATE ON organizations
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION ensure_active_org_has_owner();

CREATE OR REPLACE FUNCTION ensure_active_org_retains_owner()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    org_status TEXT;
BEGIN
    SELECT status INTO org_status
    FROM organizations
    WHERE id = OLD.organization_id;

    IF org_status = 'active'
       AND OLD.role = 'OWNER'
       AND OLD.status = 'active'
       AND NOT EXISTS (
           SELECT 1 FROM organization_memberships
           WHERE organization_id = OLD.organization_id
             AND role = 'OWNER'
             AND status = 'active'
       ) THEN
        RAISE EXCEPTION 'active organization % cannot lose its last owner', OLD.organization_id;
    END IF;
    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER organization_memberships_last_owner_check
    AFTER UPDATE OR DELETE ON organization_memberships
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION ensure_active_org_retains_owner();

CREATE OR REPLACE FUNCTION prevent_audit_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'audit_logs is append-only';
END;
$$;

CREATE TRIGGER audit_logs_no_mutation
    BEFORE UPDATE OR DELETE ON audit_logs
    FOR EACH ROW EXECUTE FUNCTION prevent_audit_mutation();

-- Add tenant ownership to every existing business table.
ALTER TABLE import_batches ADD COLUMN organization_id UUID;
ALTER TABLE invoices ADD COLUMN organization_id UUID;
ALTER TABLE payments ADD COLUMN organization_id UUID;
ALTER TABLE reconciliations ADD COLUMN organization_id UUID;
ALTER TABLE reconciliation_results ADD COLUMN organization_id UUID;
ALTER TABLE exceptions ADD COLUMN organization_id UUID;
ALTER TABLE exception_notes ADD COLUMN organization_id UUID;
ALTER TABLE exception_history ADD COLUMN organization_id UUID;
ALTER TABLE import_templates ADD COLUMN organization_id UUID;

UPDATE import_batches SET organization_id = '00000000-0000-0000-0000-000000000001';
UPDATE import_templates SET organization_id = '00000000-0000-0000-0000-000000000001';

UPDATE invoices i
SET organization_id = b.organization_id
FROM import_batches b
WHERE b.id = i.import_id;

UPDATE payments p
SET organization_id = b.organization_id
FROM import_batches b
WHERE b.id = p.import_id;

UPDATE reconciliations r
SET organization_id = b.organization_id
FROM import_batches b
WHERE b.id = r.invoice_import_id;

DO $$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM reconciliations r
        JOIN import_batches invoice_import ON invoice_import.id = r.invoice_import_id
        JOIN import_batches payment_import ON payment_import.id = r.payment_import_id
        WHERE invoice_import.organization_id <> payment_import.organization_id
    ) THEN
        RAISE EXCEPTION 'legacy reconciliation references imports in different organizations';
    END IF;
END;
$$;

UPDATE reconciliation_results rr
SET organization_id = r.organization_id
FROM reconciliations r
WHERE r.id = rr.reconciliation_id;

UPDATE exceptions e
SET organization_id = rr.organization_id
FROM reconciliation_results rr
WHERE rr.id = e.result_id;

UPDATE exception_notes n
SET organization_id = e.organization_id
FROM exceptions e
WHERE e.id = n.exception_id;

UPDATE exception_history h
SET organization_id = e.organization_id
FROM exceptions e
WHERE e.id = h.exception_id;

ALTER TABLE import_batches ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE invoices ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE payments ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE reconciliations ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE reconciliation_results ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE exceptions ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE exception_notes ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE exception_history ALTER COLUMN organization_id SET NOT NULL;
ALTER TABLE import_templates ALTER COLUMN organization_id SET NOT NULL;

ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE invoices
    ADD CONSTRAINT invoices_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE payments
    ADD CONSTRAINT payments_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE reconciliations
    ADD CONSTRAINT reconciliations_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE reconciliation_results
    ADD CONSTRAINT reconciliation_results_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE exceptions
    ADD CONSTRAINT exceptions_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE exception_notes
    ADD CONSTRAINT exception_notes_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE exception_history
    ADD CONSTRAINT exception_history_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);
ALTER TABLE import_templates
    ADD CONSTRAINT import_templates_organization_fkey
    FOREIGN KEY (organization_id) REFERENCES organizations(id);

-- Composite keys and foreign keys make cross-organization parent links
-- impossible even if application code has a bug.
ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_organization_id_key UNIQUE (organization_id, id);
ALTER TABLE reconciliations
    ADD CONSTRAINT reconciliations_organization_id_key UNIQUE (organization_id, id);
ALTER TABLE reconciliation_results
    ADD CONSTRAINT reconciliation_results_organization_id_key UNIQUE (organization_id, id);
ALTER TABLE exceptions
    ADD CONSTRAINT exceptions_organization_id_key UNIQUE (organization_id, id);

ALTER TABLE invoices
    ADD CONSTRAINT invoices_organization_import_fkey
    FOREIGN KEY (organization_id, import_id)
    REFERENCES import_batches (organization_id, id);
ALTER TABLE payments
    ADD CONSTRAINT payments_organization_import_fkey
    FOREIGN KEY (organization_id, import_id)
    REFERENCES import_batches (organization_id, id);
ALTER TABLE reconciliations
    ADD CONSTRAINT reconciliations_organization_invoice_import_fkey
    FOREIGN KEY (organization_id, invoice_import_id)
    REFERENCES import_batches (organization_id, id);
ALTER TABLE reconciliations
    ADD CONSTRAINT reconciliations_organization_payment_import_fkey
    FOREIGN KEY (organization_id, payment_import_id)
    REFERENCES import_batches (organization_id, id);
ALTER TABLE reconciliation_results
    ADD CONSTRAINT reconciliation_results_organization_parent_fkey
    FOREIGN KEY (organization_id, reconciliation_id)
    REFERENCES reconciliations (organization_id, id);
ALTER TABLE exceptions
    ADD CONSTRAINT exceptions_organization_result_fkey
    FOREIGN KEY (organization_id, result_id)
    REFERENCES reconciliation_results (organization_id, id);
ALTER TABLE exception_notes
    ADD CONSTRAINT exception_notes_organization_parent_fkey
    FOREIGN KEY (organization_id, exception_id)
    REFERENCES exceptions (organization_id, id);
ALTER TABLE exception_history
    ADD CONSTRAINT exception_history_organization_parent_fkey
    FOREIGN KEY (organization_id, exception_id)
    REFERENCES exceptions (organization_id, id);

-- Replace global uniqueness with organization-scoped uniqueness.
ALTER TABLE import_templates DROP CONSTRAINT IF EXISTS import_templates_kind_name_key;
ALTER TABLE exceptions DROP CONSTRAINT IF EXISTS exceptions_reference_key;
DROP INDEX IF EXISTS import_batches_kind_hash_idx;

CREATE UNIQUE INDEX import_templates_org_kind_name_idx
    ON import_templates (organization_id, kind, lower(name));
CREATE UNIQUE INDEX exceptions_org_reference_idx
    ON exceptions (organization_id, reference);
CREATE INDEX import_batches_org_kind_hash_idx
    ON import_batches (organization_id, kind, file_hash);
CREATE INDEX import_batches_org_created_idx
    ON import_batches (organization_id, created_at DESC);
CREATE INDEX reconciliations_org_created_idx
    ON reconciliations (organization_id, created_at DESC);
CREATE INDEX exceptions_org_status_idx
    ON exceptions (organization_id, status);
CREATE INDEX exceptions_org_updated_idx
    ON exceptions (organization_id, updated_at DESC);
CREATE INDEX reconciliations_org_period_idx
    ON reconciliations (organization_id, period_start, period_end);
