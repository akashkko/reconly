ALTER TABLE invoices
    ADD CONSTRAINT invoices_currency_supported
    CHECK (currency IN ('MYR', 'USD', 'EUR', 'INR', 'GBP'));

ALTER TABLE invoices
    ADD CONSTRAINT invoices_source_row_positive CHECK (source_row >= 1);

ALTER TABLE payments
    ADD CONSTRAINT payments_currency_supported
    CHECK (currency IN ('MYR', 'USD', 'EUR', 'INR', 'GBP'));

ALTER TABLE payments
    ADD CONSTRAINT payments_source_row_positive CHECK (source_row >= 1);

ALTER TABLE reconciliations
    ADD CONSTRAINT reconciliations_distinct_imports
    CHECK (invoice_import_id <> payment_import_id);

ALTER TABLE reconciliation_results
    ADD COLUMN currency TEXT;

UPDATE reconciliation_results
SET currency = COALESCE(invoice ->> 'currency', payment ->> 'currency')
WHERE currency IS NULL;

UPDATE reconciliation_results
SET currency = 'MYR'
WHERE currency IS NULL;

ALTER TABLE reconciliation_results
    ALTER COLUMN currency SET NOT NULL;

ALTER TABLE reconciliation_results
    ADD CONSTRAINT reconciliation_results_currency_supported
    CHECK (currency IN ('MYR', 'USD', 'EUR', 'INR', 'GBP'));

ALTER TABLE reconciliation_results
    ADD CONSTRAINT reconciliation_results_status_check
    CHECK (
        status IN (
            'matched',
            'amount_discrepancy',
            'date_discrepancy',
            'supplier_mismatch',
            'currency_mismatch',
            'duplicate_payment',
            'duplicate_invoice',
            'missing_payment',
            'unmatched_payment',
            'ambiguous_match'
        )
    );

ALTER TABLE reconciliation_results
    ADD CONSTRAINT reconciliation_results_result_order_non_negative
    CHECK (result_order >= 0);

CREATE INDEX reconciliation_results_currency_status_idx
    ON reconciliation_results (currency, status);

CREATE INDEX reconciliation_results_status_idx
    ON reconciliation_results (status);
