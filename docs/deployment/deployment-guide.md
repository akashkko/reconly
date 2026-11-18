# Reconly — Deployment Guide

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 target procedure |
| Last updated | 2026-11-18 |
| Related | [Architecture](../architecture/architecture.md) · [CI/testing](../testing/testing-strategy.md) · [Roadmap](../planning/roadmap.md) · [ADR-0001](../decisions/ADR-0001-technology-stack.md) |

> **Current portfolio deployment:** Vercel region `sin1` (Singapore) serving
> `https://reconly-mu.vercel.app`, Render Singapore (Southeast Asia) serving
> `https://reconly-api-1.onrender.com`, and Neon PostgreSQL in Asia Pacific
> (Singapore). Use the
> [Vercel + Render + Neon runbook](render-supabase-neon.md) and the
> repository-root `render.yaml`. The Railway sections below remain as an
> alternative deployment path.

## 1. Environments

| Environment | Purpose | Frontend | API | Database |
| --- | --- | --- | --- | --- |
| Local | Development and tests | Vite dev server (`5173`) | `cargo run` (`8080`) | Docker Compose PostgreSQL 16 (`5433`) |
| Preview | Pull-request review | Vercel preview deployment | Render service (optional) | Neon branch or staging database |
| Production | Authenticated multi-tenant demo | Vercel `sin1` (Singapore) | Render Singapore (Southeast Asia) | Neon PostgreSQL, Asia Pacific (Singapore) |

Business routes require Clerk authentication and an active organization membership.
Production is organization-scoped. The Phase 4 migration has been applied;
future migrations remain explicit, approved maintenance operations. The
portfolio demo currently uses a Clerk development instance; configure a Clerk
production instance before handling real data.

## 2. Prerequisites

- Rust stable with edition 2021 support (workspace MSRV 1.85; current stable
  recommended).
- `sqlx-cli` for migrations:
  `cargo install sqlx-cli --no-default-features --features postgres,rustls`.
- Node.js 20 LTS or newer and npm.
- Docker Desktop (local PostgreSQL). The API image includes Poppler and
  Tesseract for PDF import.
- Native PDF/OCR use outside Docker requires `pdfinfo`, `pdftotext`,
  `pdftoppm` and `tesseract` on `PATH`.
- Accounts on Render (API), Neon (PostgreSQL) and Vercel (frontend) for the
  current deployment. Railway remains an alternative path.
- On Windows, prepend the GNU toolchain and MinGW `bin` directories to `PATH`
  before running Cargo, as documented in `AGENTS.md`.

## 3. Environment variables

### API

| Variable | Required | Example | Purpose |
| --- | --- | --- | --- |
| `DATABASE_URL` | yes | `postgres://reconly:reconly@localhost:5433/reconly` | SQLx connection string |
| `API_BIND_ADDR` | no | `0.0.0.0:8080` | Listen address; platform `PORT` may be used instead |
| `CORS_ALLOWED_ORIGINS` | yes in production | `https://reconly-mu.vercel.app` | Comma-separated exact origins; never `*` |
| `CLERK_ISSUER` | yes in production | `https://your-app.clerk.accounts.dev` | Clerk Frontend API URL |
| `CLERK_SECRET_KEY` | yes in production | `sk_live_...` | Backend Clerk secret |
| `CLERK_WEBHOOK_SIGNING_SECRET` | yes in production | `whsec_...` | Svix webhook verification |
| `LEGACY_CLERK_ORG_ID` | production migration | `org_...` | Legacy Clerk organization |
| `MAX_PDF_PAGES` | no | `25` | Maximum pages per PDF |
| `PDF_OCR_DPI` | no | `300` | OCR rasterization DPI |
| `PDF_OCR_LANGUAGES` | no | `eng` | Tesseract language list |
| `RUST_LOG` | no | `info,sqlx=warn` | Log filter; must not enable payload logging |
| `PORT` | platform | `8080` | Platform-provided port when required |

