# Reconly — Phase 2 Pre-Release Engineering Audit

| Field | Value |
| --- | --- |
| Audit date | 2026-11-12 |
| Branch | `feature/phase-2-audit-hardening` |
| Audited commit | `45143b8` |
| Scope | Rust core, API/database, frontend, infrastructure, tests |
| Method | Five independent read-only sub-agent audits + lead verification |
| Verdict | **Not ready for a public v0.1.0 deployment.** Private/synthetic-data demo is viable after the Critical/High remediation below. |

## 1. Executive summary

The codebase has a strong foundation: a pure deterministic engine, exact
`Decimal` monetary types, parameterised SQL, transactional writes, explainable
results, upload limits, a responsive UI, Docker Compose, and CI. The existing
suites pass (33 core tests, 9 API integration tests, 46 frontend tests).

The audit nevertheless found release blockers:

- **Silent financial corruption** in CSV amount parsing: `"1,50"` becomes
  `150.00` because all commas/spaces are deleted before parsing.
- **A reachable `Decimal` overflow panic** during summary aggregation.
- **Order-dependent invoice consumption** that can block a later exact-reference
  match and then give a false “already matched” explanation.
- **Unauthenticated O(n²) reconciliation work** executed on async worker
  threads, enabling CPU exhaustion.
- **A frontend upload race** that can attach an old import ID to a replaced
  file/mapping.
- **Cross-currency variance displayed as a single-currency delta**.
- **CORS and deployment-contract mismatches** that break the documented
  Vercel→Railway path.
- **No tested backup/restore** and no automated browser E2E gate.

The no-authentication model is an accepted MVP limitation. It is only safe for
a private network or behind an authenticating edge proxy; CORS is not access
control.

## 2. Method and limitations

- Each domain was audited independently by a read-only sub-agent. The lead then
  verified the Critical/High items against the code and ran non-mutating
  runtime probes.
- No source, test, config, database, container or git state was changed during
  the audit.
- Line numbers refer to the audited commit; they may shift during remediation.
- Findings marked **Suspected** need reproduction before being treated as
  defects. Findings marked **Accepted limitation** are scope decisions, not
  regressions.

## 3. Confirmed findings summary

### Critical

| ID | Domain | Finding | Evidence |
| --- | --- | --- | --- |
| C-01 | Core/API | Amount parser deletes every comma/space, so locale-style `1,50` parses as `150.00` with no error. | `crates/reconciliation-core/src/csv_import.rs:503-521` |
| C-02 | Deployment | No authentication/authorisation; public exposure grants full read/write/export of financial data. | `apps/api/src/lib.rs:75-99`, `SECURITY.md:23-26`; accepted scope limitation |

### High

| ID | Domain | Finding | Evidence |
| --- | --- | --- | --- |
| H-01 | Core | Unchecked `Decimal` aggregation can panic on accepted inputs. | `crates/reconciliation-core/src/engine.rs:535-568`; `csv_import.rs:512-521` has no magnitude cap |
| H-02 | Core | An ambiguous/mismatched payment consumes an invoice before a later exact match; the later `unmatched_payment` explanation says “already matched” even when it was only ambiguously linked. | `engine.rs:250-299`, `361-362` |
| H-03 | Core/API | Reference-less matching is O(payments × invoices) with repeated supplier normalisation; reconciliation runs synchronously on Tokio workers. | `engine.rs:342-358`; `apps/api/src/routes/reconciliations.rs:70-72` |
| H-04 | Infra | API reads `CORS_ORIGIN` while the deployment guide mandates `CORS_ALLOWED_ORIGINS`; invalid values silently fall back to localhost. | `apps/api/src/config.rs:26`; `apps/api/src/lib.rs:65-72`; `docs/deployment/deployment-guide.md:46,120,187` |
| H-05 | Infra | Deployment guide is stale: points at non-existent `apps/api/Dockerfile`, says Compose/CI are absent, and mandates a `sqlx migrate run` step the runtime image cannot execute. | `docs/deployment/deployment-guide.md:9-13,143-152,180,193`; root `Dockerfile`; `apps/api/src/main.rs:27` |
| H-06 | Infra | PostgreSQL backup/restore is documented only, never tested or automated; the documented `--clean` restore can target the live database. | `docs/deployment/deployment-guide.md:266-280`; task tracker/roadmap list it outstanding |
| H-07 | Frontend | Upload requests have no token/cancellation; a stale response can overwrite state after the file/mapping changes, causing reconciliation against the wrong import ID. | `apps/web/src/hooks/useCsvImport.ts:78-131`; `FileMappingCard.tsx:63-65` |
| H-08 | Frontend | Cross-currency variance is rendered as a currency delta (e.g. `Δ RM 300.00` for USD vs MYR) without checking `currency_matched`. | `apps/web/src/components/ResultsTable.tsx:55-71`; `CriteriaChips.tsx:44-45` |
| H-09 | Testing | No automated browser E2E for upload → mapping → reconcile → review → currency filter → export; CI has no runtime/E2E gate. | `.github/workflows/ci.yml`; no Playwright config/dependency |

