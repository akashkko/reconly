# Reconly

Reconly is a lightweight, explainable financial reconciliation platform for
small and medium-sized businesses. Upload supplier invoices and payment CSVs;
a deterministic Rust engine matches them and reports duplicates, missing
payments, unmatched payments, amount/date/supplier/currency discrepancies and
ambiguous matches. Every finding carries its matching evidence.

[![Rust](https://img.shields.io/badge/Rust-1.99-000000?logo=rust)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.8-0f172a)](https://github.com/tokio-rs/axum)
[![React](https://img.shields.io/badge/React-18-149eca?logo=react)](https://react.dev/)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16-4169e1?logo=postgresql)](https://www.postgresql.org/)

![Reconly reconciliation dashboard](docs/assets/dashboard.png)

## What it does

1. Upload invoice and payment CSV files.
2. Map columns and validate/normalise the records.
3. Run deterministic matching with a configurable date window and amount
   tolerance.
4. Review matches, discrepancies, duplicates, missing/unmatched records and
   ambiguous candidates.
5. Export an audit-ready CSV with criteria evidence.

Money is handled with `rust_decimal` end to end. The default display currency is
MYR; USD, EUR, INR and GBP are accepted and reconciled independently. In the
report, use the flag-based selector in the **Matched value** card to switch
between currencies; only the selected currency's matched total is shown.
Reconly does **not** convert currencies or sum values across them.

### Review with evidence

![Reconciliation findings, criteria and record details](docs/assets/reconciliation-detail.png)

## Architecture

```mermaid
flowchart LR
    Web["React dashboard\napps/web"] -->|REST /api/v1| API["Axum API\napps/api"]
    API --> Core["reconciliation-core\npure Rust engine"]
    API --> DB[("PostgreSQL 16")]
    API --> OpenAPI["OpenAPI + Swagger UI\n/docs"]
```

- `crates/reconciliation-core` — CSV parsing, normalisation, matching,
  duplicate/discrepancy detection and report generation. No HTTP, database or
  filesystem concerns.
- `apps/api` — Axum transport, multipart uploads, persistence, history,
  exports and OpenAPI.
- `apps/web` — responsive React dashboard for upload, review, history and
  export.
- `migrations` — SQLx migrations.
- `sample-data` — MYR-first demo files covering every finding.

The full design is documented in [docs/architecture/architecture.md](docs/architecture/architecture.md),
with decisions in [docs/decisions](docs/decisions) and the API contract in
[docs/architecture/api-contract.md](docs/architecture/api-contract.md).

## Quick start (Docker)

```bash
docker compose up --build
```

- Dashboard: <http://localhost:3000>
- API health: <http://localhost:8080/health>
- Swagger UI: <http://localhost:8080/docs>
- PostgreSQL: `localhost:5433` (user/password/database: `reconly`)

Migrations run automatically when the API starts. Upload
[`sample-data/invoices.csv`](sample-data/invoices.csv) and
[`sample-data/payments.csv`](sample-data/payments.csv) to see the full report.
Expected findings are documented in [sample-data/README.md](sample-data/README.md).

## Local development

Prerequisites: Rust 1.85+, Node 22+, PostgreSQL 16 (or Docker for the database),
and `cargo`, `npm`.

```bash
docker compose up -d db
export DATABASE_URL="postgres://reconly:reconly@localhost:5433/reconly"
cargo run -p reconly-api
```

```bash
npm --prefix apps/web install
npm --prefix apps/web run dev
```

The Vite dev server proxies `/api` to `http://localhost:8080`.

### Windows note

This workspace was developed with a GNU Rust toolchain and WinLibs MinGW. Add
the linker and Cargo to `PATH` before running Cargo commands:

```powershell
$env:Path = "C:\Users\Legion\AppData\Local\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin;$env:USERPROFILE\.cargo\bin;" + $env:Path
```

The repository overrides the toolchain locally with
`rustup override set stable-x86_64-pc-windows-gnu`. CI uses standard Linux
Rust.

## Configuration

Copy [`.env.example`](.env.example) to `.env`. Do not commit `.env`.

| Variable           | Default          | Purpose                                    |
| ------------------ | ---------------- | ------------------------------------------ |
| `DATABASE_URL`     | required         | PostgreSQL connection string                |
| `PORT`             | `8080`           | API listen port                            |
| `CORS_ORIGIN`      | `http://localhost:5173` | Allowed browser origin              |
| `MAX_UPLOAD_BYTES` | `10485760` (10 MB) | Maximum upload size                     |
| `MAX_CSV_ROWS`     | `10000`          | Maximum data rows per import               |
| `RUST_LOG`         | `reconly_api=info` | Tracing filter                          |
| `VITE_API_URL`     | `/api`           | Frontend API base URL                      |

## Testing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test --workspace

npm --prefix apps/web run typecheck
npm --prefix apps/web run test:run
npm --prefix apps/web run build
```

Test coverage includes unit and property tests for matching/decimal invariants,
CSV validation, PostgreSQL-backed API integration tests, and frontend
component/unit tests. CI runs the same gates and builds both Docker images.

See [docs/testing/testing-strategy.md](docs/testing/testing-strategy.md) and
[docs/testing/test-cases.md](docs/testing/test-cases.md).

## Security and scope

- The MVP is a single-user CSV workspace and has **no authentication or
  multi-tenancy**. Do not expose it as a public multi-tenant service.
- Uploads are restricted by extension, media type, 10 MB size and 10,000 rows.
- All SQL is parameterised. Financial values are never logged.
- CSV exports neutralise spreadsheet formula injection.
- No LLM is used. ADR-0004 defines the future advisory-only AI boundary.

Read [SECURITY.md](SECURITY.md) before deploying publicly.

## Deployment

- Frontend: Vercel, with `VITE_API_URL` pointing at the Railway API.
- Backend + database: Railway using the root `Dockerfile` and a PostgreSQL
  service.
- Full instructions: [docs/deployment/deployment-guide.md](docs/deployment/deployment-guide.md).

## Project documents

- [PRD](docs/product/PRD.md) · [Requirements](docs/product/requirements.md) ·
  [User stories](docs/product/user-stories.md)
- [Architecture](docs/architecture/architecture.md) ·
  [Data flow](docs/architecture/data-flow.md) ·
  [Database design](docs/architecture/database-design.md)
- [ADRs](docs/decisions) · [Roadmap](docs/planning/roadmap.md) ·
  [Implementation plan](docs/planning/implementation-plan.md) ·
  [Task tracker](docs/planning/task-tracker.md) ·
  [Progress log](docs/planning/progress-log.md)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) ·
  [Changelog](CHANGELOG.md)

## Known limitations

- No authentication, user accounts or audit log of human decisions yet.
- No FX conversion; each currency is reconciled independently.
- No bank/ERP integrations, OCR, payment execution or LLM features in the MVP.
- Automated browser E2E is not yet committed; the critical upload → reconcile →
  review → export flow is covered by API integration tests and was manually
  verified in a browser.
- `NUMERIC(18,2)` and the parser assume two decimal places per currency.

## License

MIT.
