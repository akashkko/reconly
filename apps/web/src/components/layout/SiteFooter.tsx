import { Link } from 'react-router-dom';
import { useLanguage } from '@/lib/i18n';

const LEGAL_LINKS = [
  {
    en: 'Privacy Notice',
    ms: 'Notis Privasi',
    to: '/legal/privacy',
  },
  {
    en: 'Terms of Use',
    ms: 'Terma Penggunaan',
    to: '/legal/terms',
  },
  {
    en: 'Cookie Notice',
    ms: 'Notis Kuki',
    to: '/legal/cookies',
  },
  {
    en: 'Security & Data Handling',
    ms: 'Keselamatan & Pengendalian Data',
    to: '/legal/security',
  },
];

export function SiteFooter() {
  const { language } = useLanguage();
  const isMalay = language === 'ms';
  const year = new Date().getFullYear();

  return (
    <footer className="border-t border-border bg-sidebar/40">
      <div className="mx-auto flex w-full max-w-[1240px] flex-col gap-8 px-4 py-8 sm:px-6 md:flex-row md:items-start md:justify-between lg:px-8">
        <div className="max-w-md">
          <Link to="/" className="inline-flex items-center gap-2.5" aria-label="Reconly">
            <img src="/reconly-logo.svg" alt="" className="h-7 w-7 rounded-md object-cover ring-1 ring-black/10" />
            <span className="text-sm font-semibold tracking-tight text-foreground">Reconly</span>
          </Link>
          <p className="mt-3 text-xs leading-relaxed text-muted-foreground">
            {isMalay
              ? 'Projek portfolio dan demo, bukan perkhidmatan SaaS komersial. Gunakan data sintetik sahaja.'
              : 'A portfolio and demonstration project, not a commercial SaaS service. Use synthetic data only.'}
          </p>
          <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground/80">
            {isMalay
              ? `© ${year} Projek portfolio Reconly. Dokumen ini bukan nasihat guaman.`
              : `© ${year} Reconly portfolio project. These documents are not legal advice.`}
          </p>
        </div>

        <nav aria-label={isMalay ? 'Perundangan dan kepercayaan' : 'Legal and trust'} className="md:min-w-[280px]">
          <p className="text-[11px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
            {isMalay ? 'Perundangan & Kepercayaan' : 'Legal & Trust'}
          </p>
          <ul className="mt-3 grid gap-x-6 gap-y-2 sm:grid-cols-2 md:grid-cols-1">
            {LEGAL_LINKS.map((link) => (
              <li key={link.to}>
                <Link
                  to={link.to}
                  className="text-xs text-muted-foreground underline-offset-4 transition-colors hover:text-foreground hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                >
                  {isMalay ? link.ms : link.en}
                </Link>
              </li>
            ))}
          </ul>
        </nav>
      </div>
    </footer>
  );
}
