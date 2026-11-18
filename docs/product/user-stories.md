# Reconly — User Stories (MVP v0.1.0)

| Field | Value |
| --- | --- |
| Status | Active — MVP backlog |
| Last updated | 2026-11-18 |
| Related | [PRD](PRD.md) · [Requirements](requirements.md) · [Roadmap](../planning/roadmap.md) |
| Priority | Must = release-blocking; Should = expected for v0.1.0; Could = if time permits |

Stories are grouped into epics. Each story has an ID, priority, phase and
Given/When/Then acceptance criteria.

## EP-01 — Upload reconciliation data

### US-001 — Upload invoices (Must, Phase 2)

As a finance administrator, I want to upload a supplier invoice CSV so that
Reconly can reconcile the invoices against payments.

- **Given** a CSV with the required invoice columns,
  **when** I upload it as an invoice import,
  **then** the API stores the import and returns an import ID and row count.
- **Given** a file that is not CSV or exceeds 10 MB,
  **when** I upload it,
  **then** it is rejected with a clear error and nothing is stored.

### US-002 — Upload payments (Must, Phase 2)

As a finance administrator, I want to upload a payment CSV so that payments can
be compared with invoices.

- **Given** a CSV with supplier, payment date, amount and currency,
  **when** I upload it as a payment import,
  **then** the API stores the import and returns an import ID and row count.
- **Given** optional payment/invoice references,
  **when** the columns exist,
  **then** they are stored and used during matching.

### US-003 — See upload progress and outcome (Should, Phase 3)

As a user, I want feedback while files upload so that I know the operation is
progressing.

- **Given** a selected file,
  **when** I start the upload,
  **then** the UI shows a pending state and then success with the row count.
- **Given** a failed upload,
  **when** the request completes,
  **then** the UI shows the reason without losing my file selection.

### US-004 — Upload both sides before reconciling (Must, Phase 3)

As a user, I want the reconcile action disabled until both imports succeed so
that I cannot create an incomplete run.

- **Given** only one successful import,
  **when** I look at the reconcile action,
  **then** it is unavailable with an explanation.
- **Given** both imports succeeded,
  **when** I continue,
  **then** both import IDs are available for the run.

### US-005 — Use realistic sample data (Could, Phase 0)

As a new user, I want sample CSVs so that I can try the workflow without
preparing my own data.

- **Given** the repository's `sample-data/`,
  **when** I upload the samples,
  **then** the report includes matched, duplicate, discrepancy, missing and
  unmatched examples.
- All sample suppliers and records are fictional.

## EP-02 — Map custom CSV columns and formats

### US-006 — Map non-canonical headers (Must, Phase 3)

As a user with exports that use different header names, I want to map my
columns so that I do not have to edit the CSV.

- **Given** a CSV with headers such as `Invoice No` and `Supplier`,
  **when** I map them to the logical fields,
  **then** the upload succeeds using those headers.
- **Given** a mapping that reuses one column for two fields,
  **then** the upload is rejected with a clear message.

### US-007 — Choose a date format (Should, Phase 3)

As a user with non-standard dates, I want to specify the date format so that
valid rows are not rejected.

- **Given** dates such as `31.12.2026` and no automatic match,
  **when** I set `%d.%m.%Y`,
  **then** the rows parse successfully.
- **Given** a value that does not match the chosen format,
  **then** the row error names the field and value.

### US-008 — Trust automatic date detection (Should, Phase 3)

As a user with common date formats, I want the system to detect them so that I
can upload without extra configuration.

- **Given** ISO or day-first dates in the supported list,
  **when** I upload without a format,
  **then** dates are parsed deterministically in the documented order.
- **Given** an ambiguous/unsupported value,
  **then** the row is rejected rather than guessed.

## EP-03 — Run a reconciliation

### US-009 — Start a reconciliation with defaults (Must, Phase 3)

As a user, I want to run a reconciliation with sensible defaults so that I can
get a result quickly.

- **Given** two successful imports,
  **when** I start a reconciliation without changing settings,
  **then** it runs with a 7-day window and 0.00 tolerance.
- **Then** I am taken to the completed report.

### US-010 — Adjust the date window (Should, Phase 3)

As a user whose payments settle later, I want to widen the date window so that
legitimate matches are not reported as date discrepancies.

- **Given** a configured window from 0 to 365,
  **when** the run completes,
  **then** date comparisons use that exact inclusive window.
- **Given** a value outside 0–365,
  **then** the run is rejected before matching.

### US-011 — Apply an amount tolerance (Should, Phase 3)

As a user who expects small variances such as bank fees, I want a tolerance so
that near-exact payments can still match.