### Medium

| ID | Domain | Finding | Evidence |
| --- | --- | --- | --- |
| M-01 | Core | Optional mapping fields are omitted from duplicate-column validation, so two logical fields can map to the same CSV column. | `csv_import.rs:96-102,134-139` |
| M-02 | Core/API | Currency validation accepts any three letters, contradicting the supported MYR/USD/EUR/INR/GBP contract. | `normalize.rs:58-66`; `docs/architecture/api-contract.md:177-179` |
| M-03 | API | Structural CSV/mapping failures return 400 `invalid_request` although the contract says 422 `validation_failed`. | `apps/api/src/error.rs:119-135`; `docs/architecture/api-contract.md:56-58` |
| M-04 | API | Axum `Json`/`Multipart`/`Path` rejections bypass the JSON error envelope and expose framework text. | Runtime probe: invalid JSON → 422 `text/plain`; invalid UUID → 400 `text/plain` |
| M-05 | API/DB | Oversized amounts and NUL/control text reach database constraints and become 500 `database_error` instead of validated 4xx responses. | `csv_import.rs:503-521`; `migrations/0001_initial.sql:18,34,47`; `error.rs:113-117` |
| M-06 | API/Infra | `/health` is liveness-only; no `/ready`, no graceful shutdown, no API/web healthchecks, no restart policy. | `routes/mod.rs:14-18`; `main.rs:36-39`; `docker-compose.yml:12-38` |
| M-07 | Infra | PostgreSQL is published on all interfaces with default dev credentials; web container runs as root. | `docker-compose.yml:4-22`; `apps/web/Dockerfile:11-16`; runtime `id` → root |
| M-08 | Frontend | `variance_by_currency` is never shown; per-status counts are grouped, so FR-027’s variance/status summary is incomplete. | `apps/web/src/components/SummaryCards.tsx:42-105`; `types.ts:107` |
| M-09 | Frontend | API client has no timeout/abort; a stalled request leaves skeletons/spinners indefinitely. | `apps/web/src/lib/api.ts:97-123` |
| M-10 | Frontend | Fuzzy auto-mapping can map an `Invoice Date` column to the `invoice_reference` matching key. | `apps/web/src/lib/csv.ts:150-165,192-209,307-333` |
| M-11 | Frontend | Run/upload validation errors are not announced/associated; mobile navigation dialog lacks focus trap/Escape handling. | `NewReconciliationPage.tsx:304-310`; `FileMappingCard.tsx:252-266`; `AppShell.tsx:76-101` |
| M-12 | Frontend | Monetary strings are coerced with `Number()` for sorting/zero checks, violating exact-string policy. | `format.ts:107`; `ResultsTable.tsx:60` |
| M-13 | API/Infra | One insert per CSV row and unbounded text/filename lengths; large imports are slow and storage-heavy. | `apps/api/src/routes/imports.rs:216-286`; `migrations/0001_initial.sql` |
| M-14 | CI | Docker job builds images but never starts the stack; no runtime smoke, E2E, coverage, `--locked`, or vulnerability gate. | `.github/workflows/ci.yml:61-67` |

### Low / hardening backlog