### Web

| Variable | Required | Example | Purpose |
| --- | --- | --- | --- |
| `VITE_API_URL` | production | `https://reconly-api-1.onrender.com/api` | API base URL baked at build time; default `/api` |
| `VITE_CLERK_PUBLISHABLE_KEY` | production | `pk_live_...` | Clerk browser key |

Rules:

- Never commit `.env` files or secrets.
- Do not log `DATABASE_URL` or any credential.
- Use separate Render services and Neon branches for staging and production.
- Rotate database credentials if a connection string is exposed.

## 4. Local development

### 4.1 Start PostgreSQL

From the repository root:

```powershell
docker compose up -d db
```

The local database contract is:

| Setting | Value |
| --- | --- |
| Host/port | `localhost:5433` |
| Database | `reconly` |
| User / password | `reconly` / `reconly` |
| Image | `postgres:16` |

Reference Compose service (target shape):

```yaml
services:
  db:
    image: postgres:16
    environment:
      POSTGRES_USER: reconly
      POSTGRES_PASSWORD: reconly
      POSTGRES_DB: reconly
    ports:
      - "5433:5432"
    volumes:
      - reconly_pgdata:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U reconly -d reconly"]
      interval: 5s
      timeout: 5s
      retries: 10

volumes:
  reconly_pgdata:
```

### 4.2 Apply migrations

The API embeds `migrations/` with `sqlx::migrate!` but does not apply them at
startup. Run the `reconly-migrate` binary/job before the API during an approved
maintenance window. `sqlx-cli` is optional and is not installed in the runtime
image.

Migrations are append-only. Create new files with
`sqlx migrate add <description>`; never edit an applied migration.

### 4.3 Run the API

```powershell
$env:DATABASE_URL = "postgres://reconly:reconly@localhost:5433/reconly"
$env:CORS_ALLOWED_ORIGINS = "http://localhost:5173"
$env:RUST_LOG = "info"
cargo run -p reconly-api
```

Verify:

```powershell
Invoke-RestMethod http://localhost:8080/health
```

Expected: `status = ok`, `version = 0.1.0`.

### 4.4 Run the web app

```powershell
npm --prefix apps/web install
npm --prefix apps/web run dev
```

The Vite dev server proxies `/api` to `http://localhost:8080`. Open the printed
local URL (normally `http://localhost:5173`).

### 4.5 Run the full local stack

```powershell
docker compose up --build
```

This starts PostgreSQL, the API and the nginx frontend. Open
`http://localhost:3000`; the API is at `http://localhost:8080`.

## 5. Database migrations

| Rule | Detail |
| --- | --- |
| Naming | `NNNN_description.sql` sequential (next `0005_...`) |
| Applied files | Immutable |
| Execution | `reconly-migrate` runs embedded migrations as an explicit job; the API only checks the schema version. |
| Failure | The API exits; do not promote that revision. Restore the previous image. |
| Backwards compatibility | Required for at least one deploy cycle (expand/contract) |
| Destructive changes | Require backup and explicit approval |

The runtime image includes `reconly-migrate`. Run it as a one-off job with
`DATABASE_URL_UNPOOLED`; do not run migrations from API startup.

## 6. Backend deployment — Railway

1. Create a Railway project and add a **PostgreSQL 16** database.
2. Add an API service from the GitHub repository.
3. Configure the build to use the repository root `Dockerfile`. The image
   builds the workspace in release mode, runs as non-root, reads configuration
   from environment variables and exposes `PORT`.
4. Set environment variables:
   - `DATABASE_URL` — reference the Railway PostgreSQL service variable,
   - `CORS_ALLOWED_ORIGINS` — comma-separated exact Vercel origins; never `*`,
   - `RUST_LOG=info`.
5. Set the health check path to `/ready` (database-aware readiness); `/health`
   is liveness only.
