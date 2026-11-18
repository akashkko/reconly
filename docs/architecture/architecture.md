# Reconly — System Architecture

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 |
| Last updated | 2026-11-18 |
| Related | [System context](system-context.md) · [Data flow](data-flow.md) · [Database design](database-design.md) · [API contract](api-contract.md) · [ADR-0001](../decisions/ADR-0001-technology-stack.md) |

> **Implementation status.** The reconciliation engine, API, web application and
> Phase 4 authentication/organization tenancy are implemented and merged. The
> production schema migration has been applied and validated. See
> [ADR-0005](../decisions/ADR-0005-authentication-and-tenancy.md).

## 1. Purpose and scope

Reconly is an authenticated, organization-scoped web application that reconciles
supplier invoices against payments from CSV or reviewed PDF imports. The architecture is deliberately
small:

- one React single-page application,
- one Axum HTTP service,
- one pure Rust business-logic crate,
- one PostgreSQL database.

There are no separate queues, caches, microservices or worker services. Clerk
webhook retries and membership reconciliation run as background tasks inside the
API. The design optimises for explainability, determinism, financial precision,
tenant isolation and a small operational surface.

## 2. Architectural principles

1. **Dependency rule.** `apps/web → HTTP → apps/api → reconciliation-core`.
   `reconciliation-core` has no HTTP, database, filesystem or frontend
   dependencies and can be tested in isolation.
2. **Single source of matching truth.** All matching, classification and
   summary logic lives in `reconciliation-core`. The API orchestrates; the web
   app presents. Neither reimplements rules.
3. **Explainability is structural.** Results are modelled as status + records +
   criteria + explanation + review flag, not as a bare status string.
4. **Determinism.** Same inputs and configuration produce the same results and
   ordering. No randomness, clocks or model calls in matching.
5. **Exact money.** `rust_decimal::Decimal` internally, decimal strings on the
   wire, `NUMERIC(18,2)` in storage.
6. **Immutable reports.** Persisted reconciliations and results are evidence;
   the MVP offers no edit or delete UI.
7. **Validate at the boundary.** File type, size, row count, schema, amounts,
   currencies, dates, config and identifiers are checked before they influence
   persisted state.

## 3. System context

The system interacts with one human actor and platform services. See
[system-context.md](system-context.md) for the C4-style context and trust
boundaries.

```mermaid
flowchart LR
    User["Finance / AP user<br/>[Person]"]
    Operator["Operator / developer<br/>[Person]"]
    Reconly["Reconly<br/>[Software system]"]
    Vercel["Vercel<br/>[Hosting platform]"]
    Render["Render<br/>[External: API hosting]"]
    Neon["Neon<br/>[External: PostgreSQL hosting]"]
    Clerk["Clerk<br/>[External: identity + organizations]"]
    GitHub["GitHub + Actions<br/>[Source and CI]"]

    User -->|"uploads CSV/PDF, reviews report"| Reconly
    Operator -->|"deploys, migrates, monitors"| Reconly
    Reconly -->|"static assets"| Vercel
    Reconly -->|"API container"| Render
    Reconly -->|"PostgreSQL"| Neon
    Reconly -->|"identity + organizations"| Clerk
    GitHub -->|"builds and deploys"| Vercel
    GitHub -->|"builds and deploys"| Render
```

## 4. Container and component view

```mermaid
flowchart TB
    subgraph Browser["User browser"]
        Web["React + TypeScript SPA<br/>Vite · Tailwind · Lucide<br/>local shadcn-style components"]
    end

    subgraph Service["API service (Render container)"]
        Api["Axum 0.8 HTTP API<br/>Tokio · Serde · Utoipa"]
        Core["reconciliation-core<br/>pure Rust library"]
        Api -->|"in-process function calls"| Core
    end

    DB[("PostgreSQL 16<br/>managed by Neon")]

    Web -->|"HTTPS · JSON + multipart"| Api
    Api -->|"SQLx · parameterised queries"| DB
```

### 4.1 Web application (`apps/web`)

| Component area | Responsibility |
| --- | --- |
| Pages/routes | Upload, reconcile configuration, report detail, history |
| Upload components | File selection, kind selection, mapping and date-format controls, progress |
| Report components | Summary cards, result list, status badges, criteria detail, review filter |
| API client | Single typed module for all HTTP calls; components never call `fetch` directly |
| Money formatting | Parses nothing; formats decimal strings for display only |
| UI primitives | `src/components/ui/` local components; Tailwind; Lucide icons |

The web app holds no business rules. It treats amounts as opaque strings and
statuses as API-defined values.

### 4.2 API application (`apps/api`)

| Module | Responsibility |
| --- | --- |
| Router/handlers | Map HTTP routes to services; enforce content type and limits |
| Import service | Buffer CSV/PDF uploads, call the core CSV parser or PDF extractor, map errors, persist atomically |
| PDF extraction | Poppler text/page extraction, Tesseract OCR fallback, heuristic field review |
| Reconciliation service | Load both imports, call core engine, persist report and results in one transaction |
| History service | List and fetch persisted reports; reconstruct detail shape |
| Export service | Render CSV with fixed column order and formula-injection escaping |
| Error mapping | Convert core/DB errors into the documented error envelope; never leak internals |
| Configuration | `DATABASE_URL`, bind address, allowed origins, log level |
| OpenAPI | Utoipa-generated description served alongside the API |

