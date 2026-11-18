# Reconly — Requirements (MVP v0.1.0)

| Field | Value |
| --- | --- |
| Status | Active — MVP |
| Last updated | 2026-11-18 |
| Source of truth | Engine behaviour: `crates/reconciliation-core`; API: [api-contract.md](../architecture/api-contract.md); schema: `migrations/0005_pdf_import_metadata.sql` |
| Related | [PRD](PRD.md) · [User stories](user-stories.md) · [Test cases](../testing/test-cases.md) |

Requirements use **FR-** for functional and **NFR-** for non-functional items.
Acceptance criteria are testable statements. Phase values refer to the roadmap
phases (0 foundations, 1 engine, 2 API/database, 3 frontend, 4 hardening).

## 1. Import and validation

### FR-001 — Upload invoice CSV

**Phase:** 2
**Acceptance criteria**
- `POST /api/v1/imports` accepts `multipart/form-data` with `kind=invoice` and
  a `file` part.
- The file must have a `.csv` extension and a `text/csv` (or equivalent CSV)
  media type; otherwise the request fails with `unsupported_media_type`.
- A valid file returns `201` with `id`, `kind`, `original_filename`,
  `row_count` and `created_at`.
- The import and all its rows are persisted together; a failure persists
  nothing.

### FR-002 — Upload payment CSV

**Phase:** 2
**Acceptance criteria**
- `POST /api/v1/imports` accepts `kind=payment` with the same limits and
  response shape as FR-001.
- Payment-specific optional columns (`payment_reference`,
  `invoice_reference`) are parsed when present.

### FR-003 — Enforce upload limits

**Phase:** 2
**Acceptance criteria**
- Files larger than 10 MB are rejected with `payload_too_large` and no rows
  are persisted.
- Files with more than 10,000 data rows are rejected with an error envelope
  and no rows are persisted.
- Limits are enforced server-side; client-side checks are advisory only.

### FR-004 — Column mapping

**Phase:** 2
**Acceptance criteria**
- Without a mapping, canonical headers are used (`invoice_number`,
  `supplier_name`, `invoice_date`, `due_date`, `amount`, `currency`,
  `purchase_order`, `payment_reference`, `payment_date`,
  `invoice_reference`).
- A `mapping` JSON object may map any logical field to a CSV header name or
  `null`; `null` falls back to the canonical name.
- Header matching is case-insensitive and treats separators (spaces, hyphens,
  punctuation) as underscores.
- Missing required columns or two logical fields mapped to the same column
  produce `validation_failed` (422) with a clear message.

### FR-005 — Date format support

**Phase:** 2
**Acceptance criteria**
- Without `date_format`, dates are parsed in this fixed order: `%Y-%m-%d`,
  `%d/%m/%Y`, `%d-%m-%Y`, `%Y/%m/%d`, `%d.%m.%Y`.
- An explicit `date_format` (chrono format) takes precedence.
- A date that matches no format produces a row error naming the row, field
  and value.

### FR-006 — Row-level validation

**Phase:** 1 (engine) / 2 (API)
**Acceptance criteria**
- Required invoice fields: `invoice_number`, `supplier_name`,
  `invoice_date`, `amount`, `currency`.
- Required payment fields: `supplier_name`, `payment_date`, `amount`,
  `currency`.
- Amounts must parse as decimals, be greater than zero, and have at most two
  decimal places after normalisation. Currency must be a three-letter
  alphabetic code.
- Every invalid row is reported with `row`, `field` and `message`; multiple
  errors are returned in one response.
- An import containing errors is rejected as a whole and not persisted.
- A single bad row never panics the parser or hides other errors.

### FR-007 — Normalisation

**Phase:** 1
**Acceptance criteria**
- Text fields are trimmed and internal whitespace is collapsed.
- Invoice and payment references are compared case-insensitively with
  whitespace collapsed and a leading `#` removed; other punctuation is
  preserved.
