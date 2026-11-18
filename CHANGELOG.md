# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
semantic versioning.

## [Unreleased]

### Added

- Clerk authentication, organization onboarding, invitations, five fixed
  application roles, ownership transfer and organization-scoped audit events.
- Organization-scoped financial data with composite tenant constraints and
  cross-tenant `404` isolation.
- Durable Clerk webhook processing, membership reconciliation and owner
  recovery safeguards.
- Render API, Neon PostgreSQL and Vercel frontend deployment support.
- Vercel SPA fallback for Clerk sign-in subpaths.
- Monthly matched and unmatched monetary values on the Home analytics card.
- New reconciliation auto-detects CSV/PDF per side, supports bulk Import all/duplicates, removes attached files, and warns before leaving with unsaved imports.
- Reviewed PDF invoice/payment import with Poppler text extraction and
  self-hosted Tesseract OCR fallback, preview/confirm endpoints and migration
  0005 source metadata in both Imports and New reconciliation.

### Security

- Local Clerk JWT verification, fixed-role authorization, tenant isolation,
  append-only audit logging and authenticated exception attribution.
- Legal and privacy notices updated for Clerk sessions, account data,
  organization scoping, PDF temporary-file/OCR processing and the
  development-instance limitation.

### Changed

- Documentation, requirements, roadmap and legal copies now describe the
  implemented authentication and tenancy model.

## [0.1.0] — 2026-11-12

### Added

- Home analytics backed by persisted reconciliation data: matched-value and
  activity trends, exception treemap, monthly performance, date-range and
  per-currency filters, and click-through to filtered findings.
- New `GET /api/v1/analytics` and `GET /api/v1/findings` endpoints with
  currency-isolated aggregation and sparse time buckets.
- Official Reconly logo in the sidebar, mobile header and favicon; Home tab
  replaces the Overview label while retaining overview functionality.
- Light sidebar rail with blue active states, Findings navigation and a
  prominent gradient promotional card; deep-blue #08149c accent replaces the
  previous green treatment.
- Time-based Home greeting and refreshed overview copy; workspace label removed
  from the header.
- Playwright critical-path E2E for upload, mapping, reconciliation, currency
  filtering, review, findings drill-down and CSV export, wired into CI.
- Database-aware `/ready` endpoint, graceful shutdown, API/web container
  healthchecks, non-root nginx runtime and loopback-only Compose database port.
- Versioned backup/restore scripts and a real PostgreSQL restore drill.
- Rust reconciliation workspace with `reconciliation-core` and an Axum API.
- Deterministic matching by invoice reference, supplier, currency, amount
  tolerance and date window.
- Duplicate invoice/payment detection, missing payment and unmatched payment
  detection, discrepancy classification and ambiguous-match review.
- Explainable results with criteria evidence and human-readable explanations.
- CSV import with configurable column mapping, date formats, validation,
  normalisation, 10 MB/10,000-row limits and row-level errors.
- PostgreSQL persistence for imports, invoices, payments, reconciliation runs
  and result snapshots.
- REST API with OpenAPI/Swagger documentation and CSV export.
- Responsive React/TypeScript dashboard with overview, upload/mapping workflow,
  filtering, criteria review and export.
- MYR-first multi-currency handling for MYR, USD, EUR, INR and GBP without FX
  conversion; per-currency matched and variance totals.
- Sample data covering every finding and expected summary.
- Docker images, Docker Compose stack, GitHub Actions CI, security policy and
  project documentation.

### Security

- Upload limits, parameterised SQL, CSV formula-injection escaping, validated
  multi-origin CORS and non-root API/web Docker runtimes.
- Strict amount grammar, `NUMERIC(18,2)` magnitude caps, NUL/control text
  rejection and checked decimal aggregation.
- No authentication or multi-tenancy in the MVP; documented as a deployment
  limitation. Public deployment requires an authenticating edge layer.

### Known limitations

- No authentication, FX conversion, bank/ERP integrations, OCR, payment
  execution or LLM features.
- Railway/Vercel deployment and hosted backup restore are documented but not
  executed from this environment.
