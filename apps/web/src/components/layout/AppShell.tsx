import { useEffect, useState } from 'react';
import {
  FileBarChart2,
  FileSearch,
  History,
  Home,
  Menu,
  Plus,
  ShieldAlert,
  Upload,
  Users,
  X,
} from 'lucide-react';
import { Link, Outlet, useLocation } from 'react-router-dom';
import { AuthControls } from '@/components/auth/AuthWidgets';
import { GlobalSearch } from '@/components/GlobalSearch';
import { LanguageToggle, ThemeToggle } from '@/components/HeaderPreferences';
import { SiteFooter } from '@/components/layout/SiteFooter';
import { PairedMark } from '@/components/PairedMark';
import { Button } from '@/components/ui/button';
import { useAppAuth } from '@/lib/auth/context';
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
  { to: '/settings/members', label: 'Members', icon: Users },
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

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  const location = useLocation();
  const { t } = useLanguage();
  const auth = useAppAuth();
  const permissions = auth.me?.organization?.permissions ?? [];
  const navigation = NAVIGATION.filter((item) => {
    if (item.to === '/settings/members') {
      return permissions.includes('members.read');
    }
    if (item.to === '/reconciliations/new') {
      return permissions.includes('imports.create');
    }
    return true;
  });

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

      <nav aria-label="Primary" className="mt-2 flex flex-col gap-0.5 px-3">
        {navigation.map((item) => {
          const Icon = item.icon;
          const isActive = isNavigationActive(location.pathname, item.to);
          return (
            <Link
              key={item.to}
              to={item.to}
              onClick={onNavigate}
              aria-current={isActive ? 'page' : undefined}
              className={cn(
                'group flex h-9 items-center gap-3 rounded-lg px-3 text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                isActive
                  ? 'bg-secondary text-foreground'
                  : 'text-sidebar-muted hover:bg-secondary/60 hover:text-sidebar-foreground',
              )}
            >
              <Icon aria-hidden="true" className="h-4 w-4" />
              {t(item.label)}
            </Link>
          );
        })}
      </nav>

      <div className="mt-auto border-t border-border/70 px-5 py-4">
        <div className="flex items-center gap-2 text-[11px] text-muted-foreground">
          <PairedMark className="h-4 w-4 text-primary" />
          <span>{t('Every match carries its evidence')}</span>
        </div>
      </div>
    </div>
  );
}

export function AppShell() {
  const [mobileOpen, setMobileOpen] = useState(false);
  const location = useLocation();
  const auth = useAppAuth();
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

      <div className="flex min-h-screen flex-col lg:pl-[248px]">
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
            <AuthControls />
          </div>
        </header>

        <main className="mx-auto w-full max-w-[1240px] flex-1 px-4 py-7 sm:px-6 sm:py-9 lg:px-8">
          <div key={auth.orgId ?? 'no-organization'} className="contents">
            <Outlet />
          </div>
        </main>

        <SiteFooter />
      </div>
    </div>
  );
}
