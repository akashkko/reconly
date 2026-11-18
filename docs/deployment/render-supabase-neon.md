# Vercel + Render + Neon Deployment

This is the current portfolio deployment:

| Component | Provider | Region | Address |
| --- | --- | --- | --- |
| Frontend | Vercel | `sin1` (Singapore) | `https://reconly-mu.vercel.app` |
| API | Render | Singapore (Southeast Asia) | `https://reconly-api-1.onrender.com` |
| Database | Neon PostgreSQL | Asia Pacific (Singapore) | Project `dry-glitter-70043380` |

The `render.yaml` blueprint creates the Render service and prompts for the database URL. The
frontend uses `VITE_API_URL=https://reconly-api-1.onrender.com/api` in production.

## 1. Database preparation

The current deployment uses Neon PostgreSQL in Asia Pacific (Singapore). The same steps work with
Supabase if the database provider changes. Enable the trigram extension used by the search
migrations:

```sql
CREATE EXTENSION IF NOT EXISTS pg_trgm;
```

The API does not run SQLx migrations at startup. Run the explicit `reconly-migrate`
job before the API. If the database user cannot create extensions, enable
`pg_trgm` in the provider dashboard before deploying.

### Neon (current provider)

- Project: `dry-glitter-70043380`, region Asia Pacific (Singapore).
- Use the **direct connection** string for this app.
- Keep `sslmode=require` in the URL.
- Neon free databases may auto-suspend; the first connection after idle can be slow.

### Supabase (alternative)

- Use the **session pooler** or direct connection string.
- Avoid the transaction pooler for migrations and this SQLx app unless prepared-statement behavior
  has been verified.
- Keep `sslmode=require` in the URL.
- Enable `pg_trgm` from Database → Extensions, or run the SQL above.

Do not commit the database URL. Treat it as a secret.

## 2. Deploy the API to Render

### Blueprint option

Create a Render Blueprint from this repository. `render.yaml` defines:

- Docker build from `./Dockerfile`
- Health check `/ready`
- `CORS_ALLOWED_ORIGINS=https://reconly-mu.vercel.app`
- A prompted `DATABASE_URL` secret

When Render prompts for `DATABASE_URL`, paste the Neon connection string. The current service is
deployed in Render's Singapore (Southeast Asia) region.

### Manual option

1. Render → **New → Web Service**
2. Connect the repository.
3. Runtime: **Docker**
4. Dockerfile path: `./Dockerfile`
5. Health check path: `/ready`
6. Add environment variables:

```text
DATABASE_URL=<Neon-or-Supabase-connection-string>
DATABASE_URL_UNPOOLED=<Neon-direct-connection-string>
CORS_ALLOWED_ORIGINS=https://reconly-mu.vercel.app
RUST_LOG=reconly_api=info,tower_http=info,sqlx=warn
MAX_UPLOAD_BYTES=10485760
MAX_CSV_ROWS=10000
API_DOCS_ENABLED=false
AUTH_TEST_MODE=false
MAINTENANCE_MODE=false
CLERK_ISSUER=https://your-clerk-issuer
CLERK_AUTHORIZED_PARTIES=https://reconly-mu.vercel.app
CLERK_SECRET_KEY=<secret>
CLERK_WEBHOOK_SIGNING_SECRET=<secret>
LEGACY_CLERK_ORG_ID=<legacy-org-id>
OPS_ADMIN_TOKEN=<at-least-32-bytes>
WEBHOOK_PAYLOAD_ENCRYPTION_KEY=<base64-32-byte-key>
```

Run the one-off migration before deploying the API:

```bash
docker run --rm -e DATABASE_URL_UNPOOLED="$DATABASE_URL_UNPOOLED" \
  reconly-api /usr/local/bin/reconly-migrate
```

Render Blueprints do not currently support a first-class one-off job. Create the migration as a
manual Render Job using the same image and `dockerCommand=/usr/local/bin/reconly-migrate`, or run the
command from a trusted operator environment with the unpooled URL.

Do not set `PORT`; Render provides it. The application reads `PORT` and binds to `0.0.0.0`.

Wait for the migration job to complete and verify:

```bash
curl https://reconly-api-1.onrender.com/health
curl https://reconly-api-1.onrender.com/ready
```

## 3. Configure Vercel

In the Vercel project, set the production environment variable:

```text
VITE_API_URL=https://reconly-api-1.onrender.com/api
VITE_CLERK_PUBLISHABLE_KEY=<Clerk publishable key>
```

The frontend is deployed in Vercel region `sin1` (Singapore).

Then **redeploy** the frontend. Vite embeds the value at build time. Updating the variable without a
new deployment has no effect.

The API client appends `/v1/...` to this base URL.

If a custom frontend domain is added, add the exact production origin to
`CORS_ALLOWED_ORIGINS` on Render. Preview deployments have different origins; add each preview
origin explicitly if it needs API access. Wildcard origins are rejected by the API.

## 4. Verify the deployed application

1. Open `https://reconly-mu.vercel.app`.
2. Upload `sample-data/invoices.csv` and `sample-data/payments.csv`.
3. Run a reconciliation.
4. Change an exception status (PATCH).
5. Add an exception note (POST).
6. Open Reports and download a CSV/PDF.
7. Check browser devtools for CORS, 401/403, 5xx and mixed-content errors.

## 5. Operational notes

- Render free services can spin down; the first request may be slow.
- Neon free databases may auto-suspend; the first connection after idle can be slow.
- The API is single-instance with a SQLx pool capped at 10 connections.
- PDF import runs Poppler and Tesseract inside the API image. OCR is bounded to
  25 pages and 90 seconds per subprocess; size the Render instance accordingly.
  If the binaries are unavailable the PDF endpoints return `503` and CSV remains
  usable.
- Database logs and Nginx access logs may contain request metadata; see the public Security & Data
  Handling page.
- Business routes require Clerk authentication and organization membership. Only the protected
  operator webhook endpoint has a dedicated rate limiter; add general API throttling before public
  production use. Use synthetic data only in the portfolio demo.
- The current frontend, API and database are hosted in Singapore, outside Malaysia. Vercel's global
  CDN and Google Fonts may process request metadata outside Singapore. Confirm platform backup and
  log-retention behavior before processing real personal data.
