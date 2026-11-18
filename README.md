# Reconly

Reconly is a lightweight, explainable financial reconciliation platform for
small and medium-sized businesses. Sign in with Clerk, work inside an
organization, upload supplier invoices and payments as CSV or reviewed PDFs; a
deterministic Rust engine matches them and reports duplicates, missing
payments, unmatched payments, amount/date/supplier/currency discrepancies and
ambiguous matches. Every finding carries its matching evidence.

[![Rust](https://img.shields.io/badge/Rust-1.99-000000?logo=rust)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.8-0f172a)](https://github.com/tokio-rs/axum)
[![React](https://img.shields.io/badge/React-18-149eca?logo=react)](https://react.dev/)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16-4169e1?logo=postgresql)](https://www.postgresql.org/)

<img width="1901" height="937" alt="image" src="https://github.com/user-attachments/assets/c5977044-065d-4cd5-91a5-d198492f5499" />


## What it does

1. Sign in with Clerk, then create or join an organization.
2. Drop invoice and payment documents into New reconciliation or Imports; CSV/PDF is detected automatically and PDFs are reviewed before import.
3. Map columns and validate/normalise the records.
4. Run deterministic matching with a configurable date window and amount
   tolerance.
5. Review matches, discrepancies, duplicates, missing/unmatched records and
   ambiguous candidates.
6. Use the Home analytics view to track matched value, activity, exceptions and
   monthly performance by currency.
7. Search every invoice, payment, reconciliation, exception and supplier; filter
   by currency, date, amount, period and status.
8. Work the exception inbox: assign status, add investigation notes and keep a
   full audit history.
9. Reuse import mappings, inspect import history and prevent accidental
   duplicate uploads with SHA-256 detection.
10. Track reporting periods and compare two runs side by side.
11. Download currency-isolated CSV, Excel and PDF reports, or export the
   audit-ready CSV with criteria evidence.
12. Switch the interface between English and Bahasa Melayu, and choose light,
   dark or system colour mode from the header.

### Authentication and organizations

Clerk owns sign-in, sign-up, email verification, password recovery, sessions and
organization membership. Reconly owns the five application roles (`OWNER`,
`ADMIN`, `FINANCE_MANAGER`, `FINANCE_EXECUTIVE`, `VIEWER`) and enforces them in
the Rust API.

Every business route requires a verified Clerk session and an active local
organization membership. All imports, invoices, payments, reconciliations,
results, exceptions, notes, templates and audit records are scoped to one
organization. Cross-organization IDs return `404`; they never fall back to a
global query.

The first organization owner is established only by the verified Clerk
organization creator through the explicit onboarding request. Webhook delivery
cannot grant ownership. See
[ADR-0005](docs/decisions/ADR-0005-authentication-and-tenancy.md).

Money is handled with `rust_decimal` end to end. The default display currency is
MYR; USD, EUR, INR and GBP are accepted and reconciled independently. In the
report, use the flag-based selector in the **Matched value** card to switch
between currencies; only the selected currency's matched total is shown.
Reconly does **not** convert currencies or sum values across them.

### Home analytics

The Home dashboard uses only persisted backend data. It supports date-range and
currency filters, matched-value and activity trends, an exception treemap,
monthly matched/unmatched value, and click-through to filtered findings. Charts are sparse
and explicitly label limited history; they never invent percentages or
cross-currency totals. The official Reconly logo is used in the sidebar,
mobile header and favicon.

### Language and appearance

The header carries an iOS-style `EN`/`BM` switch and a light/dark/system theme
menu. Preferences persist locally, system mode follows `prefers-color-scheme`,
and the interface defaults to light mode. All static UI copy is available in
English and Bahasa Melayu; imported data and backend explanations are shown
unchanged. Dark mode uses a pure `#000000` sidebar, `#141414` page/header
background and `#2b2b2b` search field, with the same `#08149c` brand blue and
white text used for primary actions. At desktop widths the four Home analytics
cards are sized to remain visible without vertical scrolling at both 1440×900
and 1920×1080.

### Review with evidence

![Reconciliation findings, criteria and record details](docs/assets/reconciliation-detail.png)

### Workflow after the match

The global header search stays available on every screen. Exception records are
separate from the immutable reconciliation result, so status changes, notes and
resolutions can be recorded without altering the original evidence. Import
history exposes row counts and duplicate detection; reusable templates apply
saved column mappings. Reports cover summaries, matched/unmatched records,
discrepancies, duplicates and the exception register in CSV, XLSX and PDF.

Reconciliation history supports period/currency/outcome filters and selecting
two runs for a currency-isolated comparison. No report or comparison combines
amounts across currencies.

## Architecture

```mermaid
flowchart LR
    Web["React dashboard<br/>apps/web"] -->|"REST /api/v1 + Clerk token"| API["Axum API<br/>apps/api"]
    Web -->|"sign in"| Clerk["Clerk<br/>identity + organizations"]
    API -->|"verify JWT"| Clerk
    API --> Core["reconciliation-core<br/>pure Rust engine"]
    API --> DB[("PostgreSQL 16<br/>Neon")]
    API --> OpenAPI["OpenAPI + Swagger UI<br/>/docs (local only)"]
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
- API liveness: <http://localhost:8080/health>
- API readiness: <http://localhost:8080/ready>
- Swagger UI: <http://localhost:8080/docs> (local only; production docs are disabled)
- PostgreSQL: `localhost:5433` (bound to loopback in Compose; user/password/database: `reconly`)

Compose runs the separate migration command before starting the API. Compose also
uses the non-production test identity by default. For a manual local run, execute
`cargo run --bin reconly-migrate` first. Upload
[`sample-data/invoices.csv`](sample-data/invoices.csv) and
[`sample-data/payments.csv`](sample-data/payments.csv) to see the full report.
Expected findings are documented in [sample-data/README.md](sample-data/README.md).

## Local development

Prerequisites: Rust 1.85+, Node 22+, PostgreSQL 16 (or Docker for the database),
and `cargo`, `npm`.

```bash
docker compose up -d db
export DATABASE_URL="postgres://reconly:reconly@localhost:5433/reconly"
cargo run --bin reconly-migrate
# No Clerk locally: use the non-production test identity.
export AUTH_TEST_MODE=true
cargo run -p reconly-api --features auth-test-mode
```

With a real Clerk application, omit `--features auth-test-mode` and configure
`CLERK_ISSUER`, `CLERK_SECRET_KEY`, `CLERK_AUTHORIZED_PARTIES`, and
`CLERK_WEBHOOK_SIGNING_SECRET`.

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

The Neon CLI writes `.env.local`. The API loads it after `.env` and prefers
`DATABASE_URL_UNPOOLED` for migrations and the connection pool when it is
present. Do not commit either env file. Phase 4 also configures Clerk and the
shared webhook operator token; see [`.env.example`](.env.example) and
[`docs/deployment/render-supabase-neon.md`](docs/deployment/render-supabase-neon.md).

| Variable           | Default          | Purpose                                    |
| ------------------ | ---------------- | ------------------------------------------ |
| `DATABASE_URL`     | required         | PostgreSQL connection string                |
| `DATABASE_URL_UNPOOLED` | optional    | Direct Neon URL preferred when present      |
| `PORT`             | `8080`           | API listen port                            |
| `CORS_ALLOWED_ORIGINS` | `http://localhost:5173` | Comma-separated exact browser origins |
| `MAX_UPLOAD_BYTES` | `10485760` (10 MB) | Maximum upload size                     |
| `MAX_CSV_ROWS`     | `10000`          | Maximum data rows per import               |
| `MAX_PDF_PAGES`    | `25`             | Maximum pages per PDF preview/import       |
| `PDF_OCR_DPI`      | `300`            | Rasterization DPI for OCR fallback         |
| `PDF_OCR_LANGUAGES`| `eng`            | Tesseract language list                   |
| `RUST_LOG`         | `reconly_api=info` | Tracing filter                          |
| `VITE_API_URL`     | `/api`           | Frontend API base URL                      |
| `VITE_CLERK_PUBLISHABLE_KEY` | empty | Browser Clerk key; required for Clerk mode |
| `VITE_AUTH_TEST_MODE` | `false` | Local/preview test build only; never production |
| `CLERK_ISSUER` / `CLERK_SECRET_KEY` | required in production | Clerk API identity |
| `CLERK_JWKS_URL` | derived | Optional JWKS override |
| `CLERK_AUTHORIZED_PARTIES` | localhost origins | Comma-separated allowed `azp` values |
| `CLERK_AUDIENCE` | empty | Optional expected JWT audience |
| `CLERK_WEBHOOK_SIGNING_SECRET` | required in production | Svix webhook verification |
| `LEGACY_CLERK_ORG_ID` | optional | Clerk organization that claims legacy data |
| `API_DOCS_ENABLED` | `false` | Local Swagger only; production stays disabled |
| `AUTH_TEST_MODE` | `false` | Local/Compose test identity; never production |
| `MAINTENANCE_MODE` | `false` | Blocks all business API routes during migration |
| `OPS_ADMIN_TOKEN` | optional | Shared webhook operator token, at least 32 bytes |
| `OPS_ADMIN_TOKEN_PREVIOUS` | optional | Previous token during rotation |
| `WEBHOOK_PAYLOAD_ENCRYPTION_KEY` | optional | Base64 32-byte key for minimal invitation fallback |

## Testing

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test --workspace

npm --prefix apps/web run typecheck
npm --prefix apps/web run test:run
npm --prefix apps/web run build
npm --prefix apps/web run test:e2e
bash scripts/restore-drill.sh
```

Test coverage includes unit and property tests for matching/decimal invariants,
CSV validation, PostgreSQL-backed API integration tests, analytics aggregation,
search, exception workflow, templates, duplicate detection, reports and
currency-isolation tests, frontend component/unit tests, and a Playwright
critical-path test covering the Phase 3 workflow. CI runs the same gates, starts the Compose stack, runs the
browser test, and builds both Docker images.

See [docs/testing/testing-strategy.md](docs/testing/testing-strategy.md) and
[docs/testing/test-cases.md](docs/testing/test-cases.md).

## Security and scope

- Business routes require a Clerk session and an active organization membership.
- Organization data is isolated by `organization_id` predicates and composite
  foreign keys; roles are fixed by the Rust API.
- Production migrations run through the explicit `reconly-migrate` job, never at
  API startup.
- Uploads are restricted by extension, media type, 10 MB size and 10,000 rows.
- All SQL is parameterised. Financial values are never logged.
- CSV exports neutralise spreadsheet formula injection.
- No LLM is used. ADR-0004 defines the future advisory-only AI boundary.

Read [SECURITY.md](SECURITY.md) before deploying publicly.

## Portfolio demo and legal notices

Reconly is presented as a **portfolio/demo project**, not a registered company,
incorporated entity or commercial SaaS service. Do not upload real financial
records, confidential business information, personal data, bank account details
or payment card data to a public demo. Use only the synthetic files in
[`sample-data/`](sample-data/README.md) or other fictional records.

The public application includes these unauthenticated Legal & Trust pages:

- `/legal/privacy` — Privacy Notice, available in English and Bahasa Malaysia
- `/legal/terms` — Terms of Use
- `/legal/cookies` — Cookie Notice
- `/legal/security` — Security & Data Handling

The repository copies, data map and owner-confirmation checklist are in
[`docs/legal/`](docs/legal/README.md). The current app sets no application
cookies and runs no analytics or advertising scripts. It uses browser
localStorage for theme, language and recent searches; uploaded CSV/PDF rows and
reconciliation data are stored in PostgreSQL. The application requests Google
Fonts and enables nginx access logging.

Current deployment:

- Frontend: `https://reconly-mu.vercel.app`, Vercel region `sin1` (Singapore).
- API: `https://reconly-api-1.onrender.com`, Render Singapore (Southeast Asia).
- Database: Neon PostgreSQL, Asia Pacific (Singapore).
- Application data is therefore processed in Singapore, outside Malaysia.
  Vercel's global CDN and Google Fonts may process request metadata outside
  Singapore.

These documents are not legal advice and have not been approved by a lawyer.
Obtain Malaysian legal and data-protection review before any commercial use or
processing of real personal data.

## Deployment

- Frontend: Vercel region `sin1` (Singapore), deployed at
  `https://reconly-mu.vercel.app`.
- API: Render Singapore (Southeast Asia), deployed at
  `https://reconly-api-1.onrender.com`; the
  [`render.yaml`](render.yaml) blueprint is included.
- Database: Neon PostgreSQL, Asia Pacific (Singapore). `pg_trgm` is required
  and is enabled on the current database.
- Current Vercel production setting:
  `VITE_API_URL=https://reconly-api-1.onrender.com/api`.
- Full render runbook:
  [docs/deployment/render-supabase-neon.md](docs/deployment/render-supabase-neon.md).
- The older Railway notes remain in
  [docs/deployment/deployment-guide.md](docs/deployment/deployment-guide.md).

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

- No general API rate limiting outside the operator webhook endpoint.
- No FX conversion; each currency is reconciled independently and Home
  analytics only shows the selected currency.
- No bank/ERP integrations, payment execution or LLM features. PDF OCR is
  English-only by default and relies on heuristic field extraction; review is
  required.
- The Vercel + Render + Neon deployment is live, but a hosted backup/restore
  drill has not been executed; the local Compose stack, browser E2E and local
  restore drill have been verified.
- `NUMERIC(18,2)` and the parser assume two decimal places per currency.
- The MVP is single-instance; there is no rate limiting beyond the bounded
  upload/reconciliation work.

## License

MIT.
