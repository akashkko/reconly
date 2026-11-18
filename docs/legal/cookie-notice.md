# Reconly Cookie Notice

| Field | Value |
| --- | --- |
| Version | 1.2 |
| Effective date | 18 November 2026 |
| Status | Portfolio/demo notice |
| Review status | Not legal advice; professional review required before commercial use |

## Scope

This notice explains the cookies, local storage and third-party requests used by the current Reconly
portfolio demo. It is based on the application code in this repository. A hosted deployment or future
change may add services; this notice must then be updated.

## Cookies used by Reconly

**Clerk sets session cookies for authentication.** Clerk is the identity provider for sign-in,
sessions and organization switching. Reconly does not set analytics, advertising, personalisation or
cross-site tracking cookies of its own.

The current demo is hosted with Vercel (sin1, Singapore), Render (Singapore) and Neon PostgreSQL
(Asia Pacific, Singapore). Clerk processes authentication and organization data as an identity
provider. Those providers may process request metadata or set their own operational cookies outside
the application code. Their current cookie, log and backup configuration should be confirmed in the
provider dashboards.

## Local storage

| Key | Purpose | Typical content | Retention |
| --- | --- | --- | --- |
| `reconly.theme` | Remembers light, dark or system theme preference. | `light`, `dark`, `system` | Until cleared in the browser. |
| `reconly.language` | Remembers English or Bahasa Malaysia preference. | `en`, `ms` | Until cleared in the browser. |
| `reconly.recent-searches:<user>:<organization>` | Shows up to five recent search terms for the signed-in user and organization. | Text typed into search, possibly supplier names. | Until cleared in the search menu, on sign-out or organization switch, or in the browser. |

These values remain on the device and are not sent to the Reconly API unless you submit a search. Do
not use sensitive search terms on a shared device. Clear recent searches in the search menu or clear
site storage in your browser.

## Third-party font requests

The web app loads Inter and IBM Plex Mono from Google Fonts. Your browser sends requests to
`fonts.googleapis.com` and `fonts.gstatic.com`; Google receives your IP address and browser request
headers. This is a font request, not a Reconly analytics or advertising technology. Google's own
policies govern its processing.

## Server access logs

The supplied Nginx configuration keeps access logging enabled. The server or hosting platform may
record IP address, date/time, requested URL, HTTP status, referrer and user-agent. These logs support
operations and security; they are not advertising or cross-site tracking.

## Analytics and advertising

The current app does not include analytics scripts, advertising pixels, session replay, social media
trackers or cross-site behavioural tracking. Reconly does not sell data or use it for advertising.

## Choices and changes

Reconly does not set its own application cookies, so there is no cookie consent banner for optional
tracking. Clerk authentication cookies are required to sign in and use the application. You can
manage or delete local storage and cookies through browser settings; clearing Clerk cookies signs
you out. Blocking Google Fonts may change the interface appearance; clearing localStorage resets
theme and language preferences.

This notice may be updated if Reconly adds or removes cookies, local storage, analytics or
third-party services. The version and effective date above will change.

## Contact

For privacy enquiries, open a non-sensitive issue in the [Reconly GitHub issue
tracker](https://github.com/akashkko/reconly/issues) and ask for a private channel. Do not include
personal data, financial records or confidential information in a public issue. For security reports,
follow [SECURITY.md](https://github.com/akashkko/reconly/blob/main/SECURITY.md) and do not open a
public issue for a suspected vulnerability.
