# Reconly API Contract (v1)

Base path: `/api/v1`. All request and response bodies are JSON unless stated.
Monetary values are **decimal strings** (`"1200.00"`) in every JSON payload.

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

Codes: `invalid_request`, `validation_failed`, `unsupported_media_type`,
`payload_too_large`, `not_found`, `database_error`, `internal_error`.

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
  "created_at": "2026-11-12T10:00:00Z"
}
```

Validation failure `422` uses the error envelope with
`details.errors[]` containing `row`, `field`, `message`. Invalid rows are never
persisted.

## Reconciliations

`POST /api/v1/reconciliations`

```json
{
  "invoice_import_id": "uuid",
  "payment_import_id": "uuid",
  "date_window_days": 7,
  "amount_tolerance": "0.00"
}
```

`date_window_days` defaults to 7 (0–365). `amount_tolerance` defaults to
`"0.00"` and must have at most two decimal places.

Success `201` returns the full detail shape below.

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
  "monthly_performance": [{ "month": "2026-11-01", "matched": 3, "exceptions": 8 }],
  "sufficient_history": false
}
```

- `matched_value.series` is one point per run day with a matched value in the
  selected currency; days without activity are omitted.
- `activity` and `monthly_performance` are sparse buckets. No zero-filled
  trend is fabricated.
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
