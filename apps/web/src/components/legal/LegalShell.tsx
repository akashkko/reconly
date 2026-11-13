import { useEffect } from 'react';
import { ArrowLeft } from 'lucide-react';
import { Link, Outlet, useLocation } from 'react-router-dom';
import { DemoNotice } from '@/components/layout/DemoNotice';
import { SiteFooter } from '@/components/layout/SiteFooter';
import { LanguageToggle, ThemeToggle } from '@/components/HeaderPreferences';
import { useLanguage } from '@/lib/i18n';

export function LegalShell() {
  const location = useLocation();
  const { language } = useLanguage();

  useEffect(() => {
    window.scrollTo(0, 0);
  }, [location.pathname]);

  return (
    <div className="flex min-h-screen flex-col bg-background">
      <header className="border-b border-border bg-background/95">
        <div className="mx-auto flex min-h-16 w-full max-w-6xl items-center justify-between gap-4 px-4 py-2 sm:px-6">
          <Link to="/" className="flex items-center gap-2.5" aria-label="Reconly">
            <img
              src="/reconly-logo.svg"
              alt=""
              className="h-8 w-8 rounded-md object-cover ring-1 ring-black/10"
            />
            <span className="text-[17px] font-semibold tracking-tight">Reconly</span>
          </Link>
          <div className="flex items-center gap-2">
            <Link
              to="/"
              className="hidden items-center gap-1.5 text-xs font-medium text-muted-foreground transition-colors hover:text-foreground sm:flex"
            >
              <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
              {language === 'ms' ? 'Kembali ke aplikasi' : 'Back to app'}
            </Link>
            <LanguageToggle />
            <ThemeToggle />
          </div>
        </div>
      </header>

      <DemoNotice />

      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-10 sm:px-6 sm:py-14">
        <Outlet />
      </main>

      <SiteFooter />
    </div>
  );
}
