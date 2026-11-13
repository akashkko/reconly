# Security Policy

## Portfolio demo status

Reconly is a portfolio/demo project, not a commercial production service. The
public demo must be used with synthetic data only. Do not upload real financial
records, confidential business information, personal data, bank account details
or payment card data.

There is no authentication, authorisation or rate limiting in the current API.
Anyone who can reach a public deployment may be able to read, modify, export or
delete its data. CORS is not access control. Legal and data-handling disclosures
are available in the application under `/legal/` and in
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

## MVP security model

Reconly 0.1 is a **single-user, single-workspace application with no
authentication**. It is suitable for local or private deployment behind an
access-controlled network. It must not be exposed as a public multi-tenant
service.

### Implemented controls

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
- `/health` is liveness; `/ready` verifies the database. The API drains on
  SIGTERM and Compose healthchecks gate the web service on API readiness.
- The frontend sets `X-Content-Type-Options`, `X-Frame-Options` and
  `Referrer-Policy` headers through nginx.

### Known gaps before public deployment

- No authentication, session management, MFA or per-user authorisation.
- No rate limiting or request throttling.
- No malware scanning of uploaded files (CSV only, but still untrusted input).
- No encrypted-at-rest configuration in the application; rely on the database
  provider and disk encryption.
- No formal audit log of human review decisions.
- Dependency and container vulnerability scanning are not yet automated beyond
  `npm audit` and CI builds.

Address these gaps before handling real financial data in a public deployment.

## Data handling

- Uploaded data is persisted in PostgreSQL and returned through the API.
- The MVP has no deletion/retention UI; operators should define a retention
  policy and delete old import batches directly if required.
- Backups must be encrypted and access-controlled by the hosting provider.
- Backup/restore scripts and a local row-count-verified restore drill are
  committed. A hosted restore drill remains outstanding.
