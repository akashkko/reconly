# Reconly Security and Data Handling

| Field | Value |
| --- | --- |
| Version | 1.3 |
| Effective date | 18 November 2026 |
| Status | Portfolio/demo disclosure |
| Review status | Not legal or security certification; professional review required before commercial use |

## Portfolio demo status

Reconly is a portfolio and demonstration project, not a commercial production service. It is an
organization-scoped reconciliation workspace. Authentication, sessions and organization identity
are provided by Clerk; Reconly applies its own organization membership and role checks to financial
data. It is not suitable for real financial records, confidential business information or personal
data.

**Use synthetic data only.** Authentication limits access to signed-in organization members, but it
does not make the demo a production system. Do not treat any upload as a confidential business
record.

## Data flow

1. The browser authenticates through Clerk and sends the Clerk session token with API requests.
2. The API verifies the token and resolves the active organization membership.
3. A browser sends a selected CSV or PDF to the Reconly API.
4. CSV rows are validated in memory. PDF pages are processed by self-hosted
   Poppler and Tesseract, then reviewed by the user before import.
5. Valid records, import metadata and reconciliation results are stored in
   PostgreSQL with the organization ID.
6. The browser retrieves results and can request CSV, XLSX or PDF exports.

The raw CSV or PDF file is not stored as a separate object. The application
stores imported fields, original filename, file hash, column mapping and PDF
extraction metadata. PDF data is processed in temporary files that are removed
after preview or confirmation. Exports are generated from stored data.

## Implemented controls

- Clerk-provided sign-in, sessions and organization identity.
- The API verifies Clerk session tokens and scopes business data to the active organization.
- Organization membership roles and permission checks on administrative actions.
- Append-only audit events for administrative and data-changing actions.
- CSV extension and media-type checks, a 10 MB upload limit and a 10,000-row cap.
- PDF extension/signature checks, a 10 MB limit, a 25-page limit and a
  self-hosted Poppler/Tesseract extraction path.
- Server-side CSV validation; invalid imports persist nothing.
- Parameterised SQLx queries.
- CSV export formula neutralisation for spreadsheet formula prefixes.
- Restricted CORS origin allow-list; wildcard origins are rejected at startup.
- Non-root API and nginx containers.
- Web security headers: `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`.
- Health, readiness and graceful shutdown handling.
- Logging intended to avoid CSV payloads, supplier names, amounts and references.

## Known limitations and gaps

- Authentication depends on Clerk and the configured session. Reconly does not offer a local
  password or identity provider of its own.
- The portfolio demo currently uses a Clerk development instance; use a Clerk production instance
  before handling real data.
- No application-level rate limiting or request throttling.
- No malware scanning of uploaded files; CSV and PDF are untrusted input.
- PDF field extraction and OCR are heuristic and may misread fields; users must
  review every extracted row before import. English is the default OCR language.
- No application-level encryption-at-rest configuration or encryption guarantee.
- No self-service account deletion, retention or data-subject request workflow.
- Exception notes record the Clerk author ID and administrative actions write audit events, but
  there is no user-facing audit viewer or full identity display.
- No hosted backup/restore verification. The production hosts and regions are documented; the
  providers' platform backup configuration remains unverified.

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

The current demo is deployed with Vercel in region sin1 (Singapore) for the frontend, Render in
Singapore (Southeast Asia) for the API, and Neon PostgreSQL in Asia Pacific (Singapore) for the
database. Clerk provides authentication and organization membership as an external identity
provider.

Application data is therefore processed in Singapore, outside Malaysia. Vercel's global CDN, Clerk
and Google Fonts may process data in other locations. Platform backup and log-retention
configuration still requires operator confirmation. Reconly does not claim that data is stored in
Malaysia.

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