- Supplier names are compared case-insensitively, with `&` treated as `AND`
  and trailing legal suffixes (`LTD`, `LIMITED`, `PLC`, `INC`, `LLC`, `GMBH`,
  `SDN`, `BHD`, `PTE`, `CO`, `COMPANY`) removed.
- Currency codes are upper-cased and validated as three ASCII letters.
- Original display values remain intact on stored records.

### FR-008 — Import metadata

**Phase:** 2
**Acceptance criteria**
- Each import stores `id`, `kind`, `original_filename`, `row_count`,
  `column_mapping` and `created_at`.
- `row_count` equals the number of validated data rows persisted.
- Imports are addressed by UUID in subsequent reconciliation requests.

## 2. Reconciliation

### FR-009 — Create a reconciliation

**Phase:** 1 (engine) / 2 (API)
**Acceptance criteria**
- `POST /api/v1/reconciliations` accepts `invoice_import_id`,
  `payment_import_id`, optional `date_window_days` and optional
  `amount_tolerance`.
- Defaults are 7 days and `"0.00"`.
- Success returns `201` with the full report: summary and ordered results.
- A referenced import that does not exist returns `not_found`.

### FR-010 — Validate reconciliation configuration

**Phase:** 1 / 2
**Acceptance criteria**
- `date_window_days` must be 0–365 inclusive.
- `amount_tolerance` must be ≥ 0 and have at most two decimal places.
- Invalid configuration is rejected before matching; no reconciliation is
  persisted.

### FR-011 — Detect duplicate invoices

**Phase:** 1
**Acceptance criteria**
- Invoices sharing normalised invoice number, normalised supplier and exact
  currency are duplicates.
- The earliest occurrence can be matched; every later occurrence is reported
  as `duplicate_invoice` with `review_required = true`.
- Duplicate invoices are never consumed by a payment match.

### FR-012 — Detect duplicate payments

**Phase:** 1
**Acceptance criteria**
- Payments sharing normalised supplier, exact amount, exact currency, a date
  difference within the configured window and compatible invoice references
  are duplicates.
- References are compatible when both are absent or both normalise equally;
  one absent and one present is not compatible.
- Later occurrences are reported as `duplicate_payment` with
  `review_required = true` and are excluded from matching.

### FR-013 — Match by invoice reference with supplier disambiguation

**Phase:** 1
**Acceptance criteria**
- A payment with an invoice reference is matched against invoices whose
  normalised invoice number equals the normalised reference.
- Consumed and duplicate invoices are excluded from candidates.
- If exactly one candidate has the same normalised supplier, it is chosen.
- If no candidate matches the supplier but exactly one candidate exists, it is
  chosen and evaluated (yielding `supplier_mismatch` when supplier differs).
- Multiple remaining candidates with the same supplier, or multiple
  candidates with differing suppliers and no unique supplier match, produce
  `ambiguous_match` with the candidate count.
- A reference with no available invoice produces `unmatched_payment` with an
  explanation distinguishing "not imported" from "already matched or
  duplicate".

### FR-014 — Never auto-match reference-less payments

**Phase:** 1
**Acceptance criteria**
- A payment without an invoice reference is never reported as `matched`.
- Candidate invoices must be unconsumed, non-duplicate, same normalised
  supplier, same currency, within amount tolerance and within the date window.
- Exactly one candidate yields `ambiguous_match` with the candidate linked and
  `review_required = true`.
- Multiple candidates yield `ambiguous_match` with no invoice linked and the
  candidate count recorded.
- No candidates yield `unmatched_payment` with `review_required = true`.

### FR-015 — Classify discrepancies in priority order

**Phase:** 1
**Acceptance criteria**
- For a chosen invoice/payment pair, checks run in this order: currency,
  supplier, amount, date.
- The first failing check determines the status: `currency_mismatch`,
  `supplier_mismatch`, `amount_discrepancy`, `date_discrepancy`.
- Every check passing produces `matched` with `review_required = false`.
- A match is never based solely on amount.
- Amount comparison uses absolute variance against tolerance; date comparison
  uses absolute day difference against the window. Both boundaries are
  inclusive.

### FR-016 — Report missing payments

