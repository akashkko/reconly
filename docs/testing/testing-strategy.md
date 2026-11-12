# Reconly — Testing Strategy

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 |
| Last updated | 2026-11-12 |
| Related | [Test cases](test-cases.md) · [Architecture](../architecture/architecture.md) · [ADR-0002](../decisions/ADR-0002-reconciliation-engine.md) · [Requirements](../product/requirements.md) |

## 1. Purpose and principles

Testing exists to protect three properties: **matching correctness**,
**financial precision** and **explainability**. A reconciliation product that
reports a confident wrong answer is worse than one that reports nothing.

Principles:

1. **TDD for behaviour changes.** Write a failing test, observe the failure, then
   implement the smallest change. No test is adjusted to fit an implementation
   after the fact.
2. **Evidence over assertion.** A test is only "passing" when it was executed and
   the output checked. Never claim results that were not run.
3. **Test behaviour, not internals.** Public functions and HTTP contracts are
   the primary seams. Private helpers are tested through their callers unless a
   pure function is worth isolating.
4. **Determinism is testable.** No sleeps, randomness or wall-clock dependence
   in tests; property tests assert stable boundaries.
5. **No weakened tests.** Do not delete or relax a test to make a change pass.
   Fix the defect or change the requirement with an ADR.
6. **No real financial data.** All fixtures are fictional and synthetic.

## 2. Current baseline

The `reconciliation-core` crate is implemented and has **49 passing tests**:

| Area | Count | Location |
| --- | --- | --- |
| Engine behaviour tests | 22 | `crates/reconciliation-core/tests/engine_tests.rs` |
| Engine property tests (`proptest`) | 2 | `crates/reconciliation-core/tests/engine_tests.rs` |
| CSV import integration tests | 19 | `crates/reconciliation-core/tests/csv_tests.rs` |
| Unit tests (normalisation + parser helpers) | 6 | `src/normalize.rs`, `src/csv_import.rs` |

API (21 integration), frontend (67 unit/component) and Playwright E2E suites are implemented and run in CI. Phase 3 integration coverage includes search, record detail, exception notes/status history, duplicate imports, templates, periods, all report formats and run comparisons. The browser suite also verifies the EN/BM switch, light/dark/system theme modes, and chart visibility at 1440×900 and 1920×1080.
This document defines the target stratification and gates.

## 3. Test pyramid

```text
                 ┌───────────────────────────┐
                 │ E2E / smoke (Playwright)  │  few, critical path only
                 ├───────────────────────────┤
                 │ API integration (SQLx)    │  upload, reconcile, history, export
                 ├───────────────────────────┤
                 │ Frontend component/unit   │  formatting, mapping, flows
                 ├───────────────────────────┤
                 │ Rust unit + property      │  engine, normalisation, parser
                 └───────────────────────────┘
```

| Level | Scope | Tools | Runs |
| --- | --- | --- | --- |
| Rust unit | Pure functions, validation branches, normalisation | `cargo test` | Every change |
| Rust property | Invariants over generated inputs | `proptest` | Every change |
| API integration | Axum handlers against real PostgreSQL | `sqlx::test`, `reqwest`/`tower::ServiceExt` | Every change |
| Frontend unit/component | Money formatting, API mapping, upload/review components | Vitest + Testing Library | Every change |
| E2E | Upload both files, reconcile, review, export | Playwright against Docker Compose | CI and pre-release |

## 4. Rust core testing

### 4.1 Unit tests

- Every normalisation rule: reference case/whitespace/`#`, supplier suffixes,
  `&`, currency validation, whitespace collapsing.
- Parser helpers: header normalisation, amount cleaning, date format order.
- Every configuration validation branch (window bounds, negative tolerance,
  three-decimal tolerance).

### 4.2 Behaviour tests

One focused test per status and per decision step, using explicit fixtures:

- matched, each discrepancy, duplicate invoice, duplicate payment,
  missing, unmatched, ambiguous (with/without reference).
- Supplier disambiguation for reference matching.
- Consumption semantics: a second payment cannot reuse an invoice; a duplicate
  invoice cannot be consumed.
- Ordering: duplicate invoices, then payment order, then missing invoices.

### 4.3 Property tests

Invariants suitable for `proptest`:

| Invariant | Rationale |
| --- | --- |
| No payment without an invoice reference is ever `matched` | Core safety guarantee |
| A result is `matched` only if reference, supplier, currency, amount and date all pass | No amount-only matching |
| Date window boundary is inclusive and deterministic (`difference == window` passes, `window + 1` fails) | Off-by-one protection |
| Every result has an explanation and criteria | Explainability cannot be skipped |
| Status counts sum to the number of results | Summary cannot silently drift |
| Repeated runs on the same input produce equal reports | Determinism |
| Decimal arithmetic is exact (no float artefacts in variance) | Precision |

Property tests must bound input sizes to keep runtime reasonable (for example,
≤ 20 invoices and ≤ 20 payments per case).

### 4.4 What core tests must not do

- Call HTTP, SQLx or the filesystem.
- Depend on the current date or time zone.
- Rely on hash-map iteration order for result ordering.

## 5. API integration testing

### 5.1 Database strategy with `sqlx::test`

- Use `#[sqlx::test(migrations = "migrations")]` so each test receives a fresh,
  isolated database created from the real migrations and dropped afterwards.
- `DATABASE_URL` must point at a PostgreSQL role allowed to create databases
  (local Docker or the CI service container).
- No test shares rows with another test; ordering assumptions come from the
  test's own fixtures.
- Seed helpers create import batches and rows through the same code paths the
  API uses, except where a test deliberately inserts raw rows to probe
  constraints.
- Compile-time query checking uses a configured database; CI may use SQLx
  offline metadata (`.sqlx/`) when present. Metadata is regenerated whenever
  queries change.

