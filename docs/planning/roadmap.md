# Reconly — Roadmap

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 |
| Last updated | 2026-11-18 |
| Capacity | Solo developer, 5–10 hours per week |
| Related | [PRD](../product/PRD.md) · [Requirements](../product/requirements.md) · [User stories](../product/user-stories.md) · [Deployment guide](../deployment/deployment-guide.md) · [Task tracker](task-tracker.md) |

## 1. Current position

Phases 0–3 are complete and Phase 4 is in progress. The repository contains:

- A tested, pure Rust reconciliation engine (49 tests including property tests).
- An Axum/PostgreSQL API with integration tests, OpenAPI, analytics and CSV export.
- A responsive React dashboard with a full design-system pass and a committed
  Playwright critical-path suite.
- MYR-first multi-currency handling for MYR, USD, EUR, INR and GBP, with no FX
  conversion and per-currency totals.
- Docker, Compose, CI, sample data and complete project documentation.

Remaining release work is a hosted backup restore and tagging. Hosted
deployment, browser E2E and the local PostgreSQL restore drill are complete.

## 2. Phase status

| Phase | Name | Status | Exit evidence |
| --- | --- | --- | --- |
| 0 | Repository and foundations | Complete | Private personal repo verified; workspace, docs, CI and tooling present |
| 1 | Rust reconciliation engine | Complete | 49 tests; all statuses, decimal invariants and safety rules covered |
| 2 | API and database | Complete | PostgreSQL integration suite covers all contracted endpoints including analytics/findings |
| 3 | Frontend | Complete | Frontend tests, typecheck/build, Home analytics and browser E2E |
| 4 | Hardening and release | In progress | Docker/CI/E2E/hosted deployment/docs complete; hosted backup restore and tag remain |

## 3. Phase 0 — Repository and foundations

**Delivered:** private `akashkko/reconly` repository owned by a personal account,
monorepo layout, Cargo workspace, migrations, sample data, AGENTS/CLAUDE
governance, product/architecture/ADR/testing docs, Docker, Compose, CI and
environment template.

**Exit:** a contributor can start the stack and run the verification commands
from the README. Met.

## 4. Phase 1 — Rust reconciliation engine

**Delivered:** financial models, normalisation, CSV import and mapping,
duplicate detection, reference-first matching, supplier disambiguation,
amount/date/currency/supplier discrepancies, reference-less safety, missing and
unmatched reporting, per-currency summaries and explainable criteria.

**Exit:** all statuses represented; amount-only matching impossible; property
tests cover boundaries; Clippy and rustfmt clean. Met.

## 5. Phase 2 — API and database

**Delivered:** Axum service, config, error envelope, CORS, tracing, health,
multipart imports with limits, atomic persistence, reconciliation creation,
history/detail, CSV export with formula-injection escaping, OpenAPI/Swagger,
SQLx migrations and PostgreSQL integration tests.

**Exit:** every endpoint in the API contract is implemented and tested. Met.

## 6. Phase 3 — Frontend

**Delivered:** React/TypeScript/Vite/Tailwind dashboard with a restrained fintech
design system; overview, upload/mapping, settings, results, detail, history and
export; filters/search/review-only; expandable criteria evidence; loading,
empty, error and success states; responsive layouts.

**Exit:** critical workflow works against the real API; strict typecheck,
component tests and production build pass. Met.

## 7. Phase 4 — Hardening and release v0.1.0

**Complete:** financial correctness review, malformed/edge-case coverage,
accessibility and interaction states, Docker images, Compose stack, CI gates,
documentation and changelog.

**Outstanding:**

| Deliverable | Status | Next action |
| --- | --- | --- |
| Automated Playwright E2E | Complete | Committed and green against the Compose stack |
| Render/Neon API/database deployment | Complete | Live with Clerk authentication |
| Vercel frontend deployment | Complete | Live at `https://reconly-mu.vercel.app` |
| Local PostgreSQL restore drill | Complete | Row-count verified against an isolated database |
| Hosted backup restore | Outstanding | Run against the hosting database |
| `v0.1.0` release tag | Outstanding | After the gates above |

## 8. Release criteria (v0.1.0)

- [ ] All Must user stories implemented.
- [ ] API contract implemented without deviation.
- [x] Core, API and frontend suites green locally.
- [x] `cargo fmt --check`, Clippy `-D warnings`, typecheck, tests and build pass.
- [x] Sample-data walkthrough completes in under 10 minutes.
- [x] Export opens safely in a spreadsheet (formula escaping tested).
- [x] Render/Neon and Vercel deployment verified; `/health` and `/ready` monitored.
- [x] Local backup created and restore tested; hosted restore remains.
- [x] Security checklist complete, including Clerk authentication and organization tenancy.
- [x] Docs, changelog and progress log updated.
- [ ] Tagged release published.

## 9. Risks and mitigations

| Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| Solo bandwidth slips | Medium | Medium | Protect Must scope; defer E2E/deployment to next session |
| Free-tier cold starts / limits | Medium | Low | Warm before demos; document upgrade path |
| Users expect fuzzy or FX matching | Medium | Medium | Explicit deterministic copy; ADR-0002/ADR-0003 boundaries |
| Large-file matching cost | Medium | Medium | 10,000-row cap; reference indexing; measure in hardening |
| Deployment/CORS misconfiguration | Medium | Low | Exact origins; post-deploy smoke test |
| Scope creep toward auth/ERP/AI | Medium | High | ADR required for any expansion |

## 10. Scope guardrails

Until v0.1.0 ships:

- Authentication, roles and organization multi-tenancy are implemented in
  Phase 4 under ADR-0005.
- No bank APIs, accounting/ERP integrations, OCR or payment execution.
- No LLM/AI features; ADR-0004 is a future boundary only.
- No microservices, Kubernetes, queues or distributed processing.
- No FX conversion in the MVP.
- No floating point for money.
- No matching-rule change without tests and a documented decision.

## 11. Next steps

1. Keep the Render API, Neon database and Vercel dashboard deployed with Clerk
   authentication and organization tenancy.
2. Execute the deployed E2E/smoke test with synthetic data.
3. Create and restore a hosted backup; rehearse rollback.
4. Tag and publish `v0.1.0`.
