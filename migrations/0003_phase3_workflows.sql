CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- Import metadata: duplicate detection and history counts.
ALTER TABLE import_batches ADD COLUMN file_hash TEXT;
ALTER TABLE import_batches ADD COLUMN status TEXT NOT NULL DEFAULT 'completed';
ALTER TABLE import_batches ADD COLUMN successful_rows INTEGER;
ALTER TABLE import_batches ADD COLUMN failed_rows INTEGER NOT NULL DEFAULT 0;

UPDATE import_batches SET successful_rows = row_count WHERE successful_rows IS NULL;
ALTER TABLE import_batches ALTER COLUMN successful_rows SET NOT NULL;
ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_status_check
    CHECK (status IN ('completed', 'failed'));
ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_rows_non_negative
    CHECK (successful_rows >= 0 AND failed_rows >= 0);

CREATE INDEX import_batches_kind_hash_idx ON import_batches (kind, file_hash);
CREATE INDEX import_batches_created_at_idx ON import_batches (created_at DESC);

-- Reconciliation periods.
ALTER TABLE reconciliations ADD COLUMN period_label TEXT;
ALTER TABLE reconciliations ADD COLUMN period_start DATE;
ALTER TABLE reconciliations ADD COLUMN period_end DATE;

UPDATE reconciliations
SET period_label = to_char(created_at, 'YYYY-MM'),
    period_start = date_trunc('month', created_at)::date,
    period_end = (date_trunc('month', created_at) + interval '1 month - 1 day')::date
WHERE period_label IS NULL;

ALTER TABLE reconciliations
    ADD CONSTRAINT reconciliations_period_order
    CHECK (period_start IS NULL OR period_end IS NULL OR period_start <= period_end);

CREATE INDEX reconciliations_period_idx ON reconciliations (period_start, period_end);

-- Reusable CSV column mappings.
CREATE TABLE import_templates (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('invoice', 'payment')),
    column_mapping JSONB NOT NULL,
    date_format TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (kind, name)
);

-- Exception workflow is deliberately separate from reconciliation results.
CREATE TABLE exceptions (
    id UUID PRIMARY KEY,
    result_id UUID NOT NULL UNIQUE REFERENCES reconciliation_results(id) ON DELETE CASCADE,
    reference TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'under_investigation', 'resolved', 'escalated')),
    resolution TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX exceptions_status_idx ON exceptions (status);
CREATE INDEX exceptions_updated_at_idx ON exceptions (updated_at DESC);
CREATE INDEX exceptions_reference_trgm_idx ON exceptions USING gin (reference gin_trgm_ops);

CREATE TABLE exception_notes (
    id UUID PRIMARY KEY,
    exception_id UUID NOT NULL REFERENCES exceptions(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    author TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX exception_notes_exception_idx ON exception_notes (exception_id, created_at);

CREATE TABLE exception_history (
    id UUID PRIMARY KEY,
    exception_id UUID NOT NULL REFERENCES exceptions(id) ON DELETE CASCADE,
    from_status TEXT,
    to_status TEXT NOT NULL,
    note TEXT,
    changed_by TEXT,
    changed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX exception_history_exception_idx
    ON exception_history (exception_id, changed_at);

INSERT INTO exceptions (id, result_id, reference, status, created_at, updated_at)
SELECT gen_random_uuid(),
       rr.id,
       'EXC-' || upper(substr(replace(rr.id::text, '-', ''), 1, 8)),
       'open',
       r.created_at,
       r.created_at
FROM reconciliation_results rr
JOIN reconciliations r ON r.id = rr.reconciliation_id
WHERE rr.status <> 'matched'
ON CONFLICT (result_id) DO NOTHING;

INSERT INTO exception_history (id, exception_id, from_status, to_status, note, changed_at)
SELECT gen_random_uuid(),
       e.id,
       NULL,
       'open',
       'Backfilled from an existing reconciliation result.',
       e.created_at
FROM exceptions e
WHERE NOT EXISTS (
    SELECT 1 FROM exception_history h WHERE h.exception_id = e.id
);

-- Search indexes. ILIKE uses these trigram indexes; no full document store is needed.
CREATE INDEX invoices_number_trgm_idx ON invoices USING gin (invoice_number gin_trgm_ops);
CREATE INDEX invoices_supplier_trgm_idx ON invoices USING gin (supplier_name gin_trgm_ops);
CREATE INDEX invoices_po_trgm_idx ON invoices USING gin (purchase_order gin_trgm_ops);
CREATE INDEX payments_reference_trgm_idx ON payments USING gin (payment_reference gin_trgm_ops);
CREATE INDEX payments_invoice_reference_trgm_idx ON payments USING gin (invoice_reference gin_trgm_ops);
CREATE INDEX payments_supplier_trgm_idx ON payments USING gin (supplier_name gin_trgm_ops);
CREATE INDEX results_invoice_number_trgm_idx
    ON reconciliation_results USING gin (invoice_number gin_trgm_ops);
CREATE INDEX results_payment_reference_trgm_idx
    ON reconciliation_results USING gin (payment_reference gin_trgm_ops);
CREATE INDEX results_supplier_trgm_idx
    ON reconciliation_results USING gin (supplier_name gin_trgm_ops);
CREATE INDEX results_explanation_trgm_idx
    ON reconciliation_results USING gin (explanation gin_trgm_ops);
CREATE INDEX reconciliations_period_label_trgm_idx
    ON reconciliations USING gin (period_label gin_trgm_ops);
