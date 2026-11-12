# Reconly — Test Cases

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 |
| Last updated | 2026-11-12 |
| Related | [Testing strategy](testing-strategy.md) · [Requirements](../product/requirements.md) · [API contract](../architecture/api-contract.md) |
| Levels | Unit = Rust unit/behaviour/property; API = HTTP + PostgreSQL integration; UI = frontend component; E2E = Playwright |

## Fixture legend

These are shorthand fixtures, not shared mutable state. Each case is
independent.

| Name | Value |
| --- | --- |
| **INV-A** | Invoice `INV-001`, supplier `Acme Ltd`, date `2026-01-01`, amount `1200.00`, currency `MYR`, PO `PO-1`, source row 2 |
| **PAY-A** | Payment `PAY-001`, supplier `Acme Ltd`, date `2026-01-03`, amount `1200.00`, currency `MYR`, invoice reference `INV-001`, source row 2 |
| **C7** | Config: `date_window_days = 7`, `amount_tolerance = "0.00"` |

Unless stated otherwise, preconditions mean "INV-A and PAY-A are imported and
C7 is used". Expected statuses are the exact API strings.

## A. Engine matching

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-001 | Unit | FR-013, FR-015, FR-017 | Default fixture | Reconcile | Status `matched`; all criteria true; `review_required = false`; explanation names INV-001 and PAY-001 |
| TC-002 | Unit | FR-015 | C7; PAY-A amount `1200.01` | Reconcile | `amount_discrepancy`; `amount_variance = "0.01"`; review required |
| TC-003 | Unit | FR-015 | Tolerance `"1.00"`; PAY-A amount `1200.50` | Reconcile | `matched`; `amount_matched = true` |
| TC-004 | Unit | FR-015 | Tolerance `"0.50"`; PAY-A amount `1200.50` | Reconcile | `matched` (boundary is inclusive) |
| TC-005 | Unit | FR-015 | C7; PAY-A date `2026-01-09` (8 days) | Reconcile | `date_discrepancy`; `date_difference_days = 8` |
| TC-006 | Unit | FR-015 | C7; PAY-A date `2026-01-08` (7 days) | Reconcile | `matched` (window boundary is inclusive) |
| TC-007 | Unit | FR-010, FR-015 | Window `0`; payment date `2026-01-01` | Reconcile | `matched` |
| TC-008 | Unit | FR-015 | Window `0`; payment date `2026-01-02` | Reconcile | `date_discrepancy` |
| TC-009 | Unit | FR-015 | PAY-A currency `USD` | Reconcile | `currency_mismatch`; `currency_matched = false` |
| TC-010 | Unit | FR-013, FR-015 | PAY-A supplier `Beta Ltd`; invoice list contains only INV-A for `INV-001` | Reconcile | `supplier_mismatch`; pair is evaluated even though supplier differs |
| TC-011 | Unit | FR-015 | PAY-A currency `USD`, supplier `Beta Ltd`, amount `1300.00`, date `2026-03-01` | Reconcile | `currency_mismatch` (currency has highest priority) |
| TC-012 | Unit | FR-015 | PAY-A amount `1250.00`; date `2026-03-01`; supplier and currency unchanged | Reconcile | `amount_discrepancy` (amount outranks date) |
| TC-013 | Unit | FR-013 | PAY-A reference `INV-999` | Reconcile | `unmatched_payment`; explanation says no such invoice was imported |
| TC-014 | Unit | FR-013 | Two payments reference INV-001; the first is PAY-A, the second is from `Beta Ltd` with the same amount and date | Reconcile two payments | First is `matched`; second is `unmatched_payment` because the invoice is already consumed (supplier differs, so it is not a duplicate) |
| TC-015 | Unit | FR-013 | Invoices `INV-003` for `Acme Ltd` in GBP and USD; payment references `INV-003` from `Acme Ltd` | Reconcile | `ambiguous_match`; `possible_match_count = 2`; review required |
| TC-016 | Unit | FR-013 | Invoices `INV-003` from `Acme Ltd` and from `Beta Ltd`; payment references `INV-003` from `Acme Ltd` | Reconcile | Supplier disambiguates; pair evaluated (expected `matched` when all else agrees) |
| TC-017 | Unit | FR-013 | Invoices `INV-003` from `Acme Ltd` and `Beta Ltd`; payment references `INV-003` from `Gamma Ltd` | Reconcile | `ambiguous_match`; no invoice linked; count 2 |
| TC-018 | Unit | FR-014 | PAY-A has `invoice_reference = null` | Reconcile | `ambiguous_match`; invoice linked; `review_required = true`; never `matched` |
| TC-019 | Unit | FR-014 | Two invoices with different numbers but the same supplier, amount, currency and date; payment has no reference | Reconcile | `ambiguous_match`; no invoice linked; `possible_match_count = 2`; both invoices later `missing_payment` |
| TC-020 | Unit | FR-014 | Payment with no reference and no supplier/amount/date candidate | Reconcile | `unmatched_payment`; review required |
| TC-021 | Unit | FR-014, ADR-0002 | Payment with no reference, amount `1200.00`, supplier `Beta Ltd` (INV-A is `Acme Ltd`) | Reconcile | `unmatched_payment`; amount alone never produces a match |
| TC-022 | Unit | FR-016 | INV-A with no payments | Reconcile | `missing_payment`; review required |

