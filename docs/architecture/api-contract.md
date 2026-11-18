# Reconly API Contract (v1)

Base path: `/api/v1`. All request and response bodies are JSON unless stated.
Monetary values are **decimal strings** (`"1200.00"`) in every JSON payload.

> **Phase 4 implemented:** business routes require a Clerk bearer token and an
> active organization membership. Organization scope comes from the verified
> Clerk token; production API documentation is disabled. See
> [ADR-0005](../decisions/ADR-0005-authentication-and-tenancy.md). The production
> migration has been applied and validated.

## Errors

```json
{
  "error": {
    "code": "validation_failed",
    "message": "The CSV contains 2 validation errors.",
    "details": { "errors": [{ "row": 3, "field": "amount", "message": "amount 'abc' is not a valid decimal number" }] }
  }
}
```

Codes: `unauthorized`, `forbidden`, `organization_required`,
`organization_pending`, `organization_deleted`, `membership_inactive`,
`invalid_request`, `validation_failed`, `unsupported_media_type`,
`payload_too_large`, `not_found`, `conflict`, `duplicate_import`,
`invalid_status_transition`, `template_name_taken`, `rate_limited`,
`service_unavailable`, `database_error`, `internal_error`.

Business routes require `Authorization: Bearer <Clerk session token>`. The active
Clerk organization claim must match an active local membership. Cross-tenant
object IDs return `404`.

## Health

`GET /health` → `200`

```json
{ "status": "ok", "version": "0.1.0" }
```

## Imports

`POST /api/v1/imports` — `multipart/form-data`

| Field         | Type   | Required | Notes                                                        |
| ------------- | ------ | -------- | ------------------------------------------------------------ |
| `kind`        | text   | yes      | `invoice` or `payment`                                       |
| `file`        | file   | yes      | `.csv`, `text/csv`, maximum 10 MB and 10,000 data rows       |
| `mapping`     | text   | no       | JSON object of `ColumnMapping`; canonical headers if omitted |
| `date_format` | text   | no       | `chrono` format such as `%d/%m/%Y`                           |
| `force_duplicate` | text | no   | `true` to import a previously seen SHA-256 file hash        |

`ColumnMapping` keys: `invoice_number`, `supplier_name`, `invoice_date`,
`due_date`, `amount`, `currency`, `purchase_order`, `payment_reference`,
`payment_date`, `invoice_reference`. Each value is a CSV header name or `null`.

Success `201`:

```json
{
  "id": "c7e8b0c4-3f6a-4b1e-9c47-6f0f1f6a2a10",
  "kind": "invoice",
  "original_filename": "invoices.csv",
  "row_count": 8,
  "successful_rows": 8,
  "failed_rows": 0,
  "status": "completed",
  "file_hash": "sha256-hex",
  "source_format": "csv",
  "extraction_method": null,
  "source_page_count": null,
  "created_at": "2026-11-12T10:00:00Z"
}
```

A byte-identical re-upload returns `409 duplicate_import`. Send
`force_duplicate=true` to create a separate import deliberately. Validation
failure `422` uses the error envelope with `details.errors[]` containing `row`,
`field`, `message`. Invalid rows are never persisted.

`GET /api/v1/imports?kind=invoice&page=1&page_size=25` returns
`{ items, total, page, page_size }`; each item includes filename, kind, row
counts, status, source format, extraction method/page count for PDFs, and
creation time.

### Import templates

`GET/POST /api/v1/import-templates` and
`PUT/DELETE /api/v1/import-templates/{id}` manage reusable column mappings.
Templates are scoped by kind and unique per `(kind, name)`. Create/update body:

```json
{
  "name": "Monthly invoices",
  "kind": "invoice",
  "column_mapping": { "invoice_number": "Invoice No", "...": "..." },
  "date_format": "%d/%m/%Y"
}
```

## Reconciliations

`POST /api/v1/reconciliations`