**Phase:** 1
**Acceptance criteria**
- Every invoice not consumed by a match and not marked duplicate is reported
  as `missing_payment`.
- The result includes the invoice, an explanation and
  `review_required = true`.

### FR-017 — Explain every result

**Phase:** 1
**Acceptance criteria**
- Every result contains `status`, optional `invoice`, optional `payment`,
  `criteria`, `explanation` and `review_required`.
- Criteria record: reference matched, supplier matched, amount matched,
  currency matched, date within window, signed day difference, signed amount
  variance and possible-match count.
- Explanations identify the records involved and the reason for the status,
  without ambiguity or jargon.

### FR-018 — Summarise the run

**Phase:** 1 / 2
**Acceptance criteria**
- The summary counts invoice and payment totals, every status count and results
  requiring review.
- `matched_by_currency` groups the value of `matched` invoice amounts by ISO
  currency code; `variance_by_currency` groups non-zero absolute variances by
  the invoice currency.
- Amounts in different currencies are never combined. MYR is the default
  display currency; USD, EUR, INR and GBP are accepted and handled
  independently. No FX conversion is performed.
- Totals use decimal arithmetic and serialise as strings.
- The report's **Matched value** card has a flag-based currency selector
  (MYR default; USD, EUR, INR, GBP options). Selecting a currency shows only
  that currency's matched total, with a clear empty state when no value exists.
  This is a display filter, not an FX conversion.

### FR-019 — Deterministic output

**Phase:** 1
**Acceptance criteria**
- Identical inputs and configuration produce identical results, ordering and
  summary on every run.
- No randomness, clocks, external calls or heuristic scoring influence
  matching.
- Result ordering is stable: duplicate invoices first, then per-payment
  results in input order, then missing payments in invoice input order.

## 3. Review, history and export

### FR-020 — List reconciliation history

**Phase:** 2
**Acceptance criteria**
- `GET /api/v1/reconciliations` returns items newest first by `created_at`.
- Each item includes `id`, `created_at`, both import IDs, config and summary.
- No invoice or payment row contents are required in the list response.

### FR-021 — View reconciliation detail

**Phase:** 2
**Acceptance criteria**
- `GET /api/v1/reconciliations/{id}` returns config, summary and ordered
  results with full invoice/payment snapshots.
- An unknown ID returns `not_found` with the standard error envelope.

### FR-022 — Surface review requirements

**Phase:** 2 (API) / 3 (UI)
**Acceptance criteria**
- Every result exposes `review_required`; the summary exposes a
  `review_required` count.
- The frontend distinguishes review-required results visually and textually.
- The API allows filtering or scanning by review flag on the client without
  recomputing matching logic.

### FR-023 — Export reconciliation CSV

**Phase:** 2
**Acceptance criteria**
- `GET /api/v1/reconciliations/{id}/export.csv` returns `text/csv` as an
  attachment named `reconciliation-{id}.csv`.
- Columns are exactly: `status`, `review_required`, `invoice_number`,
  `supplier_name`, `invoice_date`, `invoice_amount`, `invoice_currency`,
  `payment_reference`, `payment_date`, `payment_amount`, `payment_currency`,
  `variance`, `explanation`, `criteria`.
- Amounts in the export are exact two-decimal values matching the report.

### FR-024 — Prevent spreadsheet formula injection

**Phase:** 2
**Acceptance criteria**
- Any exported cell beginning with `=`, `+`, `-`, `@`, tab or carriage return
  is prefixed with `'`.
- Escaping is applied to every cell, including explanations and references.
- CSV quoting/escaping remains valid for commas, quotes and newlines.

## 4. Frontend

### FR-025 — Upload workflow

**Phase:** 3
**Acceptance criteria**
- The UI allows selecting and uploading invoice and payment CSVs as separate
  imports, with progress and result feedback.
- Upload errors show the server's message and, for validation errors, the
  affected rows and fields.
- The UI does not proceed to reconciliation until both imports succeed.

### FR-026 — Mapping and format controls