### 5.2 Coverage areas

- Multipart parsing: missing `kind`, missing `file`, wrong media type, oversize
  file, too many rows.
- Column mapping success/failure, conflicts, unknown headers.
- Date format explicit and automatic.
- Row validation response shape (`error.details.errors[]` with row/field/message)
  and **no persistence** on failure.
- Atomic import persistence: inject a failure and assert no batch/rows remain.
- Reconciliation: both import kinds required, unknown ID → 404, invalid config →
  422, full report shape and ordering.
- History: newest-first listing, detail by ID, not-found.
- Export: content type, filename, exact header row, escaping, empty sides.
- Health: status/version.
- Error envelope: codes and absence of SQL/paths/stack traces.

Use unique IDs and assertions on structure rather than brittle full-JSON string
comparison; assert monetary fields as strings.

## 6. Frontend testing

- **Money formatting:** string preserved, two-decimal display, no numeric
  coercion, large values unaffected.
- **API client:** request construction, multipart assembly, error envelope
  decoding, TypeScript-strict typing.
- **Upload workflow:** file selection, kind handling, mapping/date controls,
  success and row-error rendering, reconcile disabled until both imports
  succeed.
- **Report view:** summary values, status badges, review filter, criteria
  display, missing-side rendering.
- **History:** list ordering, selection, empty state, not-found handling.
- **Accessibility:** controls labelled, keyboard operation of the core path,
  errors associated with inputs, status not conveyed by colour alone.
- Mock the API client at its boundary (or use request interception); do not
  duplicate matching logic in tests.

## 7. End-to-end testing

A small Playwright suite covers the critical path against a running stack
(Docker Compose PostgreSQL + API + built web app):

1. Upload sample invoices and payments.
2. Run a reconciliation with defaults.
3. Assert summary counts and at least one matched and one review-required
   result.
4. Export and verify the downloaded CSV filename and header.
5. Open history and reload the same report.

E2E tests are few and stable; they assert user-visible outcomes, not pixel
layout. Run them in CI where infrastructure permits, and before each release.

## 8. Fixtures and test data

- `sample-data/` is the designated location for fictional CSVs that exercise
  matched, discrepancy, duplicate, missing and unmatched outcomes.
- Rust builders construct records with explicit values; avoid shared mutable
  fixtures.
- API fixtures use deterministic UUIDs where tests need stable references, or
  capture returned IDs.
- Include edge values: 0-day window, 365-day window, 0.00 tolerance, 2-decimal
  tolerance, boundary amounts, leap-day dates, unpadded currency input.
- Never copy production data into fixtures, logs or bug reports.

## 9. CI gates

The pipeline must fail on any of the following:

| Gate | Command / check |
| --- | --- |
| Rust formatting | `cargo fmt --all -- --check` |
| Rust linting | `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust tests | `cargo test --workspace` (includes core unit, property and API integration once present) |
| SQLx metadata | `cargo sqlx prepare --check` when offline metadata is adopted |
| Frontend install | `npm ci` (lockfile committed) |
| TypeScript | `npm run typecheck` |
| Frontend tests | `npm test -- --run` |
| Frontend build | `npm run build` |
| E2E | Playwright critical path |
| Containers | Docker build for the API image |

CI uses a PostgreSQL 16 service container with migrations applied. Required
checks block merge to `main`. CI logs must not print financial fixture values
beyond what is necessary to diagnose a failure.

## 10. Coverage expectations

Coverage is a guide, not a target to game.

| Area | Expectation |
| --- | --- |
| `engine.rs` | Every status and every decision branch exercised; ≥ 90% line coverage target |
| `normalize.rs`, `csv_import.rs` | Every rule and error branch; ≥ 90% line coverage target |
| API services/handlers | Every endpoint, success and documented error path; ≥ 80% target |
| Web critical components | Behavioural coverage of upload, report, history and export flows |
| Export/escaping | 100% of escape-prefix cases |

A drop in coverage on changed lines requires justification in the PR. Missing
branches in the decision order are treated as defects regardless of the
percentage.

## 11. Security and abuse cases

| Case | Expected |
| --- | --- |
| Oversize upload | `payload_too_large`, nothing persisted |
| Wrong media type/extension | `unsupported_media_type` |
| Malformed multipart | `invalid_request` |
| Oversized row count | Rejected; no partial import |
| SQL metacharacters in mapping/header names | Treated as data; no SQL execution |
| Formula prefixes in exported cells | Escaped with `'` |
| Error responses | No SQL, filesystem path, secret or stack trace |
| Logs | No supplier names, references, amounts or file contents |
| CORS from unlisted origin | Browser request blocked |
| Unknown import/reconciliation ID | `not_found`, no internal detail |

## 12. Definition of done for a change

A change is done only when:

- [ ] A failing test was written first for behaviour changes.
- [ ] New and existing tests pass locally with output checked.
- [ ] `cargo fmt --all -- --check` and Clippy (`-D warnings`) pass.
- [ ] Frontend typecheck/build/tests pass when web code changed.
- [ ] API integration tests cover new endpoints or error paths.
- [ ] Decision-order, precision or contract changes have an ADR and updated
      docs.
- [ ] No secrets or real financial data appear in code, fixtures or logs.
- [ ] No test was weakened or removed to obtain a pass.

## 13. Anti-patterns

- Testing private engine steps by copying their logic into the test.
- Asserting on hash-map ordering.
- Using `sleep` to wait for async work instead of deterministic awaits.
- Sharing database state across API tests.
- Snapshot-testing entire JSON payloads where field-level assertions are clearer.
- Treating coverage percentage as proof of correctness.
- Reporting test success without execution evidence.
