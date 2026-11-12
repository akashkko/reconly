# Reconly — Progress Log

Newest entries first. Each entry records what changed, verification evidence and
follow-ups.

## 2026-11-12 — Phase 4 hardening and UI/UX pass

### Changed

- Added PostgreSQL-backed API with imports, reconciliation, history, detail and
  CSV export; OpenAPI/Swagger enabled.
- Added Dockerfile, nginx frontend image, Compose stack and CI workflow.
- Completed a full UI/UX pass: light editorial fintech layout, restrained
  evergreen accent, Inter/IBM Plex Mono typography, tabular financial values,
  cohesive 8px radii, information-dense tables and responsive mobile cards.
- Removed decorative badges, icon boxes, duplicate CTAs and status pills.
- Reworked the upload workflow with readiness-aware actions, inline mapping
  summaries and a compact run summary.
- Reworked result review with expandable evidence, criteria grid and record
  inspection.
- Replaced GBP-only summary totals with `matched_by_currency` and
  `variance_by_currency`; MYR is the default and first display currency.
- Added exact decimal-string formatting in the frontend so display never relies
  on floating point.
- Added a flag-based currency selector to the Matched value card. MYR is the
  default; choosing USD, EUR, INR or GBP replaces the card value with only that
  currency's matched total (or a clear empty state). No conversion is applied.
- Updated sample data to a MYR-first multi-currency dataset covering every
  finding.
- Added a top-level error boundary and final README/screenshot assets.

### Verification

- `cargo test -p reconciliation-core`: **33 passed** (18 engine incl. property
  tests, 9 CSV integration, 6 unit).
- `cargo test -p reconly-api`: **9 passed** against PostgreSQL 16.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `npm --prefix apps/web run typecheck`: passed.
- `npm --prefix apps/web run test:run`: **46 passed** across 6 files.
- `npm --prefix apps/web run build`: passed.
- `docker compose build`: both `reconly-api` and `reconly-web` images built.
- `docker compose up -d`: db healthy, API and web running; `/health` returned
  `{"status":"ok","version":"0.1.0"}`; Swagger UI returned 200.
- Containerised smoke test through nginx (`localhost:3000`): 13 invoices and 13
  payments uploaded; reconciliation created; CSV export returned
  `text/csv; charset=utf-8`.
- Real-stack sample reconciliation: 7 matched, amount/date/supplier
  discrepancies, duplicate invoice/payment, missing, unmatched and ambiguous
  findings; matched totals MYR 8,490.50, USD 1,250.00, EUR 1,800.00,
  INR 45,000.00, GBP 760.00; variance MYR 25.00.
- Manual browser verification at 1440 px and 390 px: overview, detail,
  mapping, settings, run and expanded criteria all render and operate.
- Browser console on containerised overview and detail: 0 errors/warnings.

### Follow-ups

- Playwright E2E in CI.
- Railway/Vercel deployment and backup restore.
- Tag v0.1.0 after those gates.

## 2026-11-12 — Phase 3 frontend and design polish

### Changed

- Created the React/TypeScript/Vite/Tailwind dashboard: overview, upload and
  mapping, reconciliation settings, detail review, history and export.
- Added typed API client, CSV header parsing/auto-mapping, formatting helpers,
  UI primitives and tests.
- Completed a design audit and replaced the generic dashboard treatment with a
  product-first information layout.

### Verification

- Typecheck, component tests and production build pass.
- Full workflow exercised against the real API with sample data.
- Responsive review at 1440 px and 390 px.

## 2026-11-12 — Phase 2 API and database

### Changed

- Added Axum service, config, error envelope, CORS, tracing and health.
- Added multipart imports with MIME/extension/size/row checks, atomic
  persistence and row-level validation.
- Added reconciliation persistence, history, detail, export and OpenAPI.
- Added SQLx migrations and PostgreSQL integration tests.

### Verification

- `cargo test -p reconly-api`: 9 integration tests pass.
- Invalid uploads persist nothing; export escaping verified.

## 2026-11-12 — Phase 1 reconciliation engine

### Changed

- Implemented models, normalisation, CSV import, duplicate detection,
  reference-first matching, discrepancy classification, ambiguous handling,
  missing/unmatched reporting and per-currency summary.
- Added unit, integration and property tests, including decimal exactness and
  reference-less safety invariants.
- Added MYR-first sample data with expected results.

### Verification

- Core test suite passes; Clippy and rustfmt clean.
- Engine is independent of HTTP and PostgreSQL.

## 2026-11-12 — Phase 0 foundations

### Changed

- Verified the private repository belongs to the personal GitHub account
  `akashkko` (owner type `User`).
- Initialised the monorepo, Cargo workspace, migrations, docs and agent
  governance.
- Established the architecture, API contract, ADRs, testing strategy and
  roadmap.
- Added Docker/Compose/CI foundations.

### Verification

- Repository `akashkko/reconly` is private and owned by a personal account.
- Workspace builds; documentation structure complete.
