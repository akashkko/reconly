# Reconly Legal and Trust Documents

| Field | Value |
| --- | --- |
| Status | Portfolio/demo documents |
| Version | 1.0 |
| Effective date | 13 November 2026 |
| Public routes | `/legal/privacy`, `/legal/terms`, `/legal/cookies`, `/legal/security` |
| Review status | Not lawyer-approved; professional review required before commercial use |

Reconly is a portfolio and demonstration project, not a registered company, incorporated entity or
commercial SaaS service. These documents describe the current repository and demo, including its
limitations. They are not legal advice and must not be presented as certified or lawyer-approved.

## Documents

- [Privacy Notice](privacy-notice.md) — English and Bahasa Malaysia.
- [Terms of Use](terms-of-use.md).
- [Cookie Notice](cookie-notice.md).
- [Security and Data Handling](security-data-handling.md).

The public pages are implemented in `apps/web/src/pages/legal/`. These Markdown files are the
repository copies for review and version control. Keep both in step when practices change.

## Demo restriction

Do not upload real financial records, confidential business information, personal data, bank
account details or payment card data to the public demo. Use the synthetic files in `sample-data/`
or other fictional records only.

The current application has no authentication, user accounts or per-user authorisation. A public
deployment can allow anyone who can reach the API to read, change, export or delete data. CORS is
not access control. The demo is not suitable for real financial data.

## Actual data map

| Area | Current implementation |
| --- | --- |
| Browser preferences | `reconly.theme`, `reconly.language`, and up to five `reconly.recent-searches` entries in localStorage. No application cookies. |
| Web server logs | Nginx access logging is enabled in the supplied image; it may record IP, time, request URL, status, referrer and user-agent. |
| Application logs | Rust/Tracing logs at configured level; not designed to log CSV payloads, supplier names, amounts or references. |
| Uploaded records | Parsed invoice/payment rows, original filename, SHA-256 hash, column mapping, reconciliation results, exception notes and status history in PostgreSQL. Raw CSV files are not retained as separate files by the application. |
| Database | PostgreSQL 16; local Docker volume in Compose. The deployment guide supports Neon or Supabase PostgreSQL and a Render API target. |
| Frontend hosting | Local nginx container. The deployment guide describes a Vercel target; a live deployment and region are not verified here. |
| Fonts | Google Fonts (Inter and IBM Plex Mono) are requested from Google. |
| Analytics/advertising | None in the application code. |
| Contact | GitHub issue tracker plus `SECURITY.md`; no email address is claimed. |

## Owner confirmation required

The following items must be confirmed by the deployment owner before these documents are used for a
public or commercial service:

1. The actual public demo host, hosting provider, region and whether the demo is currently live.
2. Whether Vercel, Render, Neon, Supabase or another provider sets platform cookies, keeps access
   logs or enables backups, and for how long.
3. The privacy contact channel. The current pages use the public GitHub issue tracker and ask users
   not to post sensitive information; a dedicated private privacy contact should be added before
   commercial use.
4. Whether both English and Bahasa Malaysia privacy notices are required for the target audience, and
   whether the Malay translation has been professionally reviewed.
5. The governing-law and dispute-resolution choice for the Terms of Use.
6. The actual retention and deletion process for uploaded demo data and logs.
7. Whether any hosted deployment uses edge authentication, TLS and a private network. The repository
   does not verify a public deployment.

## Professional review

These documents are written for a portfolio demo and are not a substitute for advice from a
qualified Malaysian lawyer or data protection professional. Review is required before commercial
launch, before real personal data is processed, or before any claim of compliance or certification
is made.
