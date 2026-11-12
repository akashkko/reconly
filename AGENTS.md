# AGENTS.md — Reconly Engineering Guide

This file is the operating manual for every AI coding agent working in this
repository. Read it before changing code. `CLAUDE.md` defers to this document.

## 1. Project Overview

Reconly is a lightweight financial reconciliation platform for small and
medium-sized businesses. Users upload supplier invoice and payment CSV files;
a deterministic Rust engine matches records and reports duplicates, missing
payments, unmatched payments, amount/date/supplier/currency discrepancies and
ambiguous matches. A React dashboard supports upload, column mapping, review,
history and CSV export.

This is a CSV reconciliation MVP, **not** an accounting, ERP, banking or
payment product.

## 2. Repository Layout

```text
apps/api/                     Axum REST API and application services
apps/web/                     React + TypeScript dashboard
crates/reconciliation-core/   Pure, deterministic business logic
migrations/                   PostgreSQL schema (SQLx)
sample-data/                  Demo CSV files
tests/                        Cross-component and end-to-end tests
docs/                         Product, architecture, decisions, planning, testing
.github/workflows/            CI
```

Dependency direction:

```text
apps/web -> HTTP -> apps/api -> reconciliation-core
apps/api -> PostgreSQL
reconciliation-core -> no HTTP, no database, no filesystem, no frontend code
```

Never add database or HTTP dependencies to `reconciliation-core`.

## 3. Architecture Conventions

- `reconciliation-core` owns models, CSV parsing/normalisation, matching rules,
  discrepancy classification and report generation.
- `apps/api` owns transport concerns: multipart uploads, validation feedback,
  persistence, history, exports and OpenAPI.
- `apps/web` owns presentation and user workflow. It must not reimplement
  matching rules.
- Every reconciliation result must remain explainable: status, criteria,
  explanation and `review_required`.
- Home analytics are read-only aggregates over persisted results. Every
  analytics query filters by the selected currency; never combine currencies or
  invent zero-filled trends/percentages. Chart click-throughs use
  `/api/v1/findings`.
- Matching is deterministic. Do not introduce randomness, time-dependent
  behaviour, LLM calls or heuristic scoring in the MVP.
- Never auto-match a payment without an invoice reference. A unique
  supplier/amount/date candidate is `ambiguous_match` and requires review.
- Every financial value uses `rust_decimal::Decimal`. Floating point is
  forbidden for money, including in tests and TypeScript. The API serialises
  decimals as strings. The frontend may parse decimals only for display and
  must format them exactly from strings.
- Currencies are exact ISO codes. MYR is the default display currency; MYR,
  USD, EUR, INR and GBP are accepted. Amounts are grouped per currency and are
  never converted or summed across currencies in the MVP. The report's Matched
  value card uses a flag selector to show one currency at a time; this filters
  the display and never applies an exchange rate.

## 4. Coding Standards

### Rust

- Edition 2021, idiomatic Rust, meaningful error types.
- No `unwrap()`/`expect()` in production code. Tests and examples may use them.
- No `unsafe` unless documented and unavoidable.
- Avoid unnecessary `.clone()`, `Arc<Mutex<_>>` and speculative abstractions.
- Keep business logic in small, testable functions.
- Use `thiserror` for library errors and map them to HTTP errors at the API
  boundary. Do not leak SQL, filesystem paths or secrets in responses.