```json
{
  "invoice_import_id": "uuid",
  "payment_import_id": "uuid",
  "date_window_days": 7,
  "amount_tolerance": "0.00",
  "period_label": "2026-11",
  "period_start": "2026-11-01",
  "period_end": "2026-11-30"
}
```

`date_window_days` defaults to 7 (0-365). `amount_tolerance` defaults to
`"0.00"` and must have at most two decimal places. Period fields are optional;
when omitted the API defaults them to the current month.

Success `201` returns the full detail shape below.

`GET /api/v1/reconciliations?period=2026-11&currency=MYR&status=needs_review&page=1&page_size=25`
returns `200` with `{ items, total, page, page_size }`. `status` is
`completed` or `needs_review`. List items include `period_label`,
`period_start`, `period_end` and `overall_status`.

`GET /api/v1/reconciliations` → `200`

```json
{
  "items": [
    {
      "id": "uuid",
      "created_at": "2026-11-12T10:00:00Z",
      "invoice_import_id": "uuid",
      "payment_import_id": "uuid",
      "config": { "date_window_days": 7, "amount_tolerance": "0.00" },
      "summary": { "...": "see below" }
    }
  ]
}
```

`GET /api/v1/reconciliations/{id}` → `200` full detail:

```json
{
  "id": "uuid",
  "created_at": "2026-11-12T10:00:00Z",
  "config": { "date_window_days": 7, "amount_tolerance": "0.00" },
  "period_label": "2026-11",
  "period_start": "2026-11-01",
  "period_end": "2026-11-30",
  "summary": {
    "invoices_total": 8,
    "payments_total": 8,
    "matched": 3,
    "amount_discrepancies": 1,
    "date_discrepancies": 1,
    "supplier_mismatches": 0,
    "currency_mismatches": 0,
    "duplicate_payments": 1,
    "duplicate_invoices": 0,
    "missing_payments": 1,
    "unmatched_payments": 1,
    "ambiguous_matches": 1,
    "review_required": 5,
    "matched_by_currency": { "MYR": "4200.00", "USD": "1250.00" },
    "variance_by_currency": { "MYR": "25.00" }
  },
  "results": [
    {
      "status": "matched",
      "invoice": {
        "invoice_number": "INV-001",
        "supplier_name": "Acme Ltd",
        "invoice_date": "2026-01-01",
        "due_date": "2026-01-31",
        "amount": "1200.00",
        "currency": "MYR",
        "purchase_order": "PO-1",
        "source_row": 2
      },
      "payment": {
        "payment_reference": "PAY-001",
        "supplier_name": "Acme Ltd",
        "payment_date": "2026-01-03",
        "amount": "1200.00",
        "currency": "MYR",
        "invoice_reference": "INV-001",
        "source_row": 2
      },
      "criteria": {
        "invoice_reference_matched": true,
        "supplier_matched": true,
        "amount_matched": true,
        "currency_matched": true,
        "date_within_window": true,
        "date_difference_days": 2,
        "amount_variance": "0.00",
        "possible_match_count": 1
      },
      "explanation": "Invoice 'INV-001' matched payment PAY-001: reference, supplier, currency, amount (1200.00) and date (2 days) are within criteria.",
      "review_required": false
    }
  ]
}
```

Statuses: `matched`, `amount_discrepancy`, `date_discrepancy`,
`supplier_mismatch`, `currency_mismatch`, `duplicate_payment`,
`duplicate_invoice`, `missing_payment`, `unmatched_payment`, `ambiguous_match`.

`GET /api/v1/reconciliations/{id}/export.csv` → `200 text/csv`
attachment named `reconciliation-{id}.csv`. Columns:

`status,review_required,invoice_number,supplier_name,invoice_date,`
`invoice_amount,invoice_currency,payment_reference,payment_date,`
`payment_amount,payment_currency,variance,explanation,criteria`