### 4.3 Core library (`crates/reconciliation-core`)

| Module | Responsibility |
| --- | --- |
| `model` | `InvoiceRecord`, `PaymentRecord`, `ReconciliationConfig`, statuses, criteria, result, summary, report |
| `normalize` | Reference, supplier and currency normalisation; whitespace collapsing |
| `csv_import` | Header resolution, column mapping, date/amount/currency parsing, row errors, row limit |
| `engine` | Duplicate detection, reference matching, discrepancy classification, missing-payment reporting, summary accumulation |
| `error` | `CoreError` for failures that prevent a run; row errors are values, not exceptions |

The crate performs no I/O beyond reading a provided `Read` implementation. It
knows nothing about HTTP status codes, SQL or JSON envelopes.

## 5. Technology choices

| Layer | Choice | Rationale |
| --- | --- | --- |
| Core language | Rust 2021, workspace MSRV 1.85, current stable toolchain | Memory safety, exact decimal support, strong property-testing story |
| HTTP | Axum 0.8 on Tokio | Small, composable, typed extractors, good multipart support |
| Serialisation | Serde + `rust_decimal` `serde-with-str` | Stable JSON contract with decimal strings |
| CSV | `csv` crate | Mature RFC 4180 handling with configurable trimming |
| PDF/OCR | Poppler + Tesseract, `regex` parser | Self-hosted text extraction and OCR fallback; no external AI service |
| Money | `rust_decimal` | Exact base-10 arithmetic; no binary floating point |
| Database access | SQLx 0.8 | Compile-time checked, async, parameterised queries; migrations |
| Database | PostgreSQL 16 | Reliable, managed on Neon, `NUMERIC`, `JSONB`, `UUID` |
| API docs | Utoipa | OpenAPI generated from the same types as the handlers |
| Frontend | React + TypeScript + Vite | Fast SPA development with strict typing |
| Styling/UI | Tailwind + local shadcn-style components + Lucide | No heavy component or state library |
| Packaging | Docker / Docker Compose | Reproducible local database and API image |
| CI | GitHub Actions | Format, Clippy, tests, frontend checks, Docker builds |
| Hosting | Vercel (web) + Render (API) + Neon (PostgreSQL) | Free-tier friendly, minimal operations |

Decisions and trade-offs are recorded in
[ADR-0001](../decisions/ADR-0001-technology-stack.md).

## 6. Backend ↔ frontend interaction

- **Transport:** HTTPS, JSON for all endpoints except the multipart import
  upload and the CSV export.
- **Base path:** `/api/v1`; health is `GET /health` at the root.
- **Development:** Vite dev server proxies `/api` to `http://localhost:8080`.
- **Production:** `VITE_API_URL` points the SPA at the API origin; default is
  `/api` behind a same-origin proxy.
- **Data types:** amounts are decimal strings; IDs are UUID strings; dates are
  ISO `YYYY-MM-DD`; timestamps are ISO 8601 UTC.
- **Errors:** a single envelope `{ "error": { "code", "message", "details" } }`.
- **CORS:** the API allows only configured origins.
- **Upload sequence:** upload invoice and payment first, then create a
  reconciliation from the two returned import IDs.

The full endpoint and payload definitions are in
[api-contract.md](api-contract.md).

## 7. Upload and reconcile sequence

```mermaid
sequenceDiagram
    autonumber
    actor U as Finance user
    participant W as React dashboard
    participant A as Axum API
    participant C as reconciliation-core
    participant D as PostgreSQL

    U->>W: Select invoices.csv and payments.csv
    W->>A: POST /api/v1/imports (kind=invoice, file)
    A->>A: Check extension, media type and 10 MB limit
    A->>C: parse_invoices_csv(bytes, options)
    C-->>A: records + row errors
    alt row errors present
        A-->>W: 422 validation_failed with row details
        W-->>U: Show row, field and message
    else valid
        A->>D: INSERT import_batch + invoices (one transaction)
        D-->>A: committed
        A-->>W: 201 import id and row count
    end
    W->>A: POST /api/v1/imports (kind=payment, file)
    A->>C: parse_payments_csv(bytes, options)
    C-->>A: records + row errors
    A->>D: INSERT import_batch + payments (one transaction)
    A-->>W: 201 import id and row count
    W->>A: POST /api/v1/reconciliations
    A->>D: Load invoices and payments for both imports
    D-->>A: records
    A->>C: reconcile(invoices, payments, config)
    C-->>A: results + summary
    A->>D: INSERT reconciliation + results (one transaction)
    A-->>W: 201 full report
    W-->>U: Summary and reviewable results
```

## 8. Data flow summary

Detailed flow, validation rules and decision order:
[data-flow.md](data-flow.md).

