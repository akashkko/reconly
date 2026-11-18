# Reconly — Product Requirements Document (MVP v0.1.0)

| Field | Value |
| --- | --- |
| Product | Reconly |
| Document status | Active — MVP scope |
| Owner | Product / Architecture |
| Last updated | 2026-11-18 |
| Related documents | [Requirements](requirements.md) · [User stories](user-stories.md) · [Architecture](../architecture/architecture.md) · [Roadmap](../planning/roadmap.md) |

## 1. Vision

Reconly gives small and medium-sized businesses a fast, trustworthy answer to a
narrow question: *do the supplier invoices we recorded agree with the payments
we made, and if not, exactly why?*

A user uploads two CSV exports — supplier invoices and payments — and receives a
deterministic, explainable reconciliation report. Every finding names the
records involved, the criteria that were checked, and whether a human must
review it. Nothing is silently approved, and no match is made on amount alone.

Reconly is a reconciliation tool. It is **not** an accounting system, ERP, bank
integration or payment product, and the MVP does not attempt to become one.

## 2. Problem statement

SMB finance teams typically reconcile supplier invoices and payments in
spreadsheets. This produces three recurring problems:

1. **Duplicate payments.** The same invoice is paid twice, or a payment file
   contains the same payment twice. Manual lookups miss these, and the loss is
   real cash.
2. **Unexplained variances.** An amount, date, supplier or currency differs
   between the invoice and the payment, but the spreadsheet shows only a
   mismatch — not which criterion failed or by how much.
3. **Unreviewable history.** Reconciliations are ad-hoc files on someone's
   laptop. There is no consistent record of what was checked, when, with which
   configuration, or what required attention.

Existing reconciliation software is priced and scoped for finance departments
with ERP integrations. SMBs need a smaller product that works with the CSV
exports they already have.

## 3. Target customers

| Segment | Description | Primary need |
| --- | --- | --- |
| Primary | SMBs with 5–200 employees and a part-time or single finance administrator | Reconcile supplier invoices to payments without spreadsheets |
| Secondary | Bookkeepers and fractional CFOs servicing several small clients | Fast, repeatable checks and an exportable evidence trail |
| Buyer | Owner, operations manager or finance lead | Low cost, low setup, no integration project |

**Assumed user capabilities:** can export CSV from their accounting or banking
tool, understands invoice/payment concepts, and can interpret a discrepancy
report. No technical or accounting-system administration is assumed.

## 4. Product principles

1. **Explainable before clever.** Every result carries status, criteria
   evidence, explanation and `review_required`.
2. **Deterministic.** Same inputs and configuration produce the same output,
   in the same order. No randomness, heuristics or time-dependent behaviour.
3. **Precision is non-negotiable.** All money is exact decimal arithmetic; no
   floating point anywhere in the stack.
4. **Human authority.** The tool flags and explains; it never approves a
   payment or resolves a discrepancy on the user's behalf.
5. **Small surface.** A focused CSV workflow, not a platform. Scope is
   protected by explicit exclusions.

## 5. Functional requirements summary

Detailed, numbered requirements with acceptance criteria live in
[requirements.md](requirements.md).

| Capability | MVP behaviour | Requirement group |
| --- | --- | --- |
| Invoice CSV upload | Multipart upload with type, size and row limits; row-level validation | FR-001, FR-003, FR-006 |
| Payment CSV upload | Same pipeline with payment-specific columns | FR-002, FR-003, FR-006 |
| Column mapping | Canonical headers by default; explicit JSON mapping and date format optional | FR-004, FR-005 |
| Normalisation | Whitespace, references, supplier legal suffixes, currency casing | FR-007 |
| Reconciliation run | Two import IDs plus date window and amount tolerance | FR-009, FR-010 |
| Duplicate detection | Duplicate invoices and duplicate payments flagged for review | FR-011, FR-012 |
| Reference matching | Normalised invoice reference, supplier disambiguation | FR-013 |
| Discrepancy classification | Currency, supplier, amount, date — in that priority order | FR-015 |
| Reference-less payments | Never auto-matched; unique candidate is ambiguous | FR-014 |
| Missing payments | Unconsumed invoices reported | FR-016 |
| Explainability | Criteria and explanation on every result | FR-017 |
| Summary | Counts per status, review count, matched amount, variance total | FR-018 |
| History | List and detail of past reconciliation runs | FR-020, FR-021 |
| Export | CSV with the same results and formula-injection escaping | FR-023, FR-024 |
| Frontend workflow | Upload, map, run, review, history, export | FR-025 to FR-030 |
| Operations | Health endpoint, OpenAPI, sample data | FR-031 to FR-033 |

