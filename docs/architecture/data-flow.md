# Reconly — Data Flow

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 |
| Last updated | 2026-11-18 |
| Related | [Architecture](architecture.md) · [Database design](database-design.md) · [API contract](api-contract.md) · [ADR-0002](../decisions/ADR-0002-reconciliation-engine.md) |

This document traces data from an authenticated request and uploaded CSV or PDF to a
persisted, exportable reconciliation report. It is the behavioural reference for the API and engine;
where this document and the code differ, the code is authoritative and this
document is corrected.

## 1. End-to-end flow

```mermaid
flowchart TD
    A0["Clerk session + active organization"] --> A["User selects a CSV file"]
    A --> B0{"Bearer token, organization and permission valid?"}
    B0 -- no --> E0["401 or 403"]
    B0 -- yes --> B{"Extension and media type valid?"}
    B -- no --> E1["415 unsupported_media_type"]
    B -- yes --> C{"File at most 10 MB?"}
    C -- no --> E2["413 payload_too_large"]
    C -- yes --> D["Read header row and resolve column mapping"]
    D --> F{"Required columns present, unique and mappable?"}
    F -- no --> E3["422 validation_failed: mapping error"]
    F -- yes --> G["Parse each row: text, dates, amount, currency"]
    G --> H{"Any row-level errors?"}
    H -- yes --> E4["422 with row, field, message; persist nothing"]
    H -- no --> I["Persist import batch and rows in one transaction under organization_id"]
    I --> J{"Invoice and payment imports both available?"}
    J -- no --> K["Return import metadata; wait for the other side"]
    J -- yes --> L["Validate reconciliation configuration"]
    L --> M["Load records and mark duplicate invoices"]
    M --> N["Mark duplicate payments"]
    N --> O["Evaluate each payment in input order"]
    O --> P["Report remaining invoices as missing payments"]
    P --> Q["Accumulate summary totals"]
    Q --> R["Persist reconciliation and results transactionally"]
    R --> S["Return report to the UI"]
    S --> T["Read history or export CSV"]
```

## 2. Upload and transport validation

0. The API verifies the Clerk session, resolves the local user, active
   organization and membership, and rejects missing/inactive tenants before
   business validation.
1. The client sends `multipart/form-data` to `POST /api/v1/imports` with
   `kind` (`invoice` or `payment`), `file`, and optional `mapping` and
   `date_format`; the request carries a Clerk bearer token.
2. The API checks the file extension (`.csv`), the declared media type and the
   total payload size (at most 10 MB). Failure returns `unsupported_media_type`
   or `payload_too_large` and nothing is persisted.
3. The body is buffered in memory. The raw file is never written to disk or
   stored in the database.
4. `mapping` is decoded into `ColumnMapping`. Unknown or malformed mapping data
   returns `validation_failed`.
5. The parser enforces a maximum of 10,000 data rows. Exceeding it aborts the
   import; no rows are persisted.

## 2a. PDF preview and confirm

1. `POST /api/v1/imports/pdf/preview` receives a Clerk token, organization,
   kind and PDF. The API validates the PDF signature, size and page count.
2. Poppler extracts text page by page. Pages below the text threshold use
   Tesseract OCR after rasterization with `pdftoppm`.
3. The deterministic parser extracts business fields, attaches confidence and
   warnings, and returns rows. No database rows are written and the temporary
   PDF is removed.
4. The user edits or removes rows in the UI. `POST /api/v1/imports/pdf`
   re-uploads the original PDF, re-validates its hash/page count and the edited
   rows, converts the rows to the canonical import shape and runs the same CSV
   validation rules.
5. The import batch and invoice/payment rows are written atomically with
   `source_format = 'pdf'`, extraction method and page count; raw PDF content is
   never stored or logged.

## 3. Header resolution and column mapping

Headers are normalised for lookup: trimmed, lower-cased, runs of
non-alphanumeric characters become a single underscore, and leading/trailing
underscores are removed. For example ` Invoice No ` becomes `invoice_no` and
`Supplier-Name` becomes `supplier_name`.

| Logical field | Required (invoice) | Required (payment) | Canonical header |
| --- | --- | --- | --- |
| `invoice_number` | yes | — | `invoice_number` |
| `supplier_name` | yes | yes | `supplier_name` |
| `invoice_date` | yes | — | `invoice_date` |
| `due_date` | no | — | `due_date` |
| `amount` | yes | yes | `amount` |
| `currency` | yes | yes | `currency` |
| `purchase_order` | no | — | `purchase_order` |
| `payment_reference` | — | no | `payment_reference` |
| `payment_date` | — | yes | `payment_date` |
| `invoice_reference` | — | no | `invoice_reference` |

- An explicit mapping value wins; `null` or omission falls back to the
  canonical header.
- A required column that cannot be found aborts the import with
  `validation_failed`.
- Mapping two logical fields to the same column aborts with a conflict error.
- The resolved mapping is stored on the import batch for auditability.

## 4. Row validation and normalisation