## B. Duplicate detection

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-023 | Unit | FR-011 | INV-A plus a second invoice with the same number, supplier and currency but amount `1300.00` | Reconcile with PAY-A | Second invoice is `duplicate_invoice`; INV-A is `matched` |
| TC-024 | Unit | FR-011 | Two identical INV-A rows; payment references `INV-001` once, all other fields agree | Reconcile | First invoice matches; duplicate invoice is excluded from candidates; duplicate result requires review |
| TC-025 | Unit | FR-012 | Two payments, same supplier, amount, currency, date, both without references | Reconcile | Second is `duplicate_payment`; review required; no invoice matched by the duplicate |
| TC-026 | Unit | FR-012 | Two payments, same supplier/amount/currency/date, both reference `INV-001` | Reconcile | Second is `duplicate_payment` (references compatible) |
| TC-027 | Unit | FR-012 | Two payments, same supplier/amount/currency/date, references `INV-001` and `INV-002` | Reconcile | Neither is a duplicate |
| TC-028 | Unit | FR-012 | Two payments, same supplier/amount/currency, dates 8 days apart, C7, no references | Reconcile | Neither is a duplicate (outside window) |
| TC-029 | Unit | FR-012 | Two payments, same supplier/amount, currencies GBP and USD | Reconcile | Neither is a duplicate (currency must match exactly) |

## C. Configuration, determinism and summary

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-030 | Unit | FR-010 | Window `365` | Reconcile | Accepted |
| TC-031 | Unit | FR-010 | Window `366` | Reconcile | `InvalidConfig`; no report produced |
| TC-032 | Unit | FR-010 | Tolerance `"-0.01"` | Reconcile | `InvalidConfig` |
| TC-033 | Unit | FR-010 | Tolerance `"0.001"` | Reconcile | `InvalidConfig` (more than two decimals) |
| TC-034 | Unit (property) | FR-019, NFR-002 | Randomised valid invoices/payments | Run twice with identical config | Reports are equal, including result order |
| TC-035 | Unit (property) | FR-014, NFR-002 | Randomised payments, half without references | Reconcile | No reference-less payment is ever `matched`; every `matched` has all criteria true |
| TC-036 | Unit (property) | FR-018, ADR-0003 | Randomised valid inputs | Reconcile | Status counts sum to result count; per-currency matched and variance totals equal exact decimal sums |
| TC-036a | Unit | FR-018, ADR-0003 | One matched MYR invoice and one matched USD invoice | Reconcile | `matched_by_currency` has separate `MYR` and `USD` entries; no cross-currency sum; MYR sorts first in the UI |

