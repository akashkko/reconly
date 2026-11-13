# Reconly Security and Data Handling

| Field | Value |
| --- | --- |
| Version | 1.0 |
| Effective date | 13 November 2026 |
| Status | Portfolio/demo disclosure |
| Review status | Not legal or security certification; professional review required before commercial use |

## Portfolio demo status

Reconly is a portfolio and demonstration project, not a commercial production service. The current
application is a single-user CSV workspace with no authentication or multi-tenancy. It is not
suitable for real financial records, confidential business information or personal data.

**Use synthetic data only.** If a public demo is exposed, a no-authentication deployment can allow
anyone who can reach the API to read, change, export or delete its data. CORS is a browser policy, not
access control.

## Data flow

1. A browser sends a selected CSV to the Reconly API.
2. The API validates and parses the rows in memory.
3. Valid records, import metadata and reconciliation results are stored in PostgreSQL.
4. The browser retrieves results and can request CSV, XLSX or PDF exports.

The raw CSV file is not stored as a separate object. The application stores imported fields, original
filename, file hash and column mapping. Exports are generated from stored data.

## Implemented controls

- CSV extension and media-type checks, a 10 MB upload limit and a 10,000-row cap.
- Server-side CSV validation; invalid imports persist nothing.
- Parameterised SQLx queries.
- CSV export formula neutralisation for spreadsheet formula prefixes.
- Restricted CORS origin allow-list; wildcard origins are rejected at startup.
- Non-root API and nginx containers.
- Web security headers: `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`.
- Health, readiness and graceful shutdown handling.
- Logging intended to avoid CSV payloads, supplier names, amounts and references.

## Known limitations and gaps

- No authentication, user accounts, multi-tenancy or per-user authorisation.
- No application-level rate limiting or request throttling.
- No malware scanning of uploaded files; CSV is untrusted input.
- No application-level encryption-at-rest configuration or encryption guarantee.
- No user-facing deletion, retention or data-subject request workflow.
- No authenticated identity in exception history; notes and status changes are not tied to a verified
  user.
- No hosted backup/restore verification or verified production hosting configuration in this
  repository.

These limitations mean the demo must not be used with real data, even if a deployment adds HTTPS or an
access-controlled network.

## Logs and monitoring

The API uses structured operational logging at the configured level. The default configuration is
`reconly_api=info,tower_http=info,sqlx=warn`; application logging is not designed to include uploaded
records, supplier names, amounts or file contents. Do not enable verbose payload logging in a demo
that could receive sensitive data.

The supplied nginx configuration keeps access logging enabled. Nginx and the hosting platform may
record IP address, requested URL, status, referrer and user-agent. Log retention depends on the
container or hosting configuration.

## Hosting and cross-border processing

The local Compose stack runs on the machine where it is started. The repository's deployment guide
supports a Vercel frontend, a Render API and a Neon or Supabase PostgreSQL database. A live hosted
deployment, its provider, region and backup configuration are not verified by this repository.

Where Vercel, Render, Neon, Supabase or Google Fonts are used, data may be processed outside Malaysia.
The operator must confirm the active hosting region and any transfer safeguards before real personal
data is processed. Reconly does not claim that data is stored in Malaysia.

## No certifications or compliance claims

Reconly does not claim ISO 27001, SOC 2, PCI DSS, HIPAA, GDPR certification, PDPA certification or any
other security or compliance certification. References to the PDPA describe intended handling, not a
claim of certification or legal compliance.

## Reporting a security issue

Do not open a public issue for a suspected vulnerability. Follow the repository security policy and
contact the maintainer privately. Do not include live financial data, credentials, personal data or
confidential business information in a report.

For privacy enquiries, open a non-sensitive issue in the [Reconly GitHub issue
tracker](https://github.com/akashkko/reconly/issues) and ask for a private channel. Do not include
personal data, financial records or confidential information in a public issue. For security reports,
follow [SECURITY.md](https://github.com/akashkko/reconly/blob/main/SECURITY.md).