**Phase:** 3
**Acceptance criteria**
- When canonical headers are unavailable, the UI lets the user map logical
  fields to source headers.
- The UI lets the user choose a date format when automatic detection is not
  appropriate.
- Mapping and format choices are sent with the upload; no client-side
  matching or parsing rules are duplicated.

### FR-027 — Results and review view

**Phase:** 3
**Acceptance criteria**
- The summary shows counts per status, review count, matched amount and
  variance total.
- Results show status, records, criteria evidence and explanation; monetary
  values are formatted for display but never converted to JavaScript numbers.
- Review-required results are visually distinct and can be inspected
  individually.

### FR-028 — History view

**Phase:** 3
**Acceptance criteria**
- The UI lists previous reconciliations with creation time, config and
  summary.
- Selecting an item opens the full detail and export action.

### FR-029 — Error presentation

**Phase:** 3
**Acceptance criteria**
- Network, validation and server errors are shown in human-readable form.
- Upload validation errors list row, field and message.
- Unexpected errors present a retry path and do not display raw server
  internals.

### FR-030 — Money as strings

**Phase:** 3
**Acceptance criteria**
- Amounts remain strings in transport and component props.
- Display formatting adds grouping/currency presentation only; no arithmetic
  is performed in JavaScript.
- TypeScript strict mode is enabled, including `noUncheckedIndexedAccess`.

## 5. Operations and delivery

### FR-031 — Health endpoint

**Phase:** 2
**Acceptance criteria**
- `GET /health` returns `200` with `{"status":"ok","version":"0.1.0"}` when
  the process is serving.
- The endpoint is usable by Railway and container health checks.

### FR-032 — OpenAPI description

**Phase:** 2
**Acceptance criteria**
- The API exposes an OpenAPI document generated with Utoipa covering all v1
  endpoints and schemas.
- Decimal fields are documented as strings.
- The description matches [api-contract.md](../architecture/api-contract.md).

### FR-033 — Sample data

**Phase:** 0
**Acceptance criteria**
- `sample-data/` contains invoice and payment CSVs that exercise matched,
  discrepancy, duplicate, missing and unmatched outcomes.
- Sample files use fictional suppliers and contain no real financial data.

## 5a. Home analytics

### FR-034 — Aggregate analytics API

**Phase:** 3 / 4
**Acceptance criteria**
- `GET /api/v1/analytics` returns matched value, matched/exception activity,
  status/discrepancy counts, outstanding exposure by exception type and monthly
  performance.
- Date range defaults to 90 days, is capped at 365 days, and rejects inverted
  ranges.
- Every monetary value is a decimal string in the selected currency.

### FR-035 — Currency isolation

**Phase:** 3 / 4
**Acceptance criteria**
- Analytics accepts MYR, USD, EUR, INR and GBP and filters all counts and
  amounts by the selected currency.
- Matched value is read from `matched_by_currency`; no cross-currency sum or FX
  conversion is performed.
- Status, activity and exposure counts exclude findings in other currencies.

### FR-036 — Home dashboard

**Phase:** 3 / 4
**Acceptance criteria**
- Home shows matched value over time, matched vs exception activity, exception
  treemap and monthly performance using real persisted data.
- Date-range and currency filters refresh the data.
- Chart elements navigate to `/findings` with the corresponding status/group,
  date and currency filters.
- The Home tab label is used; overview functionality remains available.

### FR-037 — Honest analytics states

**Phase:** 3 / 4
**Acceptance criteria**
- Loading, empty, insufficient-history and API error states are visible.
- Sparse buckets are not zero-filled into misleading trends.
- No percentage/delta is shown when the underlying periods cannot support it.
- Outstanding exposure amounts use a documented category formula and never mix
  currencies.

### FR-038 — Findings drill-down

**Phase:** 3 / 4
**Acceptance criteria**
- `GET /api/v1/findings` filters by status, matched/exception group, currency
  and date range with bounded pagination.
- The Findings page shows status, run date, invoice/payment reference, supplier,
  amount and explanation, and links back to the reconciliation run.

## 5b. Identity and tenancy