- **Given** a tolerance with at most two decimals,
  **when** the variance is within tolerance,
  **then** the result can be `matched`.
- **Given** a negative or higher-precision tolerance,
  **then** the run is rejected.

### US-012 — Detect duplicate invoices (Must, Phase 1)

As a finance administrator, I want duplicate invoice rows flagged so that I do
not treat duplicated data as separate liabilities.

- **Given** two invoices with the same normalised number, supplier and
  currency,
  **when** I reconcile,
  **then** the later one is `duplicate_invoice` and requires review.
- **Then** the earlier invoice remains eligible for matching.

### US-013 — Detect duplicate payments (Must, Phase 1)

As a finance administrator, I want duplicate payments flagged so that I can
investigate possible double payments.

- **Given** two payments with the same supplier, amount, currency, compatible
  references and dates within the window,
  **when** I reconcile,
  **then** the later one is `duplicate_payment` and requires review.
- **Given** the same amount but different, present references,
  **then** they are not treated as duplicates.

### US-014 — Match payments by invoice reference (Must, Phase 1)

As a user, I want payments matched to invoices by reference so that results
reflect the actual accounting relationship, not just similar amounts.

- **Given** a payment quoting an invoice number,
  **when** exactly one unconsumed invoice matches and the supplier agrees,
  **then** the pair is evaluated and reported.
- **Given** multiple candidate invoices with the same reference and supplier,
  **then** the result is `ambiguous_match` and requires review.

### US-015 — Never guess without a reference (Must, Phase 1)

As a user, I want reference-less payments treated as uncertain so that the tool
never silently approves a payment it cannot prove.

- **Given** a payment with no invoice reference,
  **when** it is reconciled,
  **then** it is never `matched`.
- **Given** exactly one supplier/amount/currency/date candidate,
  **then** it is `ambiguous_match` with the candidate linked for review.
- **Given** no candidate,
  **then** it is `unmatched_payment`.

### US-016 — Explain discrepancies by type (Must, Phase 1)

As a user, I want to know which criterion failed so that I can fix the right
problem.

- **Given** a pair that differs only in currency,
  **then** the status is `currency_mismatch`.
- **Given** matching currency but different supplier,
  **then** the status is `supplier_mismatch`.
- **Given** matching currency and supplier but a variance above tolerance,
  **then** the status is `amount_discrepancy`.
- **Given** only the date outside the window,
  **then** the status is `date_discrepancy`.

## EP-04 — Review results

### US-017 — See a summary first (Must, Phase 3)

As a user, I want an overview of the run so that I can judge what needs
attention.

- **Given** a completed run,
  **when** the report opens,
  **then** I see totals, per-status counts, review count, matched amount and
  variance total.
- **Then** amounts are displayed exactly as provided by the API.

### US-018 — Inspect a result's evidence (Must, Phase 3)

As a reviewer, I want to see the criteria behind a result so that I can trust or
challenge it.

- **Given** any result,
  **when** I open it,
  **then** I see invoice and payment details, criteria values, explanation and
  review flag.
- **Given** a missing or unmatched record,
  **then** the single available side is shown without inventing the other.

### US-019 — Filter to review-required results (Should, Phase 3)

As a reviewer, I want to focus on items needing attention so that I can work
efficiently.

- **Given** a report with mixed statuses,
  **when** I enable the review filter,
  **then** only `review_required` results are shown.
- **Then** the total and filtered counts remain visible.

### US-020 — Understand ambiguous matches (Must, Phase 3)

As a reviewer, I want ambiguous matches explained so that I can decide manually.

- **Given** an ambiguous match,
  **then** the explanation states whether a reference or supplier/amount/date
  reasoning produced it and how many candidates exist.
- **Given** a unique candidate,
  **then** the candidate invoice is shown alongside the payment.

## EP-05 — History

### US-021 — See previous reconciliations (Must, Phase 3)

As a user, I want a list of past runs so that I can return to earlier work.

- **Given** at least one completed run,
  **when** I open history,
  **then** runs are listed newest first with time, configuration and summary.
- **Given** no runs,
  **then** an empty-state message explains how to create one.

### US-022 — Open a past report (Must, Phase 3)

As a user, I want to open a historical report so that I can re-check its
findings.

- **Given** a run in history,
  **when** I select it,
  **then** the full detail loads without re-running matching.
- **Given** an unknown or deleted run,
  **then** a not-found message is shown.

## EP-06 — Export

### US-023 — Export the report (Must, Phase 3)

As a user, I want to download the reconciliation as CSV so that I can keep or
share the evidence.