- Run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`.
- Use parameterised SQLx queries. Never format SQL with user input.
- New migrations are append-only; never edit an applied migration.

### TypeScript / React

- Strict TypeScript (`strict`, `noUncheckedIndexedAccess`, no implicit `any`).
- Functional components and small, focused modules.
- Shared UI primitives live in `apps/web/src/components/ui/`.
- Use the existing API client; do not call `fetch` from components.
- Amounts remain strings in transport and are formatted for display only.
- Run `npm run typecheck`, `npm run build` and `npm test -- --run`.

## 5. Testing Requirements

- TDD applies to behaviour changes: write a failing test, watch it fail, then
  implement the smallest change.
- `reconciliation-core`: unit tests plus property tests for matching
  invariants and decimal exactness.
- `apps/api`: integration tests against PostgreSQL for upload validation,
  reconciliation, history and export.
- `apps/web`: component/unit tests for money formatting, API mapping and the
  upload workflow; committed Playwright E2E for upload → mapping → reconcile →
  currency filtering → review → findings drill-down → export.
- A phase is not complete while critical tests fail.
- Never claim a test passed unless it was executed and the output was checked.
- Do not weaken or delete tests to make a change pass.

## 6. Security Requirements

- Never commit `.env` files, tokens, credentials or production data.
- Uploads: enforce CSV content type/extension, maximum 10 MB and 10,000 rows.
- Do not log supplier names, invoice references, amounts or file contents.
- Escape spreadsheet formulas in CSV exports (cells beginning with `=`, `+`,
  `-`, `@`, tab or carriage return are prefixed with `'`).
- Validate all external input at the API boundary; do not trust the frontend.
- The MVP is single-user and has no authentication. Do not expose it as a
  multi-tenant service. Document this limitation in security reviews.
- Keep CORS restricted to the validated `CORS_ALLOWED_ORIGINS` allow-list; never
  accept `*`.
- Use parameterised database queries and least-privilege runtime configuration.

## 7. Documentation Maintenance

Update these whenever behaviour, scope or architecture changes:

- `docs/planning/progress-log.md` — what changed and test evidence.
- `docs/planning/task-tracker.md` — completed/outstanding tasks and blockers.
- `docs/planning/implementation-plan.md` — current phase plan.
- `docs/planning/roadmap.md` — phase status.
- ADRs — never silently rewrite an accepted decision; add a new ADR that
  supersedes it.
- `CHANGELOG.md` — user-visible changes.

## 8. Git Workflow

- Work on a focused branch; keep `main` releasable.
- Commits are small and meaningful. Use conventional prefixes:
  `feat:`, `fix:`, `test:`, `docs:`, `chore:`, `refactor:`.
- Do not commit generated artefacts (`target/`, `node_modules/`, `dist/`).
- Do not force-push shared branches.
- CI must pass formatting, Clippy, Rust tests, frontend typecheck/build/tests
  and Docker builds before merge.

## 9. Dependency and Scope Rules

Do not add, without an accepted ADR:

- Microservices, Kubernetes, queues or distributed processing.
- Authentication, multi-tenancy, roles or organisation accounts.
- Bank APIs, OCR, payment execution or accounting integrations.
- LLM/AI features in the MVP. ADR-0004 defines the future, non-authoritative
  AI boundary.
- Heavy UI frameworks or state libraries when local state and the existing
  components suffice.

Prefer the standard library and the stack already in use. Every new dependency
must solve a concrete MVP problem and be justified in the PR/commit.

## 10. Local Commands (Windows)

The development machine uses a GNU Rust toolchain and WinLibs MinGW. Prepend
the linker directory to `PATH` in a new shell:

```powershell
$env:Path = "C:\Users\Legion\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:USERPROFILE\.cargo\bin;" + $env:Path
```

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p reconly-api
npm --prefix apps/web install
npm --prefix apps/web run typecheck
npm --prefix apps/web test -- --run
npm --prefix apps/web run test:e2e
npm --prefix apps/web run build
bash scripts/restore-drill.sh
```

PostgreSQL for local API work:

```powershell
docker compose up -d db
$env:DATABASE_URL = "postgres://reconly:reconly@localhost:5433/reconly"
cargo run -p reconly-api
```

## 11. Agent Boundaries

- One agent owns one directory at a time. Do not edit another agent's files
  concurrently.
- The orchestrator owns cross-cutting changes, migrations, CI, Docker and final
  integration.
- Agents must report files changed, commands run, actual test output and known
  limitations. Do not claim success without evidence.
- Stop and ask the human for security, ownership, destructive or major scope
  decisions. Routine implementation decisions are delegated.