### FR-039 — Authenticated organization scope

**Phase:** 4
**Acceptance criteria**
- The web app requires Clerk sign-in for the dashboard and business API routes.
- The API verifies Clerk session tokens and resolves an active organization
  membership; a user with one active membership can resolve it when the token
  omits `org_id`.
- Business data is scoped to the active organization; cross-tenant object IDs
  return `404`.
- OWNER, ADMIN, FINANCE_MANAGER, FINANCE_EXECUTIVE and VIEWER permissions are
  enforced by the API and mirrored in the UI.
- Organization creation, invitations, member removal, role changes, ownership
  transfer and audit events are available through the documented APIs.
- Production API documentation and operator tooling are disabled unless
  explicitly configured.

## 5c. PDF imports

### FR-040 — Reviewed PDF invoice and payment import

**Phase:** 4
**Acceptance criteria**
- `POST /api/v1/imports/pdf/preview` accepts a PDF and returns parsed rows with
  field confidence and warnings without persisting an import.
- `POST /api/v1/imports/pdf` accepts reviewed rows, revalidates the PDF and
  rows, and persists an organization-scoped import with PDF metadata.
- Text-layer extraction is used first; self-hosted Tesseract OCR is the fallback.
- PDFs are limited to 10 MB and 25 pages and never stored as raw files.
- Invalid, encrypted or unusable PDFs fail without partial persistence.
- Import history identifies PDF imports and their extraction method.

## 6. Non-functional requirements

### NFR-001 — Financial precision

**Phase:** 1
**Acceptance criteria**
- All monetary values use `rust_decimal::Decimal` in Rust and are stored as
  `NUMERIC(18,2)`.
- JSON transports amounts as decimal strings.
- No `f64`/`f32` is used for money in Rust, TypeScript or tests.

### NFR-002 — Determinism and reproducibility

**Phase:** 1
**Acceptance criteria**
- Repeated runs with identical inputs/configuration produce byte-identical
  JSON (excluding IDs and timestamps generated per run).
- Property tests assert no amount-only matches and stable date-window
  boundaries.

### NFR-003 — Performance

**Phase:** 4
**Acceptance criteria (targets, verified in Phase 4)**
- A 10,000-row import validates and persists within 5 seconds on a small
  (1 vCPU / 512 MB) instance, excluding network time.
- A 10,000 × 10,000 reconciliation completes within 30 seconds on the same
  instance.
- The frontend renders a 1,000-result report without blocking the main thread
  for more than 1 second.

### NFR-004 — Capacity ceiling

**Phase:** 4
**Acceptance criteria**
- The system supports multiple organizations with up to 10,000 records per side
  per reconciliation run.
- Load beyond the stated limits is rejected at upload, not degraded silently.

### NFR-005 — Security boundary

**Phase:** 4
**Acceptance criteria**
- Business routes require Clerk authentication and an active organization
  membership.
- Tenant isolation and fixed-role authorization are enforced by the API, not
  only by the UI.
- Deployment guidance requires restricted origins, protected secrets and a
  Clerk production instance before real data is used.
- The portfolio demo remains documented as unsuitable for real financial data.

### NFR-006 — CORS

**Phase:** 2
**Acceptance criteria**
- CORS allows only explicitly configured origins.
- Wildcard origins are not used in production configuration.

### NFR-007 — Injection resistance

**Phase:** 2
**Acceptance criteria**
- All SQL uses parameterised SQLx queries.
- SQL, filesystem paths and secrets are never included in API error bodies.
- External input is validated at the API boundary.

### NFR-008 — Logging and data minimisation

**Phase:** 2 / 4
**Acceptance criteria**
- Logs do not contain supplier names, invoice/payment references, amounts or
  file contents.
- Logs may contain request IDs, status codes, timings and error categories.
- Stack traces are not returned to clients.

### NFR-009 — Export injection protection

**Phase:** 2
**Acceptance criteria**
- Every CSV export cell is checked for formula-prefix characters and escaped.
- Tests cover `=`, `+`, `-`, `@`, tab and carriage-return prefixes.