## D. CSV parsing and row validation

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-037 | Unit | FR-007 | Canonical invoice CSV with `£1,200.50` and `"  Acme   Ltd "` | Parse as invoice | Amount `1200.50`; supplier `Acme Ltd`; currency upper-cased; `source_row = 2` |
| TC-038 | Unit | FR-002 | Payment CSV with both reference columns | Parse as payment | Both references present; empty optional cells become `null` |
| TC-039 | Unit | FR-004, FR-005 | Headers `Invoice No`, `Supplier`, `Date`, `Total`, `CCY`; mapping supplied; dates `03/01/2026` | Parse | Mapping resolves; date parses day-first to `2026-01-03` |
| TC-040 | Unit | FR-005 | Date `31.12.2026`; `date_format = "%d.%m.%Y"` | Parse | Date `2026-12-31` |
| TC-041 | Unit | FR-004 | CSV missing `supplier_name` and no mapping | Parse | `InvalidMapping` naming the missing required column |
| TC-042 | Unit | FR-004 | Mapping sets both `invoice_number` and `amount` to the same header | Parse | `InvalidMapping` describing the conflict |
| TC-043 | Unit | FR-006 | Amount `abc` | Parse | Row error with `row = 2`, `field = "amount"` and a message |
| TC-044 | Unit | FR-006 | Amount `12.345` | Parse | Row error: more than two decimal places |
| TC-045 | Unit | FR-006 | Amounts `0` and `-5.00` in separate rows | Parse | Each is a row error: must be greater than zero |
| TC-046 | Unit | FR-006 | Currency `POUNDS` | Parse | Row error: three-letter code required |
| TC-047 | Unit | FR-005 | Date `2026-13-40` | Parse | Row error naming the field and value |
| TC-048 | Unit | FR-003, NFR-004 | 10,001 data rows | Parse | `TooManyRows { limit: 10000 }`; no records returned |
| TC-049 | Unit | FR-006 | Three rows: one valid, one bad amount, one missing date | Parse | `total_rows = 3`; two errors collected; one valid record returned |

## E. Upload API

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-050 | API | FR-001, FR-008 | Valid invoice CSV | `POST /api/v1/imports` with `kind=invoice` | `201`; id/kind/filename/row_count/created_at; matching rows exist in DB |
| TC-051 | API | FR-002 | Valid payment CSV | Upload with `kind=payment` | `201`; payment rows persisted |
| TC-052 | API | FR-001 | No `file` part | Upload | `400 invalid_request`; nothing persisted |
| TC-053 | API | FR-001 | `kind=ledger` | Upload | `422 validation_failed` |
| TC-054 | API | FR-001, FR-003 | File `invoices.txt` with `text/plain` | Upload | `415 unsupported_media_type` |
| TC-055 | API | FR-003 | 11 MB CSV | Upload | `413 payload_too_large`; no import row |
| TC-056 | API | FR-003 | 10,001-row CSV | Upload | Rejected with error envelope; no import or rows persisted |
| TC-057 | API | FR-006, FR-024 | CSV with two invalid rows | Upload | `422`; `details.errors[]` has row/field/message; import batch count is 0 |
| TC-058 | API | FR-004 | `mapping` field containing invalid JSON | Upload | `422 validation_failed`; no persistence |
| TC-059 | API | FR-004 | Mapping names a header absent from the CSV | Upload | `422`; message names the mapped column |

## F. Reconciliation API, history and health

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-060 | API | FR-009, FR-017 | Two successful imports | `POST /api/v1/reconciliations` with both IDs | `201`; detail shape with config, summary and ordered results |
| TC-061 | API | FR-009 | Same imports; body omits optional fields | Create run | Config is 7 days and `"0.00"`; response and DB agree |
| TC-062 | API | FR-009 | Random UUID as `invoice_import_id` | Create run | `404 not_found` |
| TC-063 | API | FR-010 | Window `400` | Create run | `422`; no reconciliation row |
| TC-064 | API | FR-010 | Tolerance `"0.001"` | Create run | `422`; no row |
| TC-065 | API | FR-020 | Three reconciliations created at distinct times | `GET /api/v1/reconciliations` | Items newest first; each has id, time, import IDs, config, summary |
| TC-066 | API | FR-021 | One completed run | `GET /api/v1/reconciliations/{id}` | Full results in stored order with snapshots and criteria |
| TC-067 | API | FR-021 | Unknown UUID | Get detail | `404 not_found` with error envelope |
| TC-068 | API | FR-022 | Report with mixed statuses | Get detail and list | Every result has `review_required`; summary count equals number of true results |
| TC-069 | API | FR-031 | Running API | `GET /health` | `200`; body has `status = "ok"` and `version = "0.1.0"` |

