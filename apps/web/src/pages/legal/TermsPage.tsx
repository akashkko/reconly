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
    id: 'acceptance',
    title: 'Acceptance of these terms',
    content: (
      <>
        <p>
          These Terms of Use govern access to the Reconly portfolio demo and its documentation. By
          accessing or using the demo, you agree to these terms. If you do not agree, do not use the
          demo.
        </p>
        <p>
          The source code is available under the MIT License. These terms govern the hosted demo,
          documentation and Reconly branding; they do not reduce rights you receive under the MIT
          License.
        </p>
      </>
    ),
  },
  {
    id: 'portfolio-status',
    title: 'Portfolio demo, not a company',
    content: (
      <>
        <p>
          Reconly is an independent portfolio and demonstration project. It is not a registered
          company, incorporated entity, commercial SaaS service or legal advice provider. No
          registered business address, company number or legal representative is claimed.
        </p>
        <p>
          The demo is provided to show the reconciliation workflow and the project's engineering. It
          is not a production accounting system and must not be used for live financial operations.
        </p>
      </>
    ),
  },
  {
    id: 'permitted-use',
    title: 'Permitted use and prohibited data',
    content: (
      <>
        <p>
          You may use the demo to evaluate the project, explore the interface and run the supplied
          synthetic sample data. You must not use it to process real financial records, confidential
          business information, personal data, bank account details, payment card data or any
          information you are not authorised to disclose.
        </p>
        <p>You must not use the demo to:</p>
        <ul>
          <li>violate any law or the rights of another person;</li>
          <li>attempt unauthorised access to the application, database or hosting environment;</li>
          <li>disrupt, overload or interfere with the demo or its providers;</li>
          <li>upload malware, malicious code or harmful content; or</li>
          <li>misrepresent Reconly as your own product or imply endorsement.</li>
        </ul>
      </>
    ),
  },
  {
    id: 'uploads',
    title: 'Uploaded content and public exposure',
    content: (
      <>
        <p>
          You are responsible for ensuring that you have the rights and lawful basis to provide any
          content you upload. Reconly uses Clerk for authentication and organization-scoped access,
          and uploaded content is normally limited to members of the active organization. The demo
          is still a portfolio project: do not treat uploaded content as confidential, and do not
          upload real financial records or personal data.
        </p>
        <p>
          If you upload content despite the restriction in these terms, you grant the project
          maintainer a limited licence to host, process, display and export that content solely to
          operate the demo. You acknowledge that no confidentiality or privacy expectation applies to
          such an upload and that you accept the associated risk.
        </p>
      </>
    ),
  },
  {
    id: 'intellectual-property',
    title: 'Intellectual property',
    content: (
      <>
        <p>
          The Reconly source code is licensed under the MIT License. The Reconly name, logo, visual
          design, documentation, sample data and other project branding remain the property of the
          project maintainer or their licensors. No trademark or branding licence is granted except
          to refer accurately to the Reconly project.
        </p>
        <p>
          Third-party components and fonts remain subject to their own licences, including the
          DejaVu font licence included with the project.
        </p>
      </>
    ),
  },
  {
    id: 'no-professional-advice',
    title: 'No professional advice; verify outputs',
    content: (
      <p>
        Reconly performs deterministic calculations on the data provided. It does not provide
        accounting, audit, tax, legal, investment or other professional advice. Match results,
        discrepancies, exception explanations and exports may be incomplete or incorrect. You are
        responsible for independently verifying any output before relying on it.
      </p>
    ),
  },
  {
    id: 'third-parties',
    title: 'Third-party services',
    content: (
      <>
        <p>
          The demo may rely on third-party services for hosting, database, font delivery,
          authentication and source hosting, including Vercel (sin1, Singapore), Render
          (Singapore), Neon PostgreSQL (Asia Pacific, Singapore), Clerk, Google Fonts and GitHub
          where those services are used. Those services are governed by their own terms and privacy
          notices.
        </p>
        <p>
          The project does not control third-party availability, processing locations or security
          practices.
        </p>
      </>
    ),
  },
  {
    id: 'availability',
    title: 'Availability and changes',
    content: (
      <p>
        The demo is provided on an experimental, best-efforts basis. It may be changed, suspended or
        discontinued at any time without notice. No service level, uptime commitment, support
        commitment or data-retention guarantee is provided.
      </p>
    ),
  },
  {
    id: 'disclaimer',
    title: 'Disclaimer of warranties',
    content: (
      <p>
        To the maximum extent permitted by law, the demo and its documentation are provided
        &quot;as is&quot; and &quot;as available&quot; without warranties of any kind, whether
        express, implied or statutory, including implied warranties of merchantability, fitness for
        a particular purpose, accuracy, non-infringement or uninterrupted availability.
      </p>
    ),
  },
  {
    id: 'liability',
    title: 'Limitation of liability',
    content: (
      <p>
        To the maximum extent permitted by law, the project maintainer will not be liable for any
        indirect, incidental, special, consequential or punitive loss, or for loss of data, profits,
        business, goodwill or anticipated savings, arising from or connected with the demo. Nothing
        in these terms excludes liability that cannot lawfully be excluded or limited under
        applicable law.
      </p>
    ),
  },
  {
    id: 'governing-law',
    title: 'Governing law',
    content: (
      <p>
        These terms are intended to be governed by the laws of Malaysia. Any dispute is subject to
        the applicable courts of Malaysia, unless mandatory law requires otherwise. This choice
        should be reviewed by a qualified legal professional before commercial use.
      </p>
    ),
  },
  {
    id: 'changes',
    title: 'Changes to these terms',
    content: (
      <p>
        These terms may be updated from time to time. The version and effective date above will
        change. Continued use after an update is subject to the revised terms.
      </p>
    ),
  },
  {
    id: 'contact',
    title: 'Contact',
    content: <LegalContact />,
  },
];

export function TermsPage() {
  usePageMetadata(
    'Terms of Use | Reconly',
    'Terms of Use for the Reconly portfolio demo, including permitted use, uploaded content, intellectual property, disclaimers and liability.',
  );

  return (
    <LegalArticle
      title="Terms of Use"
      eyebrow="Legal & Trust"
      summary="The rules for using the Reconly portfolio demo, including the prohibition on real financial or personal data."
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
