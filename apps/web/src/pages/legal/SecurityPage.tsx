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
          Reconly is a portfolio and demonstration project, not a commercial production service. The
          current application is a single-user CSV workspace with no authentication or
          multi-tenancy. It is not suitable for real financial records, confidential business
          information or personal data.
        </p>
        <p>
          <strong>Use synthetic data only.</strong> If a public demo is exposed, a no-authentication
          deployment can allow anyone who can reach the API to read, change, export or delete its
          data. CORS is a browser policy, not access control.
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
          <li>You select a CSV in the browser and send it to the Reconly API.</li>
          <li>The API validates the file and parses the rows in memory.</li>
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
        <li>Server-side CSV validation; invalid imports persist nothing.</li>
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
          <li>No authentication, user accounts, multi-tenancy or per-user authorisation.</li>
          <li>No application-level rate limiting or request throttling.</li>
          <li>No malware scanning of uploaded files; CSV is treated as untrusted input.</li>
          <li>No application-level encryption-at-rest configuration or encryption guarantee.</li>
          <li>No user-facing deletion, retention or data-subject request workflow.</li>
          <li>
            No authenticated identity in exception history; notes and status changes are not tied to
            a verified user.
          </li>
          <li>
            No hosted backup/restore verification or verified production hosting configuration in
            this repository.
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
          The local Compose stack runs on the machine where it is started. The repository's
          deployment guide supports a Vercel frontend, a Render API and a Neon or Supabase
          PostgreSQL database. A live hosted deployment, its provider, region and backup
          configuration are not verified by this repository.
        </p>
        <p>
          Where Vercel, Render, Neon, Supabase or Google Fonts are used, data may be processed
          outside Malaysia. The operator must confirm the active hosting region and any transfer
          safeguards before real personal data is processed. The demo does not claim that data is
          stored in Malaysia.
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
