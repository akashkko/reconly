import { useEffect, useState } from 'react';
import {
  ArrowUpRight,
  FileBarChart2,
  FileSearch,
  History,
  Home,
  Menu,
  Plus,
  ShieldAlert,
  Upload,
  X,
} from 'lucide-react';
import { Link, Outlet, useLocation } from 'react-router-dom';
import { GlobalSearch } from '@/components/GlobalSearch';
import { LanguageToggle, ThemeToggle } from '@/components/HeaderPreferences';
import { Button } from '@/components/ui/button';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';

const NAVIGATION = [
  { to: '/', label: 'Home', icon: Home },
  { to: '/reconciliations/new', label: 'New reconciliation', icon: Plus },
  { to: '/reconciliations', label: 'History', icon: History },
  { to: '/exceptions', label: 'Exceptions', icon: ShieldAlert },
  { to: '/imports', label: 'Imports', icon: Upload },
  { to: '/reports', label: 'Reports', icon: FileBarChart2 },
  { to: '/findings', label: 'Findings', icon: FileSearch },
];

function isNavigationActive(pathname: string, target: string): boolean {
  if (target === '/') {
    return pathname === '/';
  }
  if (target === '/reconciliations/new') {
    return pathname === '/reconciliations/new';
  }
  if (target === '/reconciliations') {
    return pathname === '/reconciliations' || /^\/reconciliations\/(?!new$|compare$)[^/]+$/.test(pathname);
  }
  return pathname.startsWith(target);
}

function PromoIllustration() {
  return (
    <svg
      viewBox="0 0 240 170"
      aria-hidden="true"
      className="absolute inset-x-0 bottom-0 h-[150px] w-full"
    >
      <defs>
        <linearGradient id="promo-card" x1="0" x2="1" y1="0" y2="1">
          <stop offset="0" stopColor="#c7d2fe" stopOpacity="0.82" />
          <stop offset="1" stopColor="#818cf8" stopOpacity="0.28" />
        </linearGradient>
        <radialGradient id="promo-glow">
          <stop offset="0" stopColor="#93c5fd" stopOpacity="0.9" />
          <stop offset="1" stopColor="#4338ca" stopOpacity="0" />
        </radialGradient>
        <filter id="promo-blur">
          <feGaussianBlur stdDeviation="9" />
        </filter>
      </defs>
      <ellipse cx="120" cy="142" rx="82" ry="22" fill="url(#promo-glow)" filter="url(#promo-blur)" />
      <g>
        <rect
          x="57"
          y="51"
          width="72"
          height="88"
          rx="8"
          fill="url(#promo-card)"
          stroke="rgba(255,255,255,0.3)"
          transform="rotate(-10 93 95)"
        />
        <rect
          x="109"
          y="45"
          width="72"
          height="88"
          rx="8"
          fill="url(#promo-card)"
          stroke="rgba(255,255,255,0.38)"
          transform="rotate(9 145 89)"
        />
        <rect
          x="83"
          y="38"
          width="76"
          height="94"
          rx="8"
          fill="url(#promo-card)"
          stroke="rgba(255,255,255,0.62)"
        />
        <g stroke="rgba(255,255,255,0.72)" strokeWidth="2" strokeLinecap="round">
          <line x1="98" y1="60" x2="144" y2="60" />
          <line x1="98" y1="70" x2="136" y2="70" />
          <line x1="98" y1="80" x2="147" y2="80" />
          <line x1="98" y1="90" x2="128" y2="90" />
        </g>
        <path d="M120 122l36 15-36 15-36-15z" fill="url(#promo-card)" stroke="rgba(255,255,255,0.55)" />
        <path d="M120 132l18 8-18 8-18-8z" fill="#bfdbfe" opacity="0.85" />
      </g>
      <circle cx="55" cy="34" r="2" fill="#c7d2fe" opacity="0.7" />
      <circle cx="191" cy="52" r="1.5" fill="#c7d2fe" opacity="0.6" />
      <circle cx="202" cy="112" r="2.5" fill="#93c5fd" opacity="0.5" />
    </svg>
  );
}

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  const location = useLocation();
  const { t } = useLanguage();

  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div className="flex h-16 shrink-0 items-center gap-2.5 px-5">
        <img
          src="/reconly-logo.svg"
          alt=""
          className="h-8 w-8 rounded-md object-cover ring-1 ring-black/10"
        />
        <p className="text-[17px] font-semibold tracking-tight text-black dark:text-white">Reconly</p>
      </div>

      <nav aria-label="Primary" className="mt-3 flex flex-col gap-1 px-3">
        {NAVIGATION.map((item) => {
          const Icon = item.icon;
          const isActive = isNavigationActive(location.pathname, item.to);
          return (
            <Link
              key={item.to}
              to={item.to}
              onClick={onNavigate}
              aria-current={isActive ? 'page' : undefined}
              className={cn(
                'group flex items-center gap-3 rounded-lg px-3 py-2.5 text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                isActive
                  ? 'bg-accent text-accent-foreground'
                  : 'text-sidebar-muted hover:bg-secondary hover:text-sidebar-foreground',
              )}
            >
              <Icon aria-hidden="true" className="h-4 w-4" />
              {t(item.label)}
            </Link>
          );
        })}
      </nav>

      <div className="mt-auto p-3 pt-8">
        <div className="relative overflow-hidden rounded-[18px] bg-gradient-to-b from-[#0a1a7a] via-[#08149c] to-[#4338ca] px-4 pb-[138px] pt-4 text-white shadow-[0_18px_35px_-20px_rgba(8,20,156,0.85)]">
          <div className="relative z-10 flex items-center gap-2">
            <span className="flex h-7 w-7 items-center justify-center rounded-md bg-white/95 p-1">
              <img src="/reconly-logo.svg" alt="" className="h-5 w-5 rounded-sm object-cover" />
            </span>
            <span className="text-[13px] font-semibold tracking-tight">Reconly</span>
          </div>
          <p className="relative z-10 mt-3 text-[13px] font-medium leading-snug">
            {t('Deterministic reconciliation.')}
            <br />
            {t('Complete clarity.')}
          </p>
          <Link
            to="/reconciliations/new"
            onClick={onNavigate}
            className="relative z-10 mt-3 inline-flex items-center gap-1 text-[11px] font-medium text-blue-100 transition-colors hover:text-white"
          >
            {t('Start a run')}
            <ArrowUpRight aria-hidden="true" className="h-3 w-3" />
          </Link>
          <div className="pointer-events-none absolute inset-x-0 bottom-0">
            <PromoIllustration />
          </div>
        </div>
      </div>
    </div>
  );
}