6. **Access control:** configure Clerk, `CLERK_SECRET_KEY`,
   `CLERK_WEBHOOK_SIGNING_SECRET`, `LEGACY_CLERK_ORG_ID`, and the operator
   webhook token. CORS is not access control.
7. Run the explicit `reconly-migrate` job during the approved maintenance
   window. The API checks the schema version and does not migrate at startup.
8. Deploy and verify `/ready`, the Home analytics endpoint, and one
   import → reconcile → review → export cycle with sample data.

Notes:

- Railway supplies `PORT`; bind to `0.0.0.0`.
- Keep the database on private networking where available.
- Use one API replica for the MVP; no shared cache or queue exists.

## 7. Frontend deployment — Vercel

1. Import the repository into Vercel.
2. Set the project root to `apps/web`.
3. Framework preset: Vite. Build command: `npm run build`. Output directory:
   `dist`.
4. Set `VITE_API_URL` for Production (and Preview if used), for example
   `https://<railway-api-host>/api`. This value is embedded at build time;
   changing it requires a redeploy.
5. Configure SPA fallback so client-side routes resolve to `index.html`
   (Vercel rewrite to `/index.html` for non-asset paths).
6. Deploy, then add the Vercel domain to `CORS_ALLOWED_ORIGINS` on Railway and
   redeploy the API if the value changed.
7. Verify the browser can load the app and call `/health` and the API without
   CORS errors.

Preview deployments receive unique origins. Either add each preview origin
explicitly for testing or restrict the API to the production origin. Never use
a wildcard in production.

## 8. CORS configuration

- `CORS_ALLOWED_ORIGINS` is an exact, comma-separated allow-list.
- Include scheme and host, without a trailing slash:
  `https://reconly.vercel.app,https://reconly-git-main.vercel.app`.
- The API does not use cookies or credentialed CORS; do not enable credentials.
- Allowed methods: `GET`, `POST`, `OPTIONS`. Allowed headers: `Content-Type`
  (extend only if the implementation requires it).
- A CORS failure is a deployment configuration issue, not an application bug.

## 9. Health checks and monitoring

| Check | Expectation |
| --- | --- |
| `GET /health` | `200` with `{"status":"ok","version":"0.1.0"}` |
| Platform health check | Configured on `/health`; failing instance replaced or flagged |
| Logs | No supplier names, references, amounts or file contents |
| Error rate | Monitor 4xx/5xx counts by route; alert on sustained 5xx |
| Disk/storage | Monitor database size against plan limits |

The MVP does not include a metrics backend or tracing. Platform logs and health
checks are the operational baseline.

## 10. Rollback

### Application

1. Railway: redeploy the previous successful deployment.
2. Vercel: promote the previous deployment to production.
3. Verify `/health`, then perform one smoke reconciliation.

### Database

- Prefer forward fixes. Migrations are append-only and backwards compatible for
  one cycle, so an application rollback should not require a schema rollback.
- If a destructive migration must be reversed, restore the pre-migration backup
  into a new database, verify it, then repoint `DATABASE_URL` during a
  maintenance window.

## 11. Backups and restore

- Enable the hosting platform's automated backups/snapshots where the plan
  allows.
- Take a versioned backup with the committed script:

```bash
DATABASE_URL="postgres://..." bash scripts/backup-db.sh
```

- Restore only into an **isolated** database through the guard:

```bash
RESTORE_DATABASE_URL="postgres://.../reconly_restore" \
  bash scripts/restore-db.sh reconly-YYYYMMDDTHHMMSSZ.dump
```

`restore-db.sh` refuses to run when `RESTORE_DATABASE_URL` equals
`DATABASE_URL`. Do not use `--clean` against the live production database.

- A local restore drill is committed and has been executed against the Compose
  database:

```bash
bash scripts/restore-drill.sh
```

It dumps, restores into `reconly_restore_drill`, compares row counts for all
five tables, and drops the drill database. A hosted restore drill is still
required before tagging the release.
- Store backups outside the repository and restrict access. Backups contain
  confidential financial records.