## 6. Non-functional requirements summary

| Area | MVP commitment |
| --- | --- |
| Financial precision | `rust_decimal::Decimal` end to end; API decimal strings; DB `NUMERIC(18,2)` |
| Performance | 10,000-row imports and a 10,000 × 10,000 reconciliation within documented targets on a small instance |
| Security | Clerk authentication; organization-scoped fixed roles; restricted CORS; upload limits; parameterised SQL; no financial data in logs; export injection escaping |
| Reliability | Health check, idempotent migrations, atomic imports (no partial persistence on validation errors) |
| Maintainability | `web → API → core` dependency rule; core has no HTTP or database code |
| Accessibility | Keyboard-operable core workflow; labelled controls; WCAG 2.1 AA target |
| Cost | Deployable within free tiers for demo purposes |

Full statements and acceptance criteria: [requirements.md](requirements.md)
(NFR-001 to NFR-021).

## 7. MVP scope

### 7.1 In scope

- Uploading invoice and payment CSV files up to 10 MB and 10,000 data rows.
- Uploading invoice and payment PDFs with reviewed text/OCR extraction.
- Canonical column headers plus optional user-supplied column mapping and date
  format.
- Deterministic matching with the seven-rule decision order defined in
  [ADR-0002](../decisions/ADR-0002-reconciliation-engine.md).
- Ten result statuses, each with criteria, explanation and review flag.
- Reconciliation configuration: date window 0–365 days (default 7) and amount
  tolerance 0–2 decimal places (default 0.00).
- Persisted reconciliation history and detail views.
- CSV export with spreadsheet formula-injection protection.
- Monthly matched and unmatched value analytics by currency.
- Authenticated, organization-scoped web dashboard and REST API, with Clerk
  sign-in and five fixed roles.
- Docker-based local development, health endpoint and OpenAPI description.

### 7.2 Explicitly out of scope

| Excluded | Why |
| --- | --- |
| Accounting, ERP or bank integrations | Requires vendor-specific connectors and credentials; not needed to prove the reconciliation workflow |
| Bank APIs and automatic statement feeds | Expands scope into connectivity and consent management |
| Payment execution or approval | Reconly is not a payment product and must not move money |
| LLM/AI features | Deterministic explainability first; see [ADR-0004](../decisions/ADR-0004-ai-integration.md) for the future advisory boundary |
| Microservices, Kubernetes, queues, distributed processing | A single API and database comfortably handle the MVP workload |
| Scheduled/automated runs | Manual, user-initiated reconciliation is sufficient for the MVP |
| Multi-currency conversion | Currencies are compared exactly; no FX rates are applied |
| Editing imported records or results | The report is an immutable evidence record; corrections happen at the source |

## 8. Primary user journey

1. **Upload** the invoice CSV and the payment CSV (separately, each with a
   `kind`).
2. **Map columns** if headers are non-canonical, and choose a date format if
   the automatic formats do not apply.
3. **Run reconciliation** with a date window and amount tolerance.
4. **Review** the summary and each result: matched, discrepancies, duplicates,
   missing/unmatched payments and ambiguous matches.
5. **Export** the report to CSV for records or follow-up.

A failed import is corrected at the source and re-uploaded; a reconciliation
with findings is reviewed, not edited in place.

## 9. Success metrics

These are release and validation targets, not measured results.

| Metric | Target | How verified |
| --- | --- | --- |
| Time to first completed reconciliation | ≤ 10 minutes using sample data | Moderated walkthrough in Phase 4 |
| Explainability coverage | 100% of results include status, criteria, explanation and review flag | Engine tests and API contract tests |
| Amount-only matches | 0, by design | Property tests and invariant checks |
| Import error clarity | 100% of invalid rows reported with row, field and message; no partial persistence | CSV integration tests and API tests |
| Export fidelity | Every displayed result exported with the same status and variance | API/export tests and manual comparison |
| Determinism | Repeated runs on identical input produce identical ordering and output | Engine property tests and regression fixtures |
| Free-tier viability | Demo deployable at $0 hosting cost | Deployment verification in Phase 4 |

