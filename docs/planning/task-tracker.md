# Reconly — Task Tracker

| Field | Value |
| --- | --- |
| Status | Active — Phase 4 |
| Last updated | 2026-11-12 |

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
- [x] Strict typecheck, 46 frontend tests and production build.
- [x] Manual browser walkthrough of the critical workflow.

### Documentation and release engineering

- [x] PRD, requirements, user stories, architecture, data flow, database design.
- [x] ADR-0001 through ADR-0004.
- [x] Testing strategy and test cases.
- [x] Deployment guide, security policy, contributing guide, changelog.
- [x] README with architecture, quick start, configuration and limitations.
- [x] Sample data with expected findings and per-currency totals.
- [x] Docker images and Compose stack built and smoke-tested locally.

## Outstanding

- [ ] Add Playwright E2E spec for upload → map → reconcile → review → export.
- [ ] Run E2E in CI against the Compose stack.
- [ ] Deploy API/database to Railway and frontend to Vercel.
- [ ] Verify deployed CORS, `/health`, migrations and sample-data walkthrough.
- [ ] Create and restore a database backup in the hosting environment.
- [ ] Tag and publish `v0.1.0` after the deployment and E2E gates pass.

## Known issues / limitations

- No authentication or multi-tenancy; the MVP is a private single-user
  workspace. This is a documented deployment limitation, not a bug.
- No FX conversion. MYR, USD, EUR, INR and GBP are grouped separately; this is
  intentional financial correctness.
- Two decimal places are assumed for every currency; zero/three-decimal
  currencies need a future ADR.
- Automated browser E2E is not committed yet. The critical path was executed
  manually through the real API and recorded in the progress log.
- Railway/Vercel deployment is documented but not executed because it needs
  account credentials and project creation outside the repository.
- The API has no human-review persistence endpoint; review flags are read-only
  in the MVP.

## Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Solo bandwidth | Medium | Keep Must scope; defer E2E/deployment to the next session |
| Free-tier cold starts / limits | Low | Warm before demos; document upgrade path |
| Users expect fuzzy/FX matching | Medium | Explicit deterministic UI copy and ADR boundaries |
| Large-file matching cost | Medium | 10,000-row cap; reference indexing; measure in hardening |
| Scope creep toward auth/ERP/AI | High | ADR required for any expansion |

## Next session

1. Add Playwright E2E and wire it into CI with Docker Compose.
2. Deploy to Railway and Vercel using the deployment guide.
3. Run the deployed smoke test with sample data.
4. Tag `v0.1.0`.
