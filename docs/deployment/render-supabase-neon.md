# Vercel + Render + Neon/Supabase Deployment

This is the current portfolio deployment path:

- Frontend: Vercel (already deployed at `https://reconly-mu.vercel.app`)
- API: Render Docker web service from the repository root `Dockerfile`
- Database: Neon PostgreSQL or Supabase PostgreSQL

The `render.yaml` blueprint creates the Render service and prompts for the database URL. The
frontend still needs `VITE_API_URL` configured and a redeploy.

## 1. Database preparation

Create a PostgreSQL database on Neon or Supabase, then enable the trigram extension used by the
search migrations:

```sql
CREATE EXTENSION IF NOT EXISTS pg_trgm;
```

The API runs SQLx migrations at startup. If the database user cannot create extensions, enable
`pg_trgm` in the provider dashboard before deploying the API.

### Neon

- Use the **direct connection** string for this app.
- Keep `sslmode=require` in the URL.
- Neon free databases may auto-suspend; the first connection after idle can be slow.

### Supabase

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
- Health check `/health`
- `CORS_ALLOWED_ORIGINS=https://reconly-mu.vercel.app`
- A prompted `DATABASE_URL` secret

When Render prompts for `DATABASE_URL`, paste the Neon/Supabase connection string.

### Manual option

1. Render → **New → Web Service**
2. Connect the repository.
3. Runtime: **Docker**
4. Dockerfile path: `./Dockerfile`
5. Health check path: `/health`
6. Add environment variables:

```text
DATABASE_URL=<Neon-or-Supabase-connection-string>
CORS_ALLOWED_ORIGINS=https://reconly-mu.vercel.app
RUST_LOG=reconly_api=info,tower_http=info,sqlx=warn
MAX_UPLOAD_BYTES=10485760
MAX_CSV_ROWS=10000
```

Do not set `PORT`; Render provides it. The application reads `PORT` and binds to `0.0.0.0`.

Wait for migrations to complete and verify:

```bash
curl https://<render-service>.onrender.com/health
curl https://<render-service>.onrender.com/ready
```

## 3. Configure Vercel

In the Vercel project, set the production environment variable:

```text
VITE_API_URL=https://<render-service>.onrender.com/api
```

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
- Neon/Supabase free tiers may suspend or pause. Keep that behavior in mind for demos.
- The API is single-instance with a SQLx pool capped at 10 connections.
- Database logs and Nginx access logs may contain request metadata; see the public Security & Data
  Handling page.
- No authentication or rate limiting exists. Use synthetic data only and do not expose real
  financial records, personal data or confidential business information.
- Confirm the actual Render/Neon/Supabase regions and cross-border processing position before
  processing real personal data.