## 10. Assumptions and dependencies

- Users can produce invoice and payment CSVs with the required fields.
- Invoice numbers are meaningful and stable enough to use as a reference key.
- Payment files may omit an invoice reference; the product must handle this
  safely rather than guess.
- Users sign in through Clerk and work within an organization; membership and
  role checks scope financial data.
- Hosting free tiers are sufficient for demonstration and low-volume use.
- The Rust engine, not the frontend, is the single source of matching truth.

## 11. Risks and mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Users expect bank/ERP integration | Scope creep, disappointment | Explicit positioning and in-product scope copy; roadmap treats integrations as post-MVP |
| Poor source data (missing references, inconsistent suppliers) | More manual review | Explainable statuses, ambiguous-match handling, mapping controls |
| False confidence in "matched" | Missed fraud or error | Criteria evidence exported; matches never based on amount alone |
| Clerk misconfiguration or development instance exposed publicly | Access or identity risk | Verify production keys, authorized parties, webhook secret and organization mapping before real use |
| Free-tier limits (sleep, storage, connection caps) | Demo downtime | Health checks, cold-start guidance, upgrade path documented |
| Solo developer bandwidth (5–10 h/week) | Delayed release | Phase gates, smaller scope, no speculative features |

## 12. Release criteria (v0.1.0)

- All Must requirements in [requirements.md](requirements.md) for Phases 0–4
  are implemented and verified.
- The 49 existing core tests remain green; API, frontend and E2E tests defined
  in [testing-strategy.md](../testing/testing-strategy.md) pass in CI.
- The API contract in [api-contract.md](../architecture/api-contract.md) is
  implemented without deviation.
- A new user can complete the journey in section 8 using `sample-data/` after
  signing in and creating or joining an organization.
- Deployment guide steps are reproducible on Render, Neon and Vercel.
- No secrets, production financial data or generated artefacts are committed.

## 13. Future enhancements (post-MVP, not committed)

- Optional AI advisory layer for explanation summaries and review questions,
  under the constraints of [ADR-0004](../decisions/ADR-0004-ai-integration.md).
- Advanced authentication and enterprise identity (SSO, SCIM, custom IdPs).
- Organization audit export and richer identity display in history.
- Scheduled reconciliations and saved matching profiles.
- Bank/ERP connectors and automated ingestion.
- Configurable matching rules per organisation (still deterministic and
  explainable).
- FX-aware comparison with explicit rate source and audit trail.

## 14. Glossary

| Term | Meaning |
| --- | --- |
| Import batch | One uploaded CSV of invoices or payments, with metadata |
| Invoice reference | The invoice number quoted on a payment; primary matching key |
| Ambiguous match | A plausible candidate that cannot be auto-approved; requires review |
| Date window | Maximum absolute day difference between invoice and payment dates |
| Amount tolerance | Maximum absolute amount difference accepted as a match |
| Criteria | The boolean/numeric evidence recorded for each result |
| Review required | Flag indicating a human must inspect the result |

## 15. Document map

- Requirements: [requirements.md](requirements.md)
- User stories: [user-stories.md](user-stories.md)
- Architecture: [architecture.md](../architecture/architecture.md) ·
  [system-context.md](../architecture/system-context.md) ·
  [data-flow.md](../architecture/data-flow.md) ·
  [database-design.md](../architecture/database-design.md)
- Decisions: [ADR-0001](../decisions/ADR-0001-technology-stack.md) ·
  [ADR-0002](../decisions/ADR-0002-reconciliation-engine.md) ·
  [ADR-0003](../decisions/ADR-0003-financial-precision.md) ·
  [ADR-0004](../decisions/ADR-0004-ai-integration.md)
- Testing: [testing-strategy.md](../testing/testing-strategy.md) ·
  [test-cases.md](../testing/test-cases.md)
- Delivery: [deployment-guide.md](../deployment/deployment-guide.md) ·
  [roadmap.md](../planning/roadmap.md)
