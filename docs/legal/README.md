# Reconly Legal and Trust Documents

| Field | Value |
| --- | --- |
| Status | Portfolio/demo documents |
| Version | 1.3 |
| Effective date | 18 November 2026 |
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

The current application requires Clerk sign-in and organization membership. Business data is
scoped to the active organization and protected by fixed roles; CORS is still not access control.
Authentication does not make the portfolio demo suitable for real financial data, and the
portfolio demo currently uses a Clerk development instance.

## Confirmed deployment

- Frontend: Vercel, region `sin1` (Singapore), `https://reconly-mu.vercel.app`.
- API: Render, Singapore (Southeast Asia), `https://reconly-api-1.onrender.com`.
- Database: Neon PostgreSQL, Asia Pacific (Singapore), project `dry-glitter-70043380`.
- Identity: Clerk provides authentication, sessions and organization membership. Its processing
  locations and terms are governed by Clerk.
- Application and database processing occurs in Singapore, outside Malaysia. Vercel CDN, Clerk and
  Google Fonts may process data outside Singapore.

## Actual data map

| Area | Current implementation |
| --- | --- |
| Account and organization data | Clerk user ID, email, name, profile image, organization name/ID and membership. Reconly stores a local user record, membership role and audit events. |
| Browser preferences | `reconly.theme`, `reconly.language`, and up to five `reconly.recent-searches:<user>:<organization>` entries in localStorage. |
| Cookies | Clerk sets session and device cookies for authentication. Reconly does not set analytics, advertising or tracking cookies. |
| Web server logs | Nginx access logging is enabled in the supplied image; it may record IP, time, request URL, status, referrer and user-agent. |
| Application logs | Rust/Tracing logs at configured level; not designed to log CSV payloads, supplier names, amounts or references. |
| Uploaded records | Parsed invoice/payment rows, original filename, SHA-256 hash, column mapping, reconciliation results, exception notes (including Clerk author ID) and status history in PostgreSQL. Raw CSV/PDF files are not retained as separate files; PDF extraction uses temporary files and self-hosted Poppler/Tesseract. |
| Database | Neon PostgreSQL, Asia Pacific (Singapore), project `dry-glitter-70043380`. Local Compose uses PostgreSQL 16. |
| Frontend hosting | Vercel region `sin1` (Singapore), `https://reconly-mu.vercel.app`. |
| API hosting | Render, Singapore (Southeast Asia), `https://reconly-api-1.onrender.com`. |
| Fonts | Google Fonts (Inter and IBM Plex Mono) are requested from Google. |
| Analytics/advertising | None in the application code. |
| Contact | GitHub issue tracker plus `SECURITY.md`; no email address is claimed. |

## Owner confirmation required

The following items must be confirmed by the deployment owner before these documents are used for a
public or commercial service:

1. Whether Vercel, Render or Neon sets platform cookies, keeps access logs or enables backups,
   and for how long.
2. The privacy contact channel. The current pages use the public GitHub issue tracker and ask users
   not to post sensitive information; a dedicated private privacy contact should be added before
   commercial use.
3. Whether both English and Bahasa Malaysia privacy notices are required for the target audience, and
   whether the Malay translation has been professionally reviewed.
4. The governing-law and dispute-resolution choice for the Terms of Use.
5. The actual retention and deletion process for uploaded demo data and logs.
6. Whether Vercel and Render use a Clerk production instance rather than a development instance,
   and whether Clerk's data-processing terms and retention settings are acceptable for the demo.

## Professional review

These documents are written for a portfolio demo and are not a substitute for advice from a
qualified Malaysian lawyer or data protection professional. Review is required before commercial
launch, before real personal data is processed, or before any claim of compliance or certification
is made.
