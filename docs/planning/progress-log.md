# Reconly — Progress Log

Newest entries first. Each entry records what changed, verification evidence and
follow-ups.

## 2026-11-12 - Home preferences and appearance

### Changed

- Replaced the header New run CTA with an iOS-style EN/BM switch and a
  light/dark/system theme menu; both preferences persist locally.
- Added complete Bahasa Melayu static UI copy and locale-aware labels while
  keeping imported data and backend explanations unchanged.
- Added a dark theme palette with `#000000` sidebar, `#141414` page/header,
  `#2b2b2b` search field and the same `#08149c` brand blue/white primary
  actions in both themes.
- Added a pure-black sidebar wordmark in light mode and a near-black main
  foreground, removed the duplicate Home header CTA, switched the dashboard CTA
  to a plus icon, and compacted the analytics layout to fit four cards at
  1440×900 and 1920×1080.

### Verification

- 67 frontend unit/component tests, typecheck and production build pass.
- Playwright verifies the language switch, three theme modes and chart-fit
  bounds at both desktop viewports.

## 2026-11-12 - Phase 3 workflow enhancements

### Changed

- Added migration `0003_phase3_workflows.sql`: import history/hash metadata,
  reconciliation periods, reusable import templates, exception notes/history
  and trigram search indexes, including backfill of existing findings.
- Added global search and record detail APIs, exception inbox/detail/workflow,
  import history/duplicate detection/templates, CSV/XLSX/PDF reports, and
  currency-isolated period comparison.
- Added persistent header search, search filters, exception investigation UI,
  imports/templates UI, reports UI, history filters and comparison pages.
- Extended the Playwright flow to cover imports, duplicate override, templates,
  exceptions, reports, comparison and the existing reconciliation journey.
- Updated API contract, database design, testing strategy, task tracker and
  progress documentation.

### Verification

- `cargo test --workspace`: 71 tests pass (49 core/unit + 21 API integration +
  1 exception workflow unit); API tests include search, record detail,
  exceptions, templates, duplicate detection, periods, reports and comparison.
- `npm run typecheck`, 56 frontend tests and production build pass.
- Playwright E2E passes against the rebuilt Compose stack.
- Migration applied to the local PostgreSQL volume; CSV, XLSX and PDF report
  downloads verified against real persisted data.

## 2026-11-12 — Phase 2 hardening, Home analytics and release readiness

### Audit and correctness

- Created `docs/audits/phase-2-audit.md` from five independent read-only audits
  and verified the Critical/High findings against the code.
- Fixed strict amount parsing (`1,50` and malformed grouping are rejected),
  `NUMERIC(18,2)` magnitude caps, NUL text rejection, checked decimal
  aggregation and duplicate/optional mapping conflicts.
- Changed matching so exact-reference/exact-supplier payments are prioritised;
  ambiguous/mismatched outcomes no longer block a later definitive match, and
  unmatched explanations state the actual consumption reason.
- Pre-normalised suppliers and indexed invoices by supplier/currency for
  reference-less matching; moved reconciliation CPU work to a blocking task.
- Added currency allow-list enforcement and duplicate-header validation.

### Product and UI

- Added the official Reconly logo to the sidebar, mobile header and favicon;
  renamed the Overview tab to Home while retaining the overview.
- Reworked the sidebar into a light rail with blue active states, Home /
  Reconciliation / Findings navigation and a prominent bottom promotional
  card with gradient artwork. Replaced the green accent with #08149c and
  removed the header's workspace label.
- Added a time-based Good morning / afternoon / evening greeting and the
  requested descriptive copy; refreshed the documented screenshots.
- Added the Home analytics bento: matched value trend, matched vs exception
  activity, exception treemap, monthly performance, date-range and currency
  filters, sparse data and limited-history states.
- Added `/api/v1/analytics` and `/api/v1/findings`, migration `0002` for
  result-level currency isolation, and a Findings page for chart click-throughs.
- Added multi-origin `CORS_ALLOWED_ORIGINS`, `/ready`, graceful shutdown,
  container healthchecks, non-root nginx runtime, loopback-only Compose DB port
  and a tested backup/restore drill script.
- Fixed stale upload responses and cross-currency variance display.

### Verification (actual)

- `cargo test --workspace`: **65 passed** (49 core, 16 API).
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo fmt --all -- --check`: passed.
- `npm run typecheck`: passed.
- `npm run test:run`: **53 passed** across 9 files.
- `npm run test:e2e`: **1 passed** against the Compose stack.
- `npm run build`: passed.
- `docker compose up -d --build`: API and web healthy; API runs as UID 10001,
  nginx as UID 101.
- `scripts/restore-drill.sh`: import/invoice/payment/reconciliation/result row
  counts matched after restore (16/104/104/3/47 at the last run).
- Browser checks: Home analytics, currency filters, findings drill-down,
  detail review and export; 0 console errors.

### Remaining

- Hosted Railway/Vercel deployment behind an authenticating edge layer.
- Hosted backup restore and v0.1.0 tag.
- Remaining low-priority audit items are recorded in the audit report.

## 2026-11-12 — Phase 4 hardening and UI/UX pass

### Changed

- Added PostgreSQL-backed API with imports, reconciliation, history, detail and
  CSV export; OpenAPI/Swagger enabled.
- Added Dockerfile, nginx frontend image, Compose stack and CI workflow.
- Completed a full UI/UX pass: light editorial fintech layout, restrained
  deep blue accent (#08149c), Inter/IBM Plex Mono typography, tabular financial values,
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