Each data row produces either a typed record or one or more `CsvRowError`
values. Row numbers are 1-based and include the header row, so the first data
row is row 2.

| Field | Rule | Failure behaviour |
| --- | --- | --- |
| Text fields | Non-empty where required; whitespace collapsed | Row error naming the field |
| `amount` | Trim spaces; remove thousands separators; strip leading `£`, `$`, `€`, `+`; parse as decimal; normalise; ≤ 2 decimal places; > 0 | Row error with the offending value |
| `currency` | Exactly three ASCII letters; upper-cased | Row error |
| Dates | Explicit `date_format` if provided, otherwise try `%Y-%m-%d`, `%d/%m/%Y`, `%d-%m-%Y`, `%Y/%m/%d`, `%d.%m.%Y` in order | Row error naming the value |
| Optional fields | Empty becomes `null` | No error |
| References | Whitespace collapsed; used verbatim for display | — |

Normalisation applied for comparison (display values are preserved):

- **Reference key:** collapse whitespace, remove one or more leading `#`,
  upper-case. Punctuation other than `#` is preserved.
- **Supplier key:** upper-case; `&` becomes `AND`; non-alphanumeric characters
  become spaces; trailing legal suffixes (`LTD`, `LIMITED`, `PLC`, `INC`,
  `LLC`, `GMBH`, `SDN`, `BHD`, `PTE`, `CO`, `COMPANY`) are removed repeatedly
  while at least two tokens remain.
- **Currency:** upper-cased three-letter code, compared exactly.
- **Invoice number:** stored as supplied (whitespace collapsed); compared via
  the reference key.

Valid records are returned alongside errors so the UI can show all problems at
once. The API **must not persist** an import while any row error exists.

## 5. Import persistence

On success, the API writes in a single transaction:

1. one `import_batches` row (`id`, `kind`, `original_filename`, `row_count`,
   `column_mapping`, `created_at`);
2. one row per validated record in `invoices` or `payments`, referencing the
   batch, with `source_row` preserving the original CSV position.

The unique constraint on `(import_id, source_row)` prevents accidental
duplicate row writes. If anything fails, the transaction rolls back and the
client receives a generic database error without internal detail.

## 6. Reconciliation request and configuration

`POST /api/v1/reconciliations` accepts two import IDs and optional matching
configuration.

| Setting | Default | Validation |
| --- | --- | --- |
| `date_window_days` | 7 | Integer 0–365 inclusive |
| `amount_tolerance` | `"0.00"` | Decimal ≥ 0, at most 2 decimal places |

Both import IDs must exist and have the correct kind. Unknown IDs return
`not_found`. Invalid configuration returns `validation_failed` before any
matching or persistence occurs.

## 7. Matching decision order

Matching is deterministic and follows exactly this order. It is implemented in
`crates/reconciliation-core/src/engine.rs`.

### Step 1 — Duplicate invoices

Group invoices by `(normalised invoice number, normalised supplier, exact
currency)`. For each group with more than one member, the earliest row can be
matched; every later row becomes `duplicate_invoice` with
`review_required = true`. Duplicate invoices are excluded from all matching.

### Step 2 — Duplicate payments

For each payment in input order, look up earlier payments with the same
`(normalised supplier, exact amount, exact currency)`. The payment is
`duplicate_payment` when an earlier match also satisfies:

- absolute payment-date difference ≤ date window, and
- references are compatible: both absent, or both present and equal after
  normalisation.

A later payment with the same amount but a different present reference is not a
duplicate. Flagged payments are excluded from matching and reported with
`review_required = true`.

### Step 3 — Payments with an invoice reference

For a payment with a reference:

1. Find invoices whose normalised invoice number equals the normalised
   reference.
2. Exclude consumed and duplicate invoices.
3. If none remain:
   - `unmatched_payment`, explaining whether the invoice was never imported or
     was already matched/duplicate.
4. If exactly one remaining candidate has the same normalised supplier, choose
   it.
5. Else, if no candidate matches the supplier but exactly one candidate
   remains, choose it; evaluation will yield `supplier_mismatch`.
6. Else report `ambiguous_match` with the candidate count (multiple same-supplier
   candidates, or multiple differing suppliers and no unique supplier match).

### Step 4 — Payments without an invoice reference

Reference-less payments are **never** auto-matched. Candidate invoices must be
unconsumed, non-duplicate, same normalised supplier, same currency, within
absolute amount tolerance and within the absolute date window.

| Candidates | Outcome |
| --- | --- |
| Exactly one | `ambiguous_match`, invoice linked, invoice consumed, `review_required = true` |
| More than one | `ambiguous_match`, no invoice linked, candidate count recorded |
| None | `unmatched_payment` |

### Step 5 — Pair evaluation priority

For a chosen invoice/payment pair, criteria are computed and the first failing
check determines the status:

