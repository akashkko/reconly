CREATE TABLE import_batches (
    id UUID PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('invoice', 'payment')),
    original_filename TEXT NOT NULL,
    row_count INTEGER NOT NULL CHECK (row_count >= 0),
    column_mapping JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE invoices (
    id UUID PRIMARY KEY,
    import_id UUID NOT NULL REFERENCES import_batches(id) ON DELETE CASCADE,
    source_row INTEGER NOT NULL,
    invoice_number TEXT NOT NULL,
    supplier_name TEXT NOT NULL,
    invoice_date DATE NOT NULL,
    due_date DATE,
    amount NUMERIC(18, 2) NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    purchase_order TEXT,
    UNIQUE (import_id, source_row)
);

CREATE INDEX invoices_import_id_idx ON invoices (import_id);
CREATE INDEX invoices_number_idx ON invoices (invoice_number);

CREATE TABLE payments (
    id UUID PRIMARY KEY,
    import_id UUID NOT NULL REFERENCES import_batches(id) ON DELETE CASCADE,
    source_row INTEGER NOT NULL,
    payment_reference TEXT,
    supplier_name TEXT NOT NULL,
    payment_date DATE NOT NULL,
    amount NUMERIC(18, 2) NOT NULL CHECK (amount > 0),
    currency TEXT NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    invoice_reference TEXT,
    UNIQUE (import_id, source_row)
);

CREATE INDEX payments_import_id_idx ON payments (import_id);

CREATE TABLE reconciliations (
    id UUID PRIMARY KEY,
    invoice_import_id UUID NOT NULL REFERENCES import_batches(id),
    payment_import_id UUID NOT NULL REFERENCES import_batches(id),
    date_window_days INTEGER NOT NULL CHECK (date_window_days BETWEEN 0 AND 365),
    amount_tolerance NUMERIC(18, 2) NOT NULL CHECK (amount_tolerance >= 0),
    summary JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX reconciliations_created_at_idx ON reconciliations (created_at DESC);

CREATE TABLE reconciliation_results (
    id UUID PRIMARY KEY,
    reconciliation_id UUID NOT NULL REFERENCES reconciliations(id) ON DELETE CASCADE,
    result_order INTEGER NOT NULL,
    status TEXT NOT NULL,
    invoice_number TEXT,
    payment_reference TEXT,
    supplier_name TEXT,
    invoice_amount NUMERIC(18, 2),
    payment_amount NUMERIC(18, 2),
    variance NUMERIC(18, 2),
    explanation TEXT NOT NULL,
    review_required BOOLEAN NOT NULL,
    criteria JSONB NOT NULL,
    invoice JSONB,
    payment JSONB,
    UNIQUE (reconciliation_id, result_order)
);

CREATE INDEX reconciliation_results_reconciliation_id_idx
    ON reconciliation_results (reconciliation_id);