| ID | Finding |
| --- | --- |
| L-01 | Duplicate normalized CSV headers are silently first-win (`csv_import.rs:349-355`). |
| L-02 | Criteria booleans are fabricated `true` on missing/duplicate results (`engine.rs:52-95,161-168`). |
| L-03 | A structural CSV record error aborts the import and discards earlier row diagnostics (`csv_import.rs:165-166,275-276`). |
| L-04 | Core trusts caller-supplied `max_rows`; no absolute cap (`csv_import.rs:14,168`). |
| L-05 | Unknown JSON/mapping fields are silently ignored (typos change behaviour) (`dto.rs:32-40`). |
| L-06 | Upload MIME checks are permissive (`text/plain`, octet-stream) (`imports.rs:90-96,152-167`). |
| L-07 | Missing DB checks for status allow-list, positive `source_row`, distinct import IDs (`migrations/0001_initial.sql`). |
| L-08 | CORS supports one origin, accepts `*`/invalid values without failing startup (`config.rs:25-26`, `lib.rs:65-68`). |
| L-09 | Formula escaping omits LF and leading whitespace/BOM (`reconciliations.rs:439-447`). |
| L-10 | Detail header/results are read without a shared snapshot; import kind check/load has a TOCTOU window (`db.rs:147-173`; `reconciliations.rs:55-72`). |
| L-11 | Web image runs as root; `.env` files are not excluded from Docker build contexts. |
| L-12 | nginx upload limit is hardcoded `12m`; changing `MAX_UPLOAD_BYTES` can drift. |
| L-13 | SPA fallback returns 200 HTML for missing assets; no immutable asset caching. |
| L-14 | CI lacks explicit `permissions`, timeouts, SHA-pinned actions and dependency scanning. |
| L-15 | Base images/toolchain are not digest-pinned; no SBOM/CVE scan. |
| L-16 | Export failure has no in-app feedback; anchor navigates to the error body. |
| L-17 | Findings table renders up to 10,000 rows without pagination/virtualisation. |
| L-18 | Desktop tables scroll horizontally at 1024–1200px. |
| L-19 | No `<noscript>` fallback; duplicate CSV headers can produce duplicate React keys. |
| L-20 | Currency totals beyond the first two are tooltip-only on the dashboard. |
| L-21 | Currency selector’s accessible name omits the current currency; focus always starts on the first option. |
| L-22 | “N matched invoices” under a selected currency is the run-wide count. |
| L-23 | Default currency falls back to the first available when MYR is absent; requirement says MYR default. |
| L-24 | Docs test counts (31 vs 33) and TC status-code expectations (422 vs 400) have drifted. |

### Suspected / needs reproduction

- Formula-injection edge cases involving leading whitespace, LF, BOM or
  zero-width characters (`reconciliations.rs:439-447`).
- `source_row` semantics with blank lines/quoted embedded newlines.
- Duplicate-payment chaining across a multi-week window.
- Non-transactional detail reads under direct database deletion.
- API response shape drift is not validated at runtime in the frontend.

## 4. Critical/High detail

### C-01 — Silent amount corruption

`parse_amount` removes **all** commas and whitespace before `Decimal::from_str`:

```rust
let cleaned: String = value.chars()
    .filter(|ch| !ch.is_whitespace() && *ch != ',')
    .collect();
```

`"1,50"` → `"150"`; `"1 200,50"` → `"120050"`. The import succeeds and the
wrong amount is persisted and reconciled. This affects matched values,
variance, matching status and exports.

**Required fix:** validate the numeric grammar before parsing. Accept plain
decimals and well-formed thousands grouping only; reject ambiguous comma
decimals/grouping. Add table-driven tests for valid and invalid forms. Enforce
the `NUMERIC(18,2)` magnitude ceiling at the same boundary.

### H-01 — Decimal overflow panic

Summary aggregation uses `+=` on `rust_decimal::Decimal`, which panics on
overflow. `parse_amount` accepts values up to `Decimal::MAX`, while PostgreSQL
only accepts `NUMERIC(18,2)` (16 integer digits). A two-row CSV with very large
positive amounts can panic during aggregation. The same unguarded path exists
for variance accumulation.

**Required fix:** cap imported amounts and tolerance at the database limit, and
use checked decimal addition/subtraction with a typed `CoreError` instead of
panicking.

### H-02 — Invoice consumption/order and false explanation

An ambiguous or supplier-mismatched payment consumes the invoice before its
outcome is known. A later exact-reference payment then cannot use it, and the
report says the invoice “has already been matched or is a duplicate” even when
it was only ambiguously linked. Payment order changes the result.

**Required fix:** deterministically prioritise exact-reference/exact-supplier
matches, avoid consuming on ambiguous/mismatched outcomes, and word the
unmatched explanation from the actual consumption reason. Add tests for the
reported scenarios and preserve deterministic result ordering.

### H-03 — O(n²) reference-less matching and async blocking

For every reference-less payment, the engine scans every invoice and recomputes
supplier normalisation on both sides. At the 10,000-row limit this is up to
100M comparisons plus allocations. The reconciliation handler calls this
directly on a Tokio worker, as do CSV parsing and export.

