# Reconly — Task Tracker

| Field | Value |
| --- | --- |
| Status | Active — Phase 4 |
| Last updated | 2026-11-18 |

## Completed

### Foundations

- [x] Verified private GitHub repository `akashkko/reconly`; owner is a personal
      `User`, not an organisation.
- [x] Initialised the monorepo, Cargo workspace, migrations, sample data and
      governance documents.
- [x] Established the design system, API contract and ADRs.
- [x] Added Dockerfile, Compose stack, nginx proxy and GitHub Actions CI.

### Reconciliation engine

- [x] Financial models with `rust_decimal`, `chrono` dates and explainable
      statuses/criteria.
- [x] CSV parsing with canonical/custom column mapping, date formats,
      normalisation, row errors, 10,000-row limit.
- [x] Duplicate invoice/payment detection.
- [x] Reference-first matching with supplier disambiguation.
- [x] Amount/date/currency/supplier discrepancy classification.
- [x] Reference-less payment safety and ambiguous-match review.
- [x] Missing/unmatched payment reporting and per-currency summary.
- [x] Unit, integration and property tests.

### API and database

- [x] Axum service, configuration, error envelope, CORS, tracing.
- [x] Multipart imports with MIME/extension/size/row restrictions.
- [x] Atomic persistence and row-level validation responses.
- [x] Reconciliation creation, persistence and history/detail APIs.
- [x] CSV export with formula-injection escaping.
- [x] Utoipa OpenAPI and Swagger UI.
- [x] PostgreSQL integration tests with `sqlx::test`.

### Frontend

- [x] React/Vite/TypeScript/Tailwind dashboard with a restrained fintech design.
- [x] Overview, upload/mapping, settings, results, detail and history flows.
- [x] Filters, search, review-only toggle, expandable evidence and export.
- [x] MYR-first multi-currency display with exact decimal string formatting.
- [x] Loading, empty, error and success states.
- [x] Responsive desktop/tablet/mobile layouts.
- [x] Strict typecheck, frontend tests and production build.
- [x] Manual and automated browser walkthrough of the critical workflow.
- [x] Home analytics with real backend aggregates, date/currency filters,
      currency-isolated charts and findings drill-down.
- [x] Official Reconly logo in the sidebar, mobile header and favicon; Overview
      tab renamed Home.

### Documentation and release engineering

- [x] PRD, requirements, user stories, architecture, data flow, database design.
- [x] ADR-0001 through ADR-0004.
- [x] Testing strategy and test cases.
- [x] Deployment guide, security policy, contributing guide, changelog.
- [x] README with architecture, quick start, configuration and limitations.
- [x] Sample data with expected findings and per-currency totals.
- [x] Docker images and Compose stack built and smoke-tested locally.
- [x] Multi-origin CORS contract, `/ready`, graceful shutdown and container
      healthchecks.
- [x] Manual browser smoke coverage for upload → mapping → reconcile → review →
      currency filter → findings drill-down → export.
- [x] PostgreSQL backup/restore scripts and a row-count-verified local restore
      drill.

### Phase 3 workflow enhancements

- [x] Global search across invoices, payments, reconciliations, exceptions and
      suppliers with advanced filters and record detail.
- [x] Persistent header search with debounce, suggestions and recent searches.
- [x] Exception inbox with status, type, currency, supplier, date and text
      filters; detail page with notes, resolution and audit history.
- [x] Exception status transition rules, conflict handling and backfill from
      existing non-matched results.
- [x] Import history, SHA-256 duplicate detection, explicit force-import
      override and reusable import templates.
- [x] Reconciliation period labels/date ranges, history filters, and
      currency-isolated period comparisons.
- [x] CSV, XLSX and PDF reports for summaries, matched/unmatched records,
      discrepancies, duplicates and exceptions.
- [x] Migration `0003`, OpenAPI annotations and PostgreSQL integration coverage
      for search, exceptions, templates, duplicates, reports and comparisons.
- [x] Responsive Phase 3 navigation, loading/empty/error states, and manual
      browser workflow checks.
- [x] iOS-style EN/BM language switch with complete static UI translations,
      persisted preference and locale-aware labels/dates.
- [x] Persisted light/dark/system theme with exact dark neutrals
      (`#000000` sidebar, `#141414` page/header, `#2b2b2b` search) and the
      same `#08149c` brand blue for primary actions in both themes.
- [x] Home layout compacted so all four analytics cards fit at 1440×900 and
      1920×1080 at 100% zoom; dashboard CTA uses a plus icon and the duplicate
      header CTA was removed.

## Outstanding

- [x] Deploy API/database to Render/Neon and frontend to Vercel with Clerk authentication.
- [ ] Verify deployed CORS, `/ready`, analytics, migrations and sample walkthrough.
- [ ] Create and restore a database backup in the hosting environment.
- [ ] Tag and publish `v0.1.0` after the deployment and hosted-backup gates pass.

## Known issues / limitations

- Authentication and organization multi-tenancy are implemented with Clerk,
  local memberships and fixed application roles.
- No FX conversion. MYR, USD, EUR, INR and GBP are grouped separately; this is
  intentional financial correctness.
- Two decimal places are assumed for every currency; zero/three-decimal
  currencies need a future ADR.
- Browser coverage is manual; real Clerk browser verification should be
  completed with the configured Clerk application. Automated Playwright E2E was
  removed because it duplicated API/frontend coverage and was unstable in CI.
- Render/Neon/Vercel are deployed. Vercel currently uses a Clerk development
  instance for the portfolio demo.
- Exception notes/history now record the authenticated Clerk actor and are
  organization-scoped.
- The reconciliation handler runs CPU work on a blocking task, but there is no
  per-client rate limiting; public exposure still requires an edge access layer.

## Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Solo bandwidth | Medium | Keep Must scope; defer deployment work to the next session |
| Free-tier cold starts / limits | Low | Warm before demos; document upgrade path |
| Users expect fuzzy/FX matching | Medium | Explicit deterministic UI copy and ADR boundaries |
| Large-file matching cost | Medium | 10,000-row cap; reference indexing; measure in hardening |
| Scope creep toward auth/ERP/AI | High | ADR required for any expansion |

## Next session

1. Keep Render/Neon/Vercel deployed with Clerk and verify the production Clerk
   instance before real data.
2. Run the deployed manual browser smoke test with synthetic data.
3. Run the hosted PostgreSQL restore drill.
4. Tag `v0.1.0`.
