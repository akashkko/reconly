# ADR-0001 — Technology Stack

| Field | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-11-12 |
| Deciders | Product / Architecture |
| Supersedes | None |
| Related | [Architecture](../architecture/architecture.md) · [ADR-0002](ADR-0002-reconciliation-engine.md) · [ADR-0003](ADR-0003-financial-precision.md) |

## Context

Reconly is a solo-developed MVP (5–10 hours per week) that must deliver a
correct, explainable CSV reconciliation workflow quickly. The workload is
modest: files up to 10 MB and 10,000 rows, a single API instance, a single
PostgreSQL database, and one operator. The main technical risks are financial
precision, matching correctness and deployment simplicity, not scale.

The stack must support:

- exact decimal arithmetic and property-based testing for the matching engine;
- a typed HTTP API with multipart uploads and generated OpenAPI;
- a small React dashboard with strict TypeScript;
- local development with Docker and low-cost hosting;
- a clean separation between pure business logic and transport/storage.

## Decision

Adopt the following stack.

### Core and backend

| Concern | Choice |
| --- | --- |
| Language | Rust, edition 2021; workspace MSRV 1.85, built and tested on the current stable toolchain (Rust 1.99 at the time of writing) |
| HTTP framework | Axum 0.8 on Tokio |
| Serialisation | Serde + `serde_json`; `rust_decimal` with `serde-with-str` |
| CSV parsing | `csv` crate |
| Money | `rust_decimal::Decimal` |
| Errors | `thiserror` in the core; explicit mapping to HTTP at the API boundary |
| Database access | SQLx 0.8 (async, parameterised, migrations) |
| Database | PostgreSQL 16 |
| API documentation | Utoipa (OpenAPI) |
| Dates | `chrono` |

### Frontend

| Concern | Choice |
| --- | --- |
| Framework | React + TypeScript (strict) |
| Build tool | Vite |
| Styling | Tailwind CSS |
| Components | Local shadcn-style primitives in `apps/web/src/components/ui/` |
| Icons | Lucide |
| Tests | Vitest + Testing Library; Playwright for the critical-path smoke test |

### Delivery

| Concern | Choice |
| --- | --- |
| Local infrastructure | Docker / Docker Compose (PostgreSQL) |
| CI | GitHub Actions |
| Frontend hosting | Vercel |
| Backend and database hosting | Railway |

### Repository shape

A monorepo: `apps/api`, `apps/web`, `crates/reconciliation-core`, `migrations`,
`sample-data`, `tests`, `docs`, `.github/workflows`.

Dependency direction is fixed: `apps/web → HTTP → apps/api →
reconciliation-core`. The core crate has no HTTP, database, filesystem or
frontend dependencies.

## Alternatives considered

| Alternative | Why rejected |
| --- | --- |
| TypeScript/Node full stack (Express/Fastify) | Simpler hiring and one language, but weaker decimal and property-testing ergonomics; money handling would rely on decimal libraries with less mature correctness tooling |
| Python + FastAPI | Fast to build, but lower developer familiarity for this project, slower CSV workloads, and no stronger benefit than Rust for the MVP |
| Go + net/http | Good performance and deployment, but decimal support and property testing are less ergonomic than Rust's ecosystem |
| NoSQL document database | Reconciliation needs relational integrity for imports and reports; JSONB already covers flexible evidence |
| Next.js full-stack | Couples frontend and backend deployment; the API must remain an independent, testable service |
| Heavy UI kit (MUI, Ant Design) | Adds bundle size and design constraints for a small dashboard; local primitives suffice |
| Global state library (Redux/Zustand) | Local state and a small API client are sufficient for four screens |
| Kubernetes/managed orchestrator | Gross overkill for one API instance |

## Consequences

### Positive

- Exact decimal arithmetic and strong testing tools directly address the main
  correctness risk.
- The pure core crate is cheap to test and cannot accidentally depend on HTTP or
  SQL.
- SQLx and PostgreSQL provide reliable transactions, constraints and JSONB.
- A single API and database keep operations and hosting cost minimal.
- Strict TypeScript and a single API client keep financial values as strings.

### Negative / trade-offs

- Rust has a steeper learning curve and slower iteration than TypeScript.
- Two languages increase context switching for a solo developer.
- SQLx compile-time query checking requires a configured database or offline
  metadata during CI.
- Axum 0.8 is relatively young; API changes require care when upgrading.
- Vercel + Railway split means two deploy targets and explicit CORS.

### Follow-up constraints

- Do not add a second backend language or service without a new ADR.
- Do not introduce a state-management or UI framework library unless a concrete
  MVP problem justifies it.
- Keep the workspace MSRV current with the toolchain actually used; record any
  change in the PR.
- Any new dependency must solve a concrete MVP problem and be justified in the
  commit/PR.
