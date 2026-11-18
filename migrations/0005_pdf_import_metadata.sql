ALTER TABLE import_batches
    ADD COLUMN source_format TEXT NOT NULL DEFAULT 'csv'
        CHECK (source_format IN ('csv', 'pdf')),
    ADD COLUMN extraction_method TEXT
        CHECK (extraction_method IS NULL OR extraction_method IN ('text', 'ocr', 'mixed')),
    ADD COLUMN source_page_count INTEGER
        CHECK (source_page_count IS NULL OR source_page_count > 0);

ALTER TABLE import_batches
    ADD CONSTRAINT import_batches_pdf_metadata
    CHECK (
        (source_format = 'csv' AND extraction_method IS NULL AND source_page_count IS NULL)
        OR
        (source_format = 'pdf' AND extraction_method IS NOT NULL AND source_page_count IS NOT NULL)
    );

CREATE INDEX import_batches_org_source_idx
    ON import_batches (organization_id, source_format, created_at DESC);