**Required fix:** precompute normalized suppliers once; index invoices by
supplier/currency (and amount where safe); keep exact-reference matching fast.
Move CPU-heavy parse/reconcile/export work to `spawn_blocking` and add a bounded
heavy-work semaphore so a single unauthenticated request cannot starve health
checks. Document that rate limiting/edge auth remain deployment requirements.

### H-04 — CORS environment contract mismatch

The code reads `CORS_ORIGIN`; the deployment guide, `.env.example` guidance and
README have diverged. Following the guide leaves the API pinned to a localhost
origin, so the Vercel frontend cannot call it. Invalid values silently fall
back instead of failing startup.

**Required fix:** support a validated comma-separated
`CORS_ALLOWED_ORIGINS`, reject `*`, fail startup on invalid origins, update
Compose/.env/README/guide, and add allowed/disallowed preflight tests.

### H-05 — Stale deployment instructions

The guide still describes the API/web as under construction, points Railway at
`apps/api/Dockerfile` (does not exist), omits the existing Compose web service,
and prescribes a `sqlx migrate run` release command although migrations are
embedded and run at API startup. A deployer following it cannot reproduce the
release.

**Required fix:** rewrite the deployment guide around the actual root
`Dockerfile`, Compose web service, startup migrations, Railway/Vercel envs,
health/readiness, and rollback. Add a deployment checklist.

### H-06 — Backup/restore is unproven

There is no committed backup/restore script, CI drill or restore rehearsal. The
guide’s restore command uses `--clean --if-exists` against `$env:DATABASE_URL`,
which can destroy a live schema if pointed at production.

**Required fix:** add versioned scripts with a separate
`RESTORE_DATABASE_URL`, a guard refusing to restore into the live database,
row-count verification, documented RPO/RTO/encryption/offsite retention, and a
real drill against an isolated database.

### H-07 — Frontend upload race

`uploadImport` awaits `createImport` and then unconditionally sets the batch.
Changing the mapping/date format/file resets the upload state but does not
invalidate the in-flight request. A stale response can become the import ID
used by the reconciliation while the UI shows a different file/mapping.

**Required fix:** request epoch/AbortController; ignore stale resolutions;
derive readiness from the uploaded batch identity and disable conflicting edits
while an upload is in flight. Add a regression test.

### H-08 — Cross-currency variance display

The engine intentionally reports currency mismatch and computes a numeric
difference, but frontend cards render that difference as a same-currency delta.
The summary correctly excludes cross-currency variance; the detail must too.

**Required fix:** show variance only when `criteria.currency_matched` is true;
otherwise show “not comparable” and never label it with a single currency.

### H-09 — No browser E2E/CI runtime gate

The critical workflow has no Playwright test. CI does not start the Compose
stack, so nginx proxying, startup migrations, upload limits, browser download
and currency switching are unverified between manual checks.

**Required fix:** add Playwright tests for upload → mapping → reconcile →
review → currency filter → export → history, run them against Compose in CI,
and add a container runtime smoke check.

## 5. Accepted limitations

### No authentication / multi-tenancy

This is an explicit MVP scope decision. It is **not** safe for public exposure.
Deployment must be private or behind an authenticating reverse proxy/edge
access layer (Cloudflare Access, OAuth proxy, VPN). CORS is browser policy, not
access control. Swagger UI should be disabled or protected in production.

### No FX conversion

Currencies are exact ISO codes and are never converted. The new currency
selector filters actual per-currency totals; it does not apply an exchange
rate. This is intentional and documented.

### No human-review persistence

Review flags are read-only in the MVP. There is no table for human decisions or
audit sign-off.

## 6. Test coverage gaps

- No Playwright E2E (the single largest release gap).
- Core: missing amount grammar cases, overflow, consumption/order,
  same-reference ambiguity/disambiguation, duplicate-payment matrix,
  determinism and matched-implies-all-criteria properties, exact boundary
  tests.
- API: missing framework-rejection envelope tests, CORS tests, exact 10 MB and
  10,000-row boundaries, malformed multipart, NUL/oversized values, duplicate
  mapping fields, structural CSV 422, history ordering/limit, export prefix
  matrix and `Content-Disposition`.
- Frontend: no page-level tests, no `useCsvImport` race test, no currency
  selector keyboard/default/unknown-currency tests, no mobile branch tests, no
  cross-currency variance suppression test, no export error test.