## G. Export

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-070 | API | FR-023 | Completed run | `GET .../export.csv` | `200 text/csv`; `Content-Disposition` attachment `reconciliation-{id}.csv`; exact documented header row |
| TC-071 | API | FR-023, ADR-0003 | Report containing amount `1200.00` and variance `0.01` | Export | Two-decimal values match the detail response as strings |
| TC-072 | API | FR-024 | Cells beginning with `=`, `+`, `-`, `@` | Export | Each is prefixed with `'` |
| TC-073 | API | FR-024 | Cells beginning with tab and carriage return | Export | Each is prefixed with `'` and CSV remains valid |
| TC-074 | API | FR-024 | Explanation containing comma, quote and newline | Export | Field is correctly quoted/escaped; content preserved |
| TC-075 | API | FR-023 | Result with only an invoice (missing payment) | Export | Payment cells are empty; no invented values |
| TC-076 | API | FR-023, FR-017 | Completed run | Export | `criteria` column contains the JSON evidence; status and explanation match detail |
| TC-077 | API | FR-023 | Unknown UUID | Export | `404 not_found` |

## H. Frontend

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-078 | UI | FR-025 | API mocked/available | Select invoice CSV and upload | Success state shows row count and import ID |
| TC-079 | UI | FR-029 | API returns 422 with two row errors | Upload | Both errors shown with row, field and message; file selection retained |
| TC-080 | UI | FR-025 | Only the invoice import succeeded | Inspect reconcile action | Disabled with an explanation; enabled after payment import succeeds |
| TC-081 | UI | FR-026 | Non-canonical CSV | Open mapping controls | Logical fields can be mapped to headers; mapping is sent on upload |
| TC-082 | UI | FR-026 | Unsupported automatic dates | Choose a date format | Format is sent; success and error states behave as in TC-079 |
| TC-083 | UI | FR-027 | Report with mixed statuses | Open report | Summary counts, matched amount and variance match the API strings |
| TC-084 | UI | FR-027, FR-022 | Report with review items | Toggle review filter | Only `review_required` results remain; totals stay visible |
| TC-085 | UI | FR-030 | Amount `"1234567890123456.78"` | Render report | Value displays exactly; no precision loss or numeric coercion |
| TC-086 | UI | FR-028 | Two historical runs | Open history and select one | Newest first; selected run loads full detail |
| TC-087 | UI | FR-023 | Completed report | Trigger export | Browser downloads `reconciliation-{id}.csv` |
| TC-088 | UI | FR-029 | API returns 500 with an internal message | Trigger request | User sees a safe message and retry action; no SQL, path or stack trace |
| TC-088a | UI | FR-018, FR-030 | Report with MYR and USD matched values | Open the Matched value currency selector and choose USD | Selector shows the US flag and USD; only the USD value remains visible; MYR disappears; no conversion occurs |
| TC-088b | UI | FR-018 | Report without a EUR matched value | Select EUR in the Matched value currency selector | Value shows an em dash; text says `No matched value in EUR` |
| TC-089 | E2E | All Must flows | Stack running with sample data | Upload invoices, upload payments, reconcile, open first review item, export, open history | Report completes; review item shows explanation; export downloads; history reopens the same run |
| TC-089a | E2E | FR-034–FR-038 | Stack running with sample data | Complete reconciliation, switch Matched value currency, open Home, click exception treemap | Currency value changes without cross-currency mixing; Home renders real analytics; findings URL is filtered and opens the run |
| TC-097 | API | FR-034, FR-035 | MYR and USD reconciliations | GET `/analytics` for MYR, then USD | Counts and matched value are isolated per currency; no cross-currency total |
| TC-098 | API | FR-034 | Empty database | GET `/analytics` for one day | Zero totals, empty sparse series, `sufficient_history = false` |
| TC-099 | API | FR-034, FR-037 | Runs in January and February | GET `/analytics` for the range | Monthly buckets contain the correct matched/exception counts; activity is sparse; sufficient history is true |
| TC-100 | API | FR-038 | Findings in two currencies and statuses | GET `/findings` with status/group/currency filters | Only matching currency/status rows; bounded total/limit/offset |
| TC-101 | API | FR-035 | Currency `ABC` or inverted date range | GET `/analytics` | 400 `invalid_request` |
| TC-102 | UI | FR-037 | Empty analytics response | Render Home | Empty/limited-history messages; no fabricated percentage or cross-currency total |

