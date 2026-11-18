# Reconly MVP — Implementation Plan

| Field | Value |
| --- | --- |
| Status | Active — Phase 4 hardening |
| Last updated | 2026-11-12 |
| Scope | CSV/PDF invoice/payment reconciliation MVP v0.1.0 |
| Constraints | Solo developer, 5–10 h/week, working smaller product over incomplete overengineering |

## 1. Goal

Deliver a demonstrable, explainable reconciliation MVP: upload two CSVs, map
columns, run deterministic matching, review findings with evidence, and export
an audit CSV, backed by PostgreSQL and deployable with Docker.

## 2. Architecture decisions locked

- `crates/reconciliation-core` is pure Rust with no HTTP, database, filesystem,
  clock or environment dependencies.
- `apps/api` is an Axum adapter that owns multipart uploads, persistence,
  history, exports and OpenAPI.
- `apps/web` is a React/TypeScript presentation layer; it never recomputes
  matching.
- Money uses `rust_decimal` end to end; JSON and TypeScript treat amounts as
  strings.
- Matching is deterministic and explainable; reference-less payments are never
  auto-approved.
- Currencies are exact ISO codes. MYR is the default display currency; USD,
  EUR, INR and GBP are supported. Amounts are grouped per currency and never
  converted or summed across currencies.
- Home analytics are read-only aggregates over persisted results. A
  result-level currency column keeps status/activity/exposure counts isolated;
  the charts use sparse buckets and no fabricated percentages.
- No LLM in the MVP (ADR-0004).

## 3. Phase 0 — Repository and engineering foundations

| Task | Status | Evidence |
| --- | --- | --- |
| Verify private GitHub repository ownership | Complete | `akashkko/reconly`, private, owner type `User` |
| Monorepo structure and Cargo workspace | Complete | `Cargo.toml`, `apps/`, `crates/`, `migrations/` |
| Governance documents | Complete | `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `SECURITY.md` |
| Product/architecture/ADR/testing docs | Complete | `docs/` |
| Docker, Compose, CI | Complete | `Dockerfile`, `docker-compose.yml`, `.github/workflows/ci.yml` |
| Toolchain and local setup | Complete | GNU Rust toolchain verified; commands documented |

**Exit criteria:** a contributor can run the stack, tests and CI configuration
from the documentation. Met.

## 4. Phase 1 — Rust reconciliation engine

| Task | Status |
| --- | --- |
| Financial models and status/criteria/report types | Complete |
| Reference, supplier, currency and whitespace normalisation | Complete |
| CSV import with column mapping, date formats, validation and row limits | Complete |
| Duplicate invoice and duplicate payment detection | Complete |
| Reference-first matching with supplier disambiguation | Complete |
| Currency → supplier → amount → date discrepancy classification | Complete |
| Reference-less payment safety (ambiguous, never auto-matched) | Complete |
| Missing/unmatched reporting and per-currency summary | Complete |
| Unit, integration and property tests | Complete |

**Exit criteria:** all statuses covered, decimal exactness proven, no amount-only
matching, Clippy and tests green. Met.

## 5. Phase 2 — API and database

| Task | Status |
| --- | --- |
| Axum application, config, error envelope, CORS, health | Complete |
| PostgreSQL schema and embedded SQLx migrations | Complete |
| Multipart imports with type/size/row limits and row errors | Complete |
| Atomic import persistence | Complete |
| Reconciliation creation using the core engine | Complete |
| Report persistence with result snapshots | Complete |
| History list, detail and CSV export | Complete |
| Formula-injection escaping | Complete |
| OpenAPI/Swagger | Complete |
| `sqlx::test` API integration suite | Complete |

**Exit criteria:** every contracted endpoint implemented; invalid imports persist
nothing; export/validation/history tested. Met.

## 6. Phase 3 — Frontend dashboard

| Task | Status |
| --- | --- |
| Vite/React/TypeScript/Tailwind application | Complete |
| Design system, tokens, typography and components | Complete |
| Overview, upload/mapping, configure/run, result review | Complete |
| History, detail, filters, search and review-only toggle | Complete |
| Criteria/evidence explanation and record inspection | Complete |
| Export action and error/empty/loading states | Complete |
| Responsive desktop/tablet/mobile layouts | Complete |
| Strict typecheck, component tests and production build | Complete |
| Manual browser walkthrough of critical path | Complete |

**Exit criteria:** upload → map → reconcile → review → export → history works
against the real API, with readable explanations and responsive layouts. Met.

## 7. Phase 4 — Hardening and release (current)

| Task | Status | Notes |
| --- | --- | --- |
| Financial correctness review | Complete | Decimal arithmetic; per-currency totals; exact display formatting |
| Malformed CSV and edge-case tests | Complete | Row-level errors, limits, duplicates, ambiguity |
| Accessibility and interaction states | Complete | Labels, focus rings, live status text, skeletons |
| Docker image and Compose stack | Complete | API/web healthy, both non-root, healthchecks |
| CI gates | Complete | fmt, Clippy, Rust/API tests, frontend tests/build, Docker builds, E2E |
| Documentation and changelog | Complete | README, docs, changelog updated |
| Browser E2E automation | Complete | Playwright critical path green against Compose |
| Local backup/restore drill | Complete | Row counts verified in an isolated database |
| Render/Neon/Vercel deployment | Complete | Authenticated deployment live; Clerk production instance remains a follow-up |
| Hosted backup restore | Outstanding | Requires hosting environment |
| Tagged v0.1.0 release | Outstanding | After deployment and hosted-backup gate |

**Exit criteria:** all Must requirements met, critical E2E green, no secrets or
generated artefacts committed, deployment reproducible, release tagged.

## 8. Verification commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test --workspace
npm --prefix apps/web run typecheck
npm --prefix apps/web run test:run
npm --prefix apps/web run test:e2e
npm --prefix apps/web run build
docker compose config
bash scripts/restore-drill.sh
```

## 9. Scope guardrails

Authentication and organization multi-tenancy are now implemented under
ADR-0005. Do not change the tenancy model or add bank/ERP integrations, OCR,
payment execution, microservices, Kubernetes, queues, LLM features, FX
conversion or floating-point money without an accepted ADR and explicit scope
trade-off.