```text
CSV bytes
  → transport checks (type, size)
  → header resolution + column mapping
  → row parse/validate/normalise
  → atomic import persistence
  → reconciliation configuration validation
  → duplicate marking
  → per-payment reference matching and classification
  → missing-payment reporting
  → summary accumulation
  → atomic report persistence (summary + results + snapshots)
  → history/detail read
  → CSV export with injection escaping
```

## 9. Security boundaries

| Boundary | Controls |
| --- | --- |
| Browser → API | Clerk JWT verification; organization membership check; fixed role permissions; input/content-type/size checks; schema validation; CORS allow-list |
| API → core | Trusted in-process call with validated typed data; core returns typed results, never SQL or HTML |
| API → database | Parameterised SQLx queries; least-privilege runtime credentials; no dynamic SQL from user input |
| API → logs | No supplier names, references, amounts or file contents; no stack traces to clients |
| Export → spreadsheet | Formula prefixes escaped with `'` in every cell |
| Repository → runtime | No secrets committed; configuration via environment variables |
| Operator → deployment | Clerk-authenticated operator access; tenant-scoped roles and audit trail |

The API requires a verified Clerk session and an active local organization
membership for every business route. Tenant isolation is enforced by
organization predicates and composite foreign keys. See
[deployment-guide.md](../deployment/deployment-guide.md).

## 10. Deployment architecture

```mermaid
flowchart LR
    Dev["Developer"] -->|push| Repo["GitHub repository"]
    Repo --> CI["GitHub Actions<br/>fmt · clippy · tests · build"]
    CI -->|deploy static build| Vercel["Vercel<br/>React SPA"]
    CI -->|deploy container| Render["Render<br/>Axum API"]
    Render --> PG[("Neon PostgreSQL 16")]
    Browser["User browser"] -->|HTTPS| Vercel
    Browser -->|HTTPS + CORS| Render
```

- **Frontend:** Vercel static build; SPA fallback routing; `VITE_API_URL`
  injected at build time.
- **Backend:** Render container from the repository Dockerfile. Schema
  migrations run through the explicit `reconly-migrate` job, not API startup.
- **Database:** Neon PostgreSQL; connection string and TLS requirements
  provided by the platform.
- **Identity:** Clerk signs users in and manages organization membership; the
  API verifies session JWTs and enforces local roles.
- **Health:** `GET /health` is liveness; `GET /ready` verifies the schema version
  and drives readiness checks.
- **Rollback:** redeploy the previous image; migrations are append-only and
  backwards compatible for one cycle.

Operational detail: [deployment-guide.md](../deployment/deployment-guide.md).

## 10a. Analytics and Home dashboard

The API exposes read-only aggregation endpoints over persisted reconciliation
results:

- `GET /api/v1/analytics` returns matched value, matched/exception activity,
  status and discrepancy counts, outstanding exposure by exception type, and
  monthly performance for a date range and one selected currency.
- `GET /api/v1/findings` returns cross-run findings for chart click-throughs,
  filtered by status, matched/exception group, currency and date.

`reconciliation_results.currency` is denormalised in migration `0002` so every
aggregate can filter by currency without combining MYR, USD, EUR, INR or GBP.
Matched value is sourced from the run summary's `matched_by_currency` map. The
Home dashboard uses sparse buckets; it does not fabricate zero-filled trends or
percentages. Monthly comparison is labelled as limited until at least two
months contain activity. The bento cards are adapted from the supplied
AnalyticsBento visual component, using SVG charts and the existing Reconly
design tokens; no additional charting dependency is required.

## 11. Quality attributes

| Attribute | Approach |
| --- | --- |
| Correctness | Pure core, unit + property tests, invariant that amount alone never matches |
| Explainability | Criteria and explanation stored with every result, exposed in API and export |
| Performance | Hash-map indexing for duplicates and references; in-memory matching; bounded inputs |
| Scalability | Single instance, ≤10,000 rows per side per run; no distributed processing |
| Reliability | Atomic imports and report writes; health endpoint; idempotent migrations |
| Testability | Core has no infrastructure dependencies; API tested against PostgreSQL with `sqlx::test` |
| Operability | Structured logs without financial data; platform health checks; documented rollback |
| Portability | Docker image; environment-only configuration; no vendor SDKs |

### Known performance characteristics

Duplicate detection and reference matching use hash maps. Reference-less
matching now indexes invoices by normalised supplier and currency and evaluates
only the matching bucket; a pathological bucket containing every invoice can
still be quadratic. At the MVP limit of 10,000 x 10,000 this is bounded by the
row limit, and CPU-heavy matching is moved off async workers in the API. No
optimisation changes matching semantics. Analytics queries use the
`(currency, status)` index and the run `created_at` index.

## 12. Constraints and non-goals

- No microservices, Kubernetes, queues or distributed processing.
- No dynamic custom roles; the five fixed Phase 4 roles are the initial model.
- No PostgreSQL row-level security in initial Phase 4.
- No bank APIs, OCR, accounting/ERP integrations, payment execution or LLM
  features.
- No FX conversion; currencies must match exactly.
- No scheduled runs, background jobs or streaming ingestion.
- No editing of imported records or persisted results.

Changes to these constraints require an accepted ADR and an updated
[roadmap](../planning/roadmap.md).
