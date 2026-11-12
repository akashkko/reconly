# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
semantic versioning.

## [Unreleased]

## [0.1.0] — 2026-11-12

### Added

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

- Upload limits, parameterised SQL, CSV formula-injection escaping, restricted
  CORS and non-root Docker runtime.
- No authentication or multi-tenancy in the MVP; documented as a deployment
  limitation.

### Known limitations

- No authentication, FX conversion, bank/ERP integrations, OCR, payment
  execution or LLM features.
- Automated browser E2E tests are not yet committed.