| Order | Check | Failure status |
| --- | --- | --- |
| 1 | Exact currency equality | `currency_mismatch` |
| 2 | Normalised supplier equality | `supplier_mismatch` |
| 3 | `abs(payment − invoice) ≤ tolerance` | `amount_discrepancy` |
| 4 | `abs(payment date − invoice date) ≤ window` | `date_discrepancy` |
| 5 | All pass | `matched` (`review_required = false`) |

Amount is only ever one of several criteria. A pair never matches on amount
alone. Boundaries are inclusive: a variance equal to tolerance passes, and a
date difference equal to the window passes.

Recorded criteria include booleans for each check, the signed day difference
(payment − invoice), the signed amount variance (payment − invoice) and the
possible-match count.

### Step 6 — Missing payments

Every invoice not consumed by a match and not marked duplicate becomes
`missing_payment` with `review_required = true`.

### Step 7 — Ordering and summary

Result order is stable:

1. duplicate invoices, grouped by earliest occurrence then source order;
2. one result per payment in input order (duplicate, matched, discrepancy,
   ambiguous or unmatched);
3. missing payments in invoice input order.

The summary counts all statuses and review-required results.
`matched_by_currency` groups the value of `matched` invoice amounts by ISO
currency; `variance_by_currency` groups non-zero absolute variances by the
invoice currency. Different currencies are never added together and no FX rate
is applied. Totals are accumulated with `Decimal`.

## 8. Report persistence

The API persists the run in one transaction:

- `reconciliations`: IDs, both import IDs, configuration, summary JSONB,
  `created_at`.
- `reconciliation_results`: one row per result, in result order, storing:
  - denormalised filter columns (`status`, `invoice_number`,
    `payment_reference`, `supplier_name`, `invoice_amount`, `payment_amount`,
    `variance`, `explanation`, `review_required`);
  - `criteria` JSONB;
  - `invoice` and `payment` JSONB snapshots;
  - `result_order`.

Snapshots preserve exactly what the report showed, even if import rows were
later removed. Details: [database-design.md](database-design.md).

## 9. Read and export flows

### History and detail

- `GET /api/v1/reconciliations` reads summary rows newest first; no result rows
  are loaded.
- `GET /api/v1/reconciliations/{id}` loads the reconciliation and its ordered
  results, returning the documented detail shape.

### CSV export

`GET /api/v1/reconciliations/{id}/export.csv` renders the persisted results in
fixed column order:

`status, review_required, invoice_number, supplier_name, invoice_date,
invoice_amount, invoice_currency, payment_reference, payment_date,
payment_amount, payment_currency, variance, explanation, criteria`

Every cell is checked before writing. A cell beginning with `=`, `+`, `-`, `@`,
a tab or a carriage return is prefixed with `'`. Standard CSV quoting is then
applied for commas, quotes and newlines. Missing sides produce empty cells; no
values are invented.

## 10. Sequence: reconcile and export

```mermaid
sequenceDiagram
    autonumber
    participant W as Web client
    participant A as API
    participant C as reconciliation-core
    participant D as PostgreSQL

    W->>A: POST /api/v1/reconciliations {invoice_import_id, payment_import_id, ...}
    A->>A: Validate IDs and configuration
    A->>D: SELECT invoices WHERE import_id = ...
    A->>D: SELECT payments WHERE import_id = ...
    D-->>A: typed records
    A->>C: reconcile(invoices, payments, config)
    C->>C: Mark duplicates, match by reference, classify, report missing
    C-->>A: results + summary
    A->>D: BEGIN, INSERT reconciliation, INSERT results, COMMIT
    A-->>W: 201 report
    W->>A: GET /api/v1/reconciliations/{id}
    A->>D: SELECT reconciliation + ordered results
    A-->>W: 200 detail
    W->>A: GET /api/v1/reconciliations/{id}/export.csv
    A->>D: SELECT ordered results
    A->>A: Render CSV and escape formula prefixes
    A-->>W: 200 text/csv attachment
```

## 11. Failure and edge-case behaviour

| Situation | Behaviour |
| --- | --- |
| Invalid row in a file | All errors returned; import rejected; no rows persisted |
| Missing required header | `validation_failed` with mapping message |
| Duplicate row position in DB | Unique constraint blocks; transaction rolls back |
| Payment references a missing invoice | `unmatched_payment` with explanation |
| Two payments consume one invoice | First payment consumes it; later payment is unmatched/ambiguous as appropriate |
| Duplicate invoice is referenced | Duplicate is excluded; an earlier invoice may be used |
| Reference-less payment with one candidate | `ambiguous_match`, candidate consumed, requires review |
| Reference-less payment with several candidates | `ambiguous_match`, invoices remain and are reported missing |
| Invalid tolerance/window | Request rejected before matching |
| Unknown reconciliation ID | `not_found` |
| Export of a result with one side missing | Empty cells for the missing side |

## 12. Invariants

- No result is `matched` without a matching invoice reference and all four
  criteria passing.
- Every result has an explanation and a review flag.
- An import is persisted fully or not at all.
- Report persistence is atomic.
- The same inputs and configuration always yield the same results and order.
- Monetary arithmetic never uses binary floating point.