- **Given** a completed run,
  **when** I export,
  **then** I receive `reconciliation-{id}.csv` with the documented columns.
- **Then** statuses and amounts match the on-screen report.

### US-024 — Open the export safely (Must, Phase 2)

As a user, I want exported cells neutralised against spreadsheet formulas so
that opening the file cannot execute injected content.

- **Given** a reference or explanation beginning with `=`, `+`, `-`, `@`, tab
  or carriage return,
  **when** I export,
  **then** the cell is prefixed with `'`.
- **Then** normal text and numbers remain unchanged.

## EP-07 — Handle errors clearly

### US-025 — See row-level validation errors (Must, Phase 2)

As a user, I want precise import errors so that I can fix my CSV in one pass.

- **Given** several invalid rows,
  **when** the upload fails,
  **then** each error lists row, field and message.
- **Then** no rows from that file are persisted.

### US-026 — Recover from server or network errors (Should, Phase 3)

As a user, I want a retry path when something fails so that I do not lose work.

- **Given** a failed request,
  **then** the UI shows a human-readable message and a retry action.
- **Then** raw stack traces, SQL or internal paths are never shown.

### US-027 — Validate configuration before running (Should, Phase 3)

As a user, I want immediate feedback on invalid settings so that I do not wait
for a rejected run.

- **Given** a window outside 0–365 or a negative tolerance,
  **then** the UI prevents submission and explains the limit.
- **Given** a tolerance with more than two decimals,
  **then** it is rejected with the same message as the API.

## EP-08 — Security and operations

### US-028 — Restrict browser access (Must, Phase 2)

As an operator, I want CORS limited to known origins so that arbitrary sites
cannot call the API.

- **Given** an allowed origin,
  **then** browser requests succeed.
- **Given** any other origin,
  **then** the browser blocks the response.
- Production configuration never uses a wildcard origin.

### US-029 — Keep financial data out of logs (Must, Phase 2)

As an operator, I want logs free of financial data so that diagnostics do not
become a data leak.

- **Given** any request or error,
  **then** logs contain no supplier names, references, amounts or file
  contents.
- **Then** request IDs and status codes are sufficient for diagnosis.

### US-030 — Check service health (Must, Phase 4)

As an operator, I want a health endpoint so that the platform can detect a
failed service.

- **Given** a running API,
  **when** `/health` is called,
  **then** it returns `200` with status and version.
- **Given** a non-serving process,
  **then** the platform health check fails and reports it.

### US-031 — Deploy safely (Must, Phase 4)

As an operator, I want documented deployment, migration and rollback steps so
that releases are repeatable.

- **Given** the deployment guide,
  **then** a new environment can be configured end to end.
- **Given** a bad release,
  **then** the previous version can be redeployed without schema loss.

### US-032 — Understand the authenticated access model (Must, Phase 4)

As an operator, I want authentication and organization isolation documented so
that the demo is not mistaken for an unauthenticated or cross-tenant product.

- **Given** the application,
  **then** dashboard and business API routes require Clerk sign-in.
- **Then** financial data is scoped to the active organization and its members,
  with fixed roles enforced by the API.
- **Then** deployment guidance requires production Clerk configuration and
  prohibits real financial data in the public demo.

### US-033 — Import reviewed PDFs (Must, Phase 4)

As a finance user, I want to extract invoice or payment fields from a PDF,
correct uncertain values and confirm the import so that I can use supplier
documents that are not already CSV exports.

- **Given** a valid PDF, **then** preview returns editable rows and warnings
  without persisting an import.
- **Given** reviewed rows and the original PDF, **then** confirmation persists a
  PDF import with extraction metadata and organization scope.
- **Then** raw PDFs are not stored and invalid rows persist nothing.

## Epic summary

| Epic | Stories | Must | Should | Could |
| --- | --- | --- | --- | --- |
| EP-01 Upload | US-001 to US-005 | 3 | 1 | 1 |
| EP-02 Mapping | US-006 to US-008 | 1 | 2 | 0 |
| EP-03 Reconcile | US-009 to US-016 | 6 | 2 | 0 |
| EP-04 Review | US-017 to US-020 | 3 | 1 | 0 |
| EP-05 History | US-021 to US-022 | 2 | 0 | 0 |
| EP-06 Export | US-023 to US-024 | 2 | 0 | 0 |
| EP-07 Errors | US-025 to US-027 | 1 | 2 | 0 |
| EP-08 Security/ops | US-028 to US-033 | 6 | 0 | 0 |

Traceability to requirements and executable checks:
[requirements.md](requirements.md) ·
[test-cases.md](../testing/test-cases.md).
