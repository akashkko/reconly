# Security Policy

## Portfolio demo status

Reconly is a portfolio/demo project, not a commercial production service. The
public demo must be used with synthetic data only. Do not upload real financial
records, confidential business information, personal data, bank account details
or payment card data.

Clerk provides authentication and organization membership. The API verifies Clerk
session JWTs locally and enforces the five fixed Reconly roles against
organization-scoped data. The portfolio demo currently uses a Clerk development
instance; switch Vercel and Render to a Clerk production instance before
handling real financial data. CORS is not access control. Legal and data-handling
disclosures are available in the application under `/legal/` and in
[`docs/legal/`](docs/legal/README.md).

## Supported versions

| Version | Supported |
| ------- | --------- |
| 0.1.x   | Yes (MVP) |

## Reporting a vulnerability

Do not open a public issue for a suspected vulnerability. Contact the repository
owner privately with:

- A description of the issue and impact.
- Steps to reproduce.
- Affected endpoint, file or configuration.
- Any suggested mitigation.

Do not include live financial data, credentials or personal data in a report.

## Security model

Reconly is an authenticated, organization-scoped application. Clerk owns
credentials, sessions, email verification, password recovery and organization
membership. Reconly owns the application roles, permission policy, financial
data and audit log.

### Implemented controls

- Clerk session JWTs are verified locally against cached JWKS with issuer,
  audience, authorized-party, algorithm and time validation.
- Five fixed application roles are enforced by the Rust API; Clerk organization
  roles are never used for financial authorization.
- Every business row and query is scoped by `organization_id`; composite foreign
  keys prevent cross-organization parent links. Cross-tenant IDs return `404`.
- Ownership is explicit, transactional and restricted to the verified Clerk
  organization creator. At most one active Owner is enforced by a partial unique
  index; an active organization cannot exist without an Owner.
- Clerk webhooks are Svix-signed and processed through a durable five-state
  state machine. Failed events are recoverable from current Clerk state or a
  short-lived encrypted audit fallback; recovery never grants Owner.
- Membership reconciliation uses complete paginated listings, honors rate
  limits/backoff and does not revoke from an incomplete listing.
- Audit rows are append-only and use deterministic event keys for retry
  idempotency.
- CSV uploads are restricted by `.csv` extension, CSV media type, a 10 MB body
  limit and a 10,000 data-row limit.
- CSV rows are validated before persistence; imports with errors persist
  nothing.
- All database access uses parameterised SQLx queries.
- CORS is restricted to a validated comma-separated origin allow-list; wildcard
  origins are rejected at startup.
- Financial values, supplier names, invoice references and file contents are
  not written to application logs.
- CSV exports prefix spreadsheet formula triggers (`=`, `+`, `-`, `@`, tab,
  carriage return) with an apostrophe unless the cell is numeric.
- Secrets are read from environment variables; `.env` files are ignored.
- Docker runtimes are non-root: API UID 10001 and nginx UID 101.
- `/health` is liveness; `/ready` verifies the database schema version. The API
  drains on SIGTERM and Compose healthchecks gate the web service on API
  readiness. Production migrations run through the explicit `reconly-migrate`
  job, not on API startup.
- Production Swagger/OpenAPI is disabled. The shared operator webhook endpoint is
  disabled by default and requires a constant-time token, rate limiting and
  audit.
- The frontend sets `X-Content-Type-Options`, `X-Frame-Options` and
  `Referrer-Policy` headers through nginx.

### Known gaps before public deployment

- No general API rate limiting outside the operator webhook endpoint.
- No malware scanning of uploaded files (CSV only, but still untrusted input).
- No encrypted-at-rest configuration in the application; rely on the database
  provider and disk encryption.
- Operator webhook access uses one shared token rather than per-operator
  accounts; individual attribution is not claimed.
- Dependency and container vulnerability scanning are not yet automated beyond
  `npm audit` and CI builds.
- A hosted backup/restore drill remains outstanding.

Address these gaps before handling real financial data in a public deployment.

## Data handling

- Uploaded data is persisted in PostgreSQL and returned through the API.
- The MVP has no deletion/retention UI; operators should define a retention
  policy and delete old import batches directly if required.
- Backups must be encrypted and access-controlled by the hosting provider.
- Backup/restore scripts and a local row-count-verified restore drill are
  committed. A hosted restore drill remains outstanding.