- CI: no E2E/runtime smoke, no coverage gate, no `--locked`, no vulnerability
  scan.

## 7. Deployment and recovery readiness

| Area | Verdict |
| --- | --- |
| Local Docker Compose | Operational for demo; no restart policies/health gating yet |
| Docker images | Build successfully; API runtime is non-root; web image is root |
| CI | Rust/frontend/build gates exist; no runtime/E2E/deploy gate |
| Railway/Vercel guide | Not executable as written (CORS, Dockerfile path, migrations) |
| Backup/restore | Documented only; not tested or automated |
| Security posture | Demo/private only; no auth or rate limiting |

## 8. Remediation order

1. C-01 amount grammar + H-01 checked aggregation/magnitude cap.
2. H-02 consumption/order + accurate explanations.
3. H-03 indexing/normalisation + `spawn_blocking` + bounded heavy work.
4. H-04 CORS contract, H-05 deployment guide, H-06 backup/restore scripts and
   drill.
5. H-07 upload race, H-08 currency variance, H-09 Playwright/CI.
6. Medium fixes: mapping conflicts, currency allowlist, structural 422,
   rejection envelopes, health/readiness/shutdown, DB exposure, variance/status
   summary, request timeout, fuzzy mapping, accessibility, exact-string sorting,
   zero-row/pagination and API input limits.
7. Low-priority hardening from the backlog as time permits.
8. Re-run all Rust/frontend tests, Clippy, formatting, typecheck, production
   build, Compose smoke, E2E and backup/restore drill; update docs and release
   notes.

## 9. Advisory

Do not tag `v0.1.0` until the Critical/High items and H-09 are resolved, the
backup/restore drill has passed, and a private/synthetic-data deployment has
been smoke-tested. The no-auth limitation must remain explicit in the release
notes and deployment checklist.

## 10. Remediation status (2026-11-12)

### Fixed and verified

- **C-01 / H-02 amount parsing:** strict decimal/thousands grammar; ambiguous
  comma/space forms, unsupported currencies and NUL text are rejected.
- **H-01 precision:** `NUMERIC(18,2)` magnitude caps and checked summary
  aggregation; no reachable overflow panic in the tested path.
- **H-02 consumption:** exact-reference/exact-supplier matches run first;
  ambiguous/mismatched results do not consume an invoice; unmatched
  explanations reflect the actual reason.
- **H-03 performance:** suppliers normalized once; reference-less matching uses
  supplier/currency buckets; reconciliation runs via `spawn_blocking`. No
  per-client rate limiting yet.
- **H-04 CORS:** validated comma-separated `CORS_ALLOWED_ORIGINS`; `*` rejected;
  allowed/disallowed origin tests added.
- **H-05 deployment guide:** root Dockerfile, Compose web service, startup
  migrations, `/ready`, corrected Railway/Vercel and public-access warning.
- **H-06 backup/restore:** scripts with a separate restore target and guard;
  local drill restored all five tables with matching row counts. Hosted restore
  remains outstanding.
- **H-07 upload race:** upload epochs ignore stale responses; regression test
  added.
- **H-08 cross-currency variance:** suppressed unless `currency_matched`; test
  added.
- **H-09 E2E/CI:** Playwright critical path committed and green locally/against
  Compose; CI job added.
- **Medium:** optional mapping conflicts, currency allow-list, structural CSV
  422, JSON/Path/Multipart rejection envelopes, amount/NUL validation,
  `/ready`/graceful shutdown/healthchecks, loopback DB port, non-root nginx,
  variance display and exact-string currency sorting.
- **Low:** duplicate normalized headers, hard row cap, DB status/currency/source
  checks, `.env` Docker ignores, nginx asset caching, CI permissions/timeouts.

### Remaining risks

- No authentication or rate limiting. Public deployment must use an
  authenticating edge proxy and synthetic data.
- Hosted Railway/Vercel deployment and hosted restore drill are not executed.
- Body-limit rejections (413) still use a plain framework response rather than
  the JSON envelope.
- CSV import parsing/export remain synchronous; only reconciliation is moved to
  a blocking task.
- Fuzzy auto-mapping, request timeouts, detail-page accessibility, result
  pagination, N+1 inserts, CSV formula whitespace/BOM edge cases and dependency
  digest/CVE scanning remain backlog items.
- The MVP is single-instance and has no human-review persistence.
