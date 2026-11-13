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
    id: 'scope',
    title: 'Scope of this notice',
    content: (
      <p>
        This notice explains the cookies, local storage and third-party requests used by the current
        Reconly portfolio demo. It is based on the application code in this repository. A hosted
        deployment or future change may add services; this notice must then be updated.
      </p>
    ),
  },
  {
    id: 'cookies',
    title: 'Cookies used by Reconly',
    content: (
      <>
        <p>
          <strong>Clerk sets session cookies for authentication.</strong> Clerk is the identity
          provider for sign-in, sessions and organization switching. Reconly does not set
          analytics, advertising, personalisation or cross-site tracking cookies of its own.
        </p>
        <p>
          The current demo is hosted with Vercel (sin1, Singapore), Render (Singapore) and Neon
          PostgreSQL (Asia Pacific, Singapore). Clerk processes authentication and organization
          data as an identity provider. Those providers may process request metadata or set their
          own operational cookies outside the application code. Their current cookie, log and
          backup configuration should be confirmed in the provider dashboards.
        </p>
      </>
    ),
  },
  {
    id: 'local-storage',
    title: 'Local storage used by Reconly',
    content: (
      <>
        <p>
          The browser may store the following values using localStorage. These values remain on the
          device until cleared and are not sent to the Reconly API unless you submit a search.
        </p>
        <div className="overflow-x-auto">
          <table className="legal-table">
            <thead>
              <tr>
                <th>Key</th>
                <th>Purpose</th>
                <th>Typical content</th>
                <th>Retention</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td data-label="Key">
                  <code>reconly.theme</code>
                </td>
                <td data-label="Purpose">Remembers light, dark or system theme preference.</td>
                <td data-label="Typical content">
                  <code>light</code>, <code>dark</code> or <code>system</code>
                </td>
                <td data-label="Retention">Until cleared in the browser.</td>
              </tr>
              <tr>
                <td data-label="Key">
                  <code>reconly.language</code>
                </td>
                <td data-label="Purpose">Remembers English or Bahasa Malaysia preference.</td>
                <td data-label="Typical content">
                  <code>en</code> or <code>ms</code>
                </td>
                <td data-label="Retention">Until cleared in the browser.</td>
              </tr>
              <tr>
                <td data-label="Key">
                  <code>reconly.recent-searches:&lt;user&gt;:&lt;organization&gt;</code>
                </td>
                <td data-label="Purpose">
                  Shows up to five recent search terms in the global search menu for the current
                  user and organization.
                </td>
                <td data-label="Typical content">
                  Text you typed into search, which may include supplier names.
                </td>
                <td data-label="Retention">
                  Until cleared in the search menu, on sign-out or organization switch, or in the
                  browser.
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p>
          Do not use sensitive search terms on a shared device. You can clear recent searches from
          the search menu and clear all site storage through your browser settings.
        </p>
      </>
    ),
  },
  {
    id: 'third-party-requests',
    title: 'Third-party font requests',
    content: (
      <>
        <p>
          The web app loads Inter and IBM Plex Mono from Google Fonts. Your browser sends a request
          to <code>fonts.googleapis.com</code> and <code>fonts.gstatic.com</code>; Google receives
          your IP address and browser request headers. This is a font request, not a Reconly
          analytics or advertising technology.
        </p>
        <p>
          Google&apos;s processing is governed by Google&apos;s own policies. The project does not
          control Google&apos;s cookies, logs or processing locations.
        </p>
      </>
    ),
  },
  {
    id: 'server-logs',
    title: 'Server access logs',
    content: (
      <p>
        The supplied Nginx configuration keeps access logging enabled. The server or hosting
        platform may record IP address, date and time, requested URL, HTTP status, referrer and
        user-agent. These logs support operations and security; they are not advertising or
        cross-site tracking.
      </p>
    ),
  },
  {
    id: 'analytics',
    title: 'No analytics or advertising',
    content: (
      <p>
        The current app does not include analytics scripts, advertising pixels, session replay,
        social media trackers or cross-site behavioural tracking. Reconly does not sell data or use
        it for advertising.
      </p>
    ),
  },
  {
    id: 'choices',
    title: 'Your choices',
    content: (
      <>
        <p>
          Clerk session cookies are required for signed-in use and are managed by Clerk. Reconly
          does not use optional tracking cookies, so there is no cookie consent banner for optional
          tracking. You can still manage or delete local storage and cookies through your browser
          settings.
        </p>
        <p>
          Blocking Google Fonts may change the appearance of the interface. Clearing localStorage
          resets your theme and language preferences.
        </p>
      </>
    ),
  },
  {
    id: 'changes',
    title: 'Changes to this notice',
    content: (
      <p>
        This notice may be updated if Reconly adds or removes cookies, local storage, analytics or
        third-party services. The version and effective date above will change.
      </p>
    ),
  },
  {
    id: 'contact',
    title: 'Contact',
    content: <LegalContact />,
  },
];

export function CookiePage() {
  usePageMetadata(
    'Cookie Notice | Reconly',
    'Cookie and local storage notice for the Reconly portfolio demo, including Clerk session cookies, localStorage and Google Fonts.',
  );

  return (
    <LegalArticle
      title="Cookie Notice"
      eyebrow="Legal & Trust"
      summary="What Reconly stores in your browser and which third-party requests the current demo makes."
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