## H2. Phase 3 workflows

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-110 | API | Search | Reconciled MYR data | GET `/search?q=INV-1001&types=invoice` | Invoice result with id/reference/currency; no cross-currency rows |
| TC-111 | API | Search | Existing invoice | GET `/records/invoice/{id}` | Snapshot plus related reconciliation results |
| TC-112 | API | Exceptions | Open exception | POST note, then PATCH to under_investigation | Note persisted; history has both entries |
| TC-113 | API | Exceptions | Under investigation | PATCH back to open | Allowed transition succeeds |
| TC-114 | API | Imports | Previously imported file | POST identical file | 409 `duplicate_import` with existing import details |
| TC-115 | API | Templates | Valid invoice mapping | POST, PUT, DELETE template | 201/200/204 and list reflects changes |
| TC-116 | API | Reports | Persisted run | GET summary CSV, matched XLSX, exceptions PDF | Correct content type and non-empty file; no cross-currency mix |
| TC-117 | API | Comparison | Two runs | GET `/reconciliations/compare` | Matched/exception/unmatched metrics and deltas are currency-scoped |
| TC-118 | API | Periods | Run with period fields | GET `/reconciliations?period=2026-08` | Only the matching period returns; total is correct |
| TC-119 | E2E | Phase 3 | Rebuilt Compose stack | Upload, reconcile, report, duplicate override, template, exception note/status, compare | Every step succeeds in the browser; downloads are valid |
| TC-120 | UI | Language | Header EN/BM switch | Toggle to BM and back | Static UI switches language, switches persist, backend data remains unchanged |
| TC-121 | UI | Theme | Header theme menu | Select dark, system and light | Dark class follows selection; system follows `prefers-color-scheme`; light is default |
| TC-122 | UI | Home layout | Four analytics cards | View at 1440×900 and 1920×1080, 100% zoom | All four chart cards are fully visible without vertical scrolling |

## I. Security and operations

| ID | Level | Covers | Preconditions | Steps | Expected result |
| --- | --- | --- | --- | --- | --- |
| TC-090 | API | NFR-006 | Allowed origin configured | Browser request from allowed origin | Response includes the matching CORS header |
| TC-091 | API | NFR-006 | Unlisted origin | Browser request | Response is blocked by the browser; no wildcard header |
| TC-092 | API | NFR-008 | Any import or reconciliation request | Inspect application logs | No supplier names, references, amounts or file contents appear |
| TC-093 | API | NFR-007 | Header named `amount; DROP TABLE invoices;--` | Upload with mapping to that header | Treated as an ordinary header name; no SQL execution; tables intact |
| TC-094 | API | NFR-007 | Forced internal failure | Call the failing endpoint | Error envelope only; no SQL, filesystem path, secret or stack trace |
| TC-095 | API | FR-003, NFR-004 | Row count exactly 10,000 | Upload | Accepted (limit is inclusive) |
| TC-096 | API | FR-003 | File exactly 10 MB | Upload | Accepted; larger than 10 MB is rejected (TC-055) |

## Coverage map

| Requirement group | Test cases |
| --- | --- |
| FR-001 to FR-008 (import) | TC-037 to TC-059, TC-095, TC-096 |
| FR-009 to FR-019 (engine) | TC-001 to TC-036, TC-060 to TC-064 |
| FR-020 to FR-024 (history/export) | TC-065 to TC-077 |
| FR-025 to FR-030 (frontend) | TC-078 to TC-088 |
| FR-031 to FR-033 (ops/sample) | TC-069, TC-089 |
| NFR-001 to NFR-004 (precision/performance) | TC-034 to TC-036, TC-071, TC-085 |
| NFR-005 to NFR-011 (security) | TC-054, TC-055, TC-072 to TC-074, TC-090 to TC-094 |
| NFR-012 to NFR-021 (ops/docs) | TC-069, TC-089, TC-096 |
| Phase 3 workflows | TC-110 to TC-119 |

Status coverage: every one of the ten statuses appears in TC-001 to TC-029.
Boundary coverage: tolerance (TC-003, TC-004), date window (TC-005 to TC-008),
row limit (TC-048, TC-095), file size (TC-055, TC-096).