### NFR-010 — Transport security

**Phase:** 4
**Acceptance criteria**
- Production traffic is served over HTTPS by the hosting platforms.
- The API does not terminate plaintext public traffic in production.

### NFR-011 — Secrets management

**Phase:** 0 / 4
**Acceptance criteria**
- No secrets, `.env` files or credentials are committed.
- Runtime secrets are injected via environment variables by the platform.

### NFR-012 — Availability and health

**Phase:** 4
**Acceptance criteria**
- A failing health check is detectable by the platform within 60 seconds.
- Cold starts on free tiers are documented and do not lose persisted data.

### NFR-013 — Migration safety

**Phase:** 2
**Acceptance criteria**
- Migrations are append-only; applied migrations are never edited.
- Migrations run as a release/pre-deploy step and are idempotent from the
  migration tool's perspective.
- Schema changes are backwards compatible for at least one deploy cycle.

### NFR-014 — Portability

**Phase:** 0 / 4
**Acceptance criteria**
- Local development runs via Docker Compose for PostgreSQL and native Rust
  tooling for the API.
- The API builds as a container image and runs with only environment
  configuration.

### NFR-015 — Maintainability and dependency rule

**Phase:** 0
**Acceptance criteria**
- `apps/web` depends on `apps/api` only over HTTP.
- `apps/api` depends on `reconciliation-core`.
- `reconciliation-core` has no HTTP, database, filesystem or frontend
  dependencies.
- Business logic remains in small, unit-testable functions.

### NFR-016 — Testing and CI

**Phase:** 0 / 4
**Acceptance criteria**
- CI runs formatting, Clippy with `-D warnings`, Rust tests, frontend
  typecheck/build/tests and Docker builds before merge.
- A manual browser smoke test is completed before release.
- No test is weakened or deleted to make a change pass.

### NFR-017 — Accessibility

**Phase:** 3 / 4
**Acceptance criteria (targets)**
- Core workflow is keyboard operable.
- Form controls have programmatic labels; errors are associated with fields.
- Colour is not the sole indicator of status.
- Target WCAG 2.1 AA contrast for text and controls.

### NFR-018 — Browser support

**Phase:** 3
**Acceptance criteria**
- Current versions of Chrome, Edge, Firefox and Safari are supported.
- The app degrades gracefully if JavaScript fails (visible error message).

### NFR-019 — Cost

**Phase:** 4
**Acceptance criteria**
- The demo deployment fits within Vercel and Railway free tiers.
- Free-tier limitations (sleep, storage, connection limits) are documented in
  the deployment guide.

### NFR-020 — Documentation

**Phase:** 0–4
**Acceptance criteria**
- Product, architecture, decision, testing and deployment docs are current
  with implemented behaviour.
- ADRs are superseded, never silently rewritten.
- Progress and task tracking documents are updated each phase.

### NFR-021 — Retention and deletion

**Phase:** 4
**Acceptance criteria**
- MVP exposes no user-facing delete/edit of reconciliations; the report is an
  immutable evidence record.
- Deleting an import cascades to its invoice/payment rows but is blocked
  while a reconciliation references it.
- Deleting a reconciliation cascades to its results.
- Operational retention/backup guidance is documented.

## 7. Traceability summary

| Phase | Requirement focus |
| --- | --- |
| 0 | NFR-011, NFR-014, NFR-015, NFR-016, NFR-020, FR-033 |
| 1 | FR-006, FR-007, FR-009 to FR-019, NFR-001, NFR-002 |
| 2 | FR-001 to FR-005, FR-008, FR-010, FR-020 to FR-024, FR-031, FR-032, NFR-005 to NFR-009, NFR-013 |
| 3 | FR-022, FR-025 to FR-030, NFR-017, NFR-018 |
| 4 | FR-039, FR-040, NFR-003, NFR-004, NFR-005, NFR-010, NFR-012, NFR-019, NFR-021 plus release verification |

User-story coverage: [user-stories.md](user-stories.md). Executable checks:
[test-cases.md](../testing/test-cases.md).