Spreadsheet formula injection is neutralised in every cell.

`GET /api/v1/reconciliations/{id}/report?format=csv|xlsx|pdf&type=...`
generates a downloadable report. Optional filters: `currency`, `supplier`,
`status`, `date_from`, `date_to`. Report types: `summary`, `matched`,
`unmatched_invoices`, `unmatched_payments`, `amount_discrepancies`,
`duplicates`, `exceptions`. Every amount remains scoped to one currency;
reports never combine currencies.

`GET /api/v1/reconciliations/compare?base=uuid&compare=uuid&currency=MYR`
returns matched amount/count, exceptions, unmatched invoice/payment counts and
values, discrepancies, and their deltas. Both runs must share the selected
currency; the API returns `400` when they have no currency in common.

## Search

`GET /api/v1/search` searches invoices, payments, reconciliations, exceptions
and suppliers.

| Parameter | Notes |
| --- | --- |
| `q` | free text across references, suppliers, explanations and filenames |
| `types` | comma-separated `invoice,payment,reconciliation,exception,supplier` |
| `status` | exception status or `completed`/`needs_review` |
| `discrepancy_type` | any non-matched reconciliation status |
| `supplier` | partial supplier name |
| `currency` | one supported currency |
| `date_from`, `date_to` | transaction/run date window |
| `min_amount`, `max_amount` | decimal amount bounds |
| `invoice_number`, `payment_reference` | reference filters |
| `period` | reconciliation/exception period label |
| `sort` | `relevance`, `date` or `amount` |
| `page`, `page_size` | 1-based page; maximum 100 |

Response: `{ items, total, page, page_size, query, sort }`. Each item exposes
`record_type`, `id`, `reference`, supplier, amount, currency, status,
transaction date, source and period.

`GET /api/v1/records/{record_type}/{id}` returns the imported invoice/payment
snapshot plus every related reconciliation result. `record_type` is `invoice`
or `payment`.

## Exceptions

`GET /api/v1/exceptions?status=&exception_type=&supplier=&currency=&period=&q=&sort=&page=&page_size=`
returns `{ items, total, page, page_size }`. Sort is `updated`, `created` or
`amount`.

`GET /api/v1/exceptions/{id}` returns the finding, criteria, invoice/payment
snapshot, source files, notes and full status history.

`PATCH /api/v1/exceptions/{id}/status` body:
`{"status":"under_investigation","note":"...","resolution":"..."}`.
Allowed transitions: open to under_investigation/escalated/resolved;
under_investigation to open/escalated/resolved; escalated to
under_investigation/resolved; resolved to open. Resolving requires a note or
resolution.

`POST /api/v1/exceptions/{id}/notes` body `{"body":"..."}` appends an
investigation note.

## PDF imports

PDF preview and confirmation require `imports.create`. The raw PDF is processed
in temporary storage and never persisted.

`POST /api/v1/imports/pdf/preview` - `multipart/form-data`

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `kind` | text | yes | `invoice` or `payment` |
| `file` | file | yes | `.pdf`, maximum 10 MB and 25 pages |

The response includes `page_count`, `extraction_method` (`text`, `ocr` or
`mixed`), `duplicate`, warnings and rows. Each row includes business fields,
`row_index`, `source_page`, `confidence`, `field_confidence` and warnings.
Preview persists nothing.

`POST /api/v1/imports/pdf` - `multipart/form-data`

| Field | Type | Required | Notes |
| --- | --- | --- | --- |
| `kind` | text | yes | `invoice` or `payment` |
| `file` | file | yes | The same PDF |
| `rows` | text | yes | JSON array of reviewed business rows |
| `extraction_method` | text | yes | `text`, `ocr` or `mixed` |
| `force_duplicate` | text | no | `true` to import a previously seen hash |

Confirm returns the standard `ImportResponse` with `source_format: "pdf"`,
`extraction_method` and `source_page_count`. Encrypted or unusable PDFs return
`422`, page/size limits return `413`, and unavailable OCR binaries return `503`.