- Suggested cadence for the MVP: daily platform snapshot plus a manual backup
  before releases. Define RPO/RTO with the hosting provider.

## 12. Security checklist

- [ ] No `.env`, token, credential or production data in the repository or CI
      logs.
- [ ] `CORS_ALLOWED_ORIGINS` contains exact production origins only; no `*`.
- [ ] TLS enforced by Vercel, Render and Neon; no plaintext public API traffic.
- [ ] Upload limits (10 MB, 10,000 rows) enforced server-side and at the proxy
      where possible.
- [ ] Parameterised SQL only; no user input interpolated into queries.
- [ ] Errors return the standard envelope without SQL, paths, secrets or stack
      traces.
- [ ] Logs contain no supplier names, references, amounts or file contents.
- [ ] CSV export escapes `=`, `+`, `-`, `@`, tab and carriage return prefixes.
- [ ] Database credentials least-privilege and rotated if exposed.
- [ ] Clerk production keys, authorized origins and webhook signing secret are
      configured; public deployment uses synthetic data only.
- [ ] Dependencies reviewed and updated; CI gates enforced before merge.
- [x] Local backup/restore drill passed; hosted restore still required.

## 13. Free-tier limitations

| Limitation | Impact | Mitigation |
| --- | --- | --- |
| Render free instance | Service may spin down when idle | Retry cold starts; upgrade for continuous demo use |
| Vercel Hobby limits | Bandwidth/build limits | Small SPA; avoid large assets |
| Database storage/connection caps | Limits imports and history growth | Import only needed data; prune operationally with care |
| Cold starts / sleeping services | First request slow or fails briefly | Retry; keep demo warm before a walkthrough |
| Platform request/proxy limits | Large uploads may be rejected earlier than the app limit | Keep files under 10 MB; verify proxy limit |
| No managed SLA | Downtime possible | Documented rollback and backup; acceptable for MVP |
| Shared CPU | Slower reconciliation at the 10,000-row limit | Verify performance targets in Phase 4 |

## 14. Release procedure

1. Confirm `main` is green: fmt, Clippy, Rust tests, frontend typecheck/build/
   tests, Docker build.
2. Take a database backup.
3. Run migrations against staging; smoke test.
4. Deploy the API to Render; verify `/health` and `/ready`.
5. Deploy the web app to Vercel; verify CORS and the critical path.
6. Run the incident-safe smoke: upload sample data, reconcile, open a result,
   export CSV, open history.
7. Record the release in `CHANGELOG.md` and the progress log.

## 15. Troubleshooting

| Symptom | Likely cause | Resolution |
| --- | --- | --- |
| API fails at startup | Invalid `DATABASE_URL` or unreachable DB | Check the connection string, TLS requirement and database status |
| `sqlx migrate run` fails | Credentials lack DDL rights or migration conflict | Use the migration role; never edit applied files |
| Browser shows CORS error | Origin missing/mismatched in `CORS_ALLOWED_ORIGINS` | Add the exact origin and redeploy the API |
| `404` on frontend routes | Missing SPA fallback | Configure the rewrite to `index.html` |
| Upload returns `413` early | Proxy limit below 10 MB | Raise the platform limit or reduce file size |
| `500` on reconciliation | Database or mapping error | Check platform logs for category and request ID; do not log payloads |
| Export downloads empty file | No results or failed render | Verify the detail endpoint and result order |
| Stale frontend API URL | `VITE_API_URL` is build-time | Update the variable and redeploy |

## 16. Post-deployment verification

```powershell
Invoke-RestMethod https://<api-host>/health
```

Then, in the browser:

1. Upload `sample-data/` invoices and payments.
2. Run a reconciliation with defaults.
3. Confirm at least one matched and one review-required result.
4. Export the CSV and confirm the filename and header.
5. Open history and reload the report.

If all five pass, the deployment is operational for MVP purposes.