export function AppShell() {
  const [mobileOpen, setMobileOpen] = useState(false);
  const location = useLocation();
  const { t } = useLanguage();

  useEffect(() => {
    setMobileOpen(false);
  }, [location.pathname]);

  return (
    <div className="min-h-screen bg-background">
      <aside className="fixed inset-y-0 left-0 z-40 hidden w-[248px] border-r border-border bg-sidebar lg:block">
        <SidebarContent />
      </aside>

      {mobileOpen ? (
        <div className="fixed inset-0 z-50 lg:hidden">
          <div
            className="absolute inset-0 bg-foreground/20 backdrop-blur-[2px]"
            aria-hidden="true"
            onClick={() => setMobileOpen(false)}
          />
          <div
            role="dialog"
            aria-modal="true"
            aria-label="Navigation"
            className="absolute inset-y-0 left-0 w-72 max-w-[85%] animate-fade-in border-r border-border bg-sidebar"
          >
            <Button
              variant="ghost"
              size="icon"
              className="absolute right-2 top-2 z-10"
              aria-label={t('Close navigation')}
              onClick={() => setMobileOpen(false)}
            >
              <X aria-hidden="true" />
            </Button>
            <SidebarContent onNavigate={() => setMobileOpen(false)} />
          </div>
        </div>
      ) : null}

      <div className="lg:pl-[248px]">
        <header className="sticky top-0 z-30 flex h-16 items-center gap-2 border-b border-border bg-background/90 px-3 backdrop-blur dark:bg-background sm:gap-3 sm:px-6">
          <Button
            variant="ghost"
            size="icon"
            className="lg:hidden"
            aria-label={t('Open navigation')}
            aria-expanded={mobileOpen}
            onClick={() => setMobileOpen(true)}
          >
            <Menu aria-hidden="true" />
          </Button>

          <Link to="/" className="flex shrink-0 items-center gap-2 lg:hidden" aria-label={t('Reconly home')}>
            <img src="/reconly-logo.svg" alt="" className="h-6 w-6 rounded object-cover" />
          </Link>

          <div className="flex min-w-0 flex-1 justify-center px-1 sm:px-3 lg:justify-start">
            <GlobalSearch className="max-w-2xl" />
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <LanguageToggle />
            <ThemeToggle />
          </div>
        </header>

        <main className="mx-auto w-full max-w-[1240px] px-4 py-7 sm:px-6 sm:py-9 lg:px-8">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