## Analytics

`GET /api/v1/analytics?from=YYYY-MM-DD&to=YYYY-MM-DD&currency=MYR`

Aggregated, read-only reporting for the Home dashboard. `from` defaults to 90
days ago and `to` defaults to today; the maximum range is 365 days. `currency`
defaults to `MYR` and must be one of the supported currencies.

All monetary values are strings in the selected currency. Counts are findings
from persisted reconciliation results. No FX conversion or cross-currency sum is
performed.

```json
{
  "from": "2026-08-15",
  "to": "2026-11-12",
  "currency": "MYR",
  "currencies": ["MYR", "USD", "EUR", "INR", "GBP"],
  "totals": {
    "runs": 1,
    "matched": 3,
    "exceptions": 8,
    "review_required": 8
  },
  "matched_value": {
    "currency": "MYR",
    "total": "8490.50",
    "series": [{ "bucket": "2026-11-12", "value": "8490.50" }]
  },
  "activity": [{ "bucket": "2026-11-12", "matched": 3, "exceptions": 8 }],
  "status_breakdown": [
    { "status": "matched", "count": 3 },
    { "status": "amount_discrepancy", "count": 1 }
  ],
  "discrepancy_breakdown": [{ "status": "amount_discrepancy", "count": 1 }],
  "outstanding_exposure": [{ "status": "amount_discrepancy", "amount": "25.00" }],
  "monthly_performance": [{
    "month": "2026-11-01",
    "matched": 3,
    "exceptions": 8,
    "matched_value": "5200.00",
    "unmatched_value": "3100.00"
  }],
  "sufficient_history": false
}
```

- `matched_value.series` is one point per run day with a matched value in the
  selected currency; days without activity are omitted.
- `activity` and `monthly_performance` are sparse buckets. No zero-filled
  trend is fabricated. `monthly_performance[].matched_value` and
  `unmatched_value` are decimal strings in the selected currency; counts remain
  available for review tooltips.
- `outstanding_exposure` amounts are defined as: amount discrepancy = absolute
  variance; missing payment / duplicate invoice / supplier mismatch / currency
  mismatch / date discrepancy = invoice amount; unmatched payment / duplicate
  payment = payment amount; ambiguous match = payment amount, otherwise invoice
  amount. Only rows in the selected currency are included.
- `sufficient_history` is false until at least two months contain activity.

## Findings

`GET /api/v1/findings?status=&group=&currency=&from=&to=&limit=&offset=`

Cross-run finding list used by chart click-throughs. `group` is `matched` or
`exception`; `status` is one of the ten status strings. `limit` defaults to 50
and is capped at 200. Dates filter reconciliation run time. Only the selected
currency is returned.

```json
{
  "items": [
    {
      "reconciliation_id": "uuid",
      "created_at": "2026-11-12T10:00:00Z",
      "status": "missing_payment",
      "currency": "MYR",
      "invoice_number": "INV-1008",
      "payment_reference": null,
      "supplier_name": "Zeta Utilities Sdn Bhd",
      "invoice_amount": "410.25",
      "payment_amount": null,
      "variance": null,
      "explanation": "No matching payment was found...",
      "review_required": true
    }
  ],
  "total": 1,
  "limit": 50,
  "offset": 0,
  "from": "2026-08-15",
  "to": "2026-11-12",
  "currency": "MYR"
}
```

## Frontend integration notes

- Dev server proxies `/api` to `http://localhost:8080`.
- Use `VITE_API_URL` in production; default is `/api`.
- Upload both files first, then create a reconciliation from the two import IDs.
- Treat all amounts as opaque strings for transport; format for display only.
- MYR is the default display currency. MYR, USD, EUR, INR and GBP are all
  accepted from CSV input. Amounts are grouped per currency and are **never**
  converted or summed across currencies.
