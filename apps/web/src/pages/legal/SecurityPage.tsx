import { LegalArticle, type LegalSection } from '@/components/legal/LegalArticle';
import { usePageMetadata } from '@/lib/pageMetadata';
import {
  ENGLISH_LABELS,
  LEGAL_EFFECTIVE_DATE,
  LEGAL_VERSION,
} from './constants';
import { LegalContact } from './LegalContact';

const sections: LegalSection[] = [
  {
    id: 'portfolio-status',
    title: 'Portfolio demo status',
    content: (
      <>
        <p>
          Reconly is a portfolio and demonstration project, not a commercial production service. It
          is an organization-scoped reconciliation workspace. Authentication, sessions and
          organization identity are provided by Clerk; Reconly applies its own organization
          membership and role checks to financial data. It is not suitable for real financial
          records, confidential business information or personal data.
        </p>
        <p>
          <strong>Use synthetic data only.</strong> Authentication limits access to signed-in
          organization members, but it does not make the demo a production system. Do not treat any
          upload as a confidential business record.
        </p>
      </>
    ),
  },
  {
    id: 'data-flow',
    title: 'How data flows',
    content: (
      <>
        <ol>
          <li>You select a CSV or PDF in the browser and send it to the Reconly API.</li>
          <li>
            CSV rows are validated in memory. PDF pages are processed by self-hosted Poppler and
            Tesseract, then reviewed by you before import.
          </li>
          <li>Valid records, import metadata and reconciliation results are stored in PostgreSQL.</li>
          <li>The browser retrieves results and can request CSV, XLSX or PDF exports.</li>
        </ol>
        <p>
          The raw CSV file is not stored as a separate object. The application stores the imported
          fields, original filename, file hash and column mapping. Exports are generated from stored
          data.
        </p>
      </>
    ),
  },
  {
    id: 'controls',
    title: 'Implemented controls',
    content: (
      <ul>
        <li>CSV extension and media-type checks, a 10 MB upload limit and a 10,000-row cap.</li>
        <li>
          PDF signature checks, a 10 MB limit, a 25-page limit and self-hosted Poppler/Tesseract
          extraction.
        </li>
        <li>Server-side CSV validation; invalid imports persist nothing.</li>
        <li>
          Clerk-provided sign-in, sessions and organization identity. The API verifies Clerk
          session tokens and scopes business data to the active organization.
        </li>
        <li>Organization membership roles and permission checks on administrative actions.</li>
        <li>Append-only audit events for administrative and data-changing actions.</li>
        <li>Parameterised SQLx queries for database access.</li>
        <li>CSV export formula neutralisation for spreadsheet formula prefixes.</li>
        <li>Restricted CORS origin allow-list; wildcard origins are rejected at startup.</li>
        <li>Non-root API and nginx containers.</li>
        <li>
          Web security headers: <code>X-Content-Type-Options</code>, <code>X-Frame-Options</code> and{' '}
          <code>Referrer-Policy</code>.
        </li>
        <li>Health, readiness and graceful shutdown handling.</li>
        <li>Logging intended to avoid CSV payloads, supplier names, amounts and references.</li>
      </ul>
    ),
  },
  {
    id: 'gaps',
    title: 'Known limitations and security gaps',
    content: (
      <>
        <ul>
          <li>
            Authentication depends on Clerk and the configured session. Reconly does not offer a
            local password or identity provider of its own.
          </li>
          <li>
            The portfolio demo currently uses a Clerk development instance; use a Clerk production
            instance before handling real data.
          </li>
          <li>No application-level rate limiting or request throttling.</li>
          <li>No malware scanning of uploaded files; CSV and PDF are treated as untrusted input.</li>
          <li>
            PDF field extraction and OCR are heuristic and may misread fields; every extracted row
            must be reviewed before import. English is the default OCR language.
          </li>
          <li>No application-level encryption-at-rest configuration or encryption guarantee.</li>
          <li>No self-service account deletion, retention or data-subject request workflow.</li>
          <li>
            Exception notes record the Clerk author ID and administrative actions write audit
            events, but there is no user-facing audit viewer or full identity display.
          </li>
          <li>
            No hosted backup/restore verification. The production hosts and regions are documented;
            the providers' platform backup configuration remains unverified.
          </li>
        </ul>
        <p>
          These limitations mean the demo must not be used with real data, even if a deployment adds
          HTTPS or an access-controlled network.
        </p>
      </>
    ),
  },
  {
    id: 'logs',
    title: 'Logs and monitoring',
    content: (
      <>
        <p>
          The API uses structured operational logging at the configured level. The default
          configuration is <code>reconly_api=info,tower_http=info,sqlx=warn</code>; application
          logging is not designed to include uploaded records, supplier names, amounts or file
          contents. Do not enable verbose payload logging in a demo that could receive sensitive
          data.
        </p>
        <p>
          The supplied nginx configuration keeps access logging enabled. Nginx and the hosting
          platform may record IP address, requested URL, status, referrer and user-agent. Log
          retention depends on the container or hosting configuration.
        </p>
      </>
    ),
  },
  {
    id: 'hosting',
    title: 'Hosting and cross-border processing',
    content: (
      <>
        <p>
          The current demo is deployed with Vercel in region sin1 (Singapore) for the frontend,
          Render in Singapore (Southeast Asia) for the API, and Neon PostgreSQL in Asia Pacific
          (Singapore) for the database. Clerk provides authentication and organization membership
          as an external identity provider.
        </p>
        <p>
          Application data is therefore processed in Singapore, outside Malaysia. Vercel's global
          CDN, Clerk and Google Fonts may process data in other locations. Platform backup and
          log-retention configuration still requires operator confirmation. The demo does not claim
          that data is stored in Malaysia.
        </p>
      </>
    ),
  },
  {
    id: 'no-certifications',
    title: 'No certifications or compliance claims',
    content: (
      <p>
        Reconly does not claim ISO 27001, SOC 2, PCI DSS, HIPAA, GDPR certification, PDPA
        certification or any other security or compliance certification. References to the PDPA are
        descriptive of intended handling, not a claim of certification or legal compliance.
      </p>
    ),
  },
  {
    id: 'reporting',
    title: 'Reporting a security issue',
    content: (
      <>
        <p>
          Do not open a public issue for a suspected vulnerability. Follow the repository security
          policy and contact the maintainer privately. Do not include live financial data,
          credentials, personal data or confidential business information in a report.
        </p>
        <LegalContact />
      </>
    ),
  },
];

export function SecurityPage() {
  usePageMetadata(
    'Security & Data Handling | Reconly',
    'Security and data handling for the Reconly portfolio demo, including actual controls, known gaps, logging, hosting and cross-border processing.',
  );

  return (
    <LegalArticle
      title="Security & Data Handling"
      eyebrow="Legal & Trust"
      summary="How the Reconly portfolio demo handles uploaded data, what controls exist and which security limitations remain."
      version={LEGAL_VERSION}
      effectiveDate={LEGAL_EFFECTIVE_DATE}
      language="en"
      languageLabel="English"
      demoLabel="Portfolio demo"
      labels={ENGLISH_LABELS}
      sections={sections}
    />
  );
}
