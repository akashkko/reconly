import { useEffect, useState } from 'react';
import { LayoutDashboard, Menu, Plus, X } from 'lucide-react';
import { NavLink, Outlet, useLocation } from 'react-router-dom';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

const NAVIGATION = [
  { to: '/', label: 'Overview', icon: LayoutDashboard, end: true },
  { to: '/reconciliations/new', label: 'New reconciliation', icon: Plus, end: false },
];

function SidebarContent({ onNavigate }: { onNavigate?: () => void }) {
  return (
    <div className="flex h-full flex-col">
      <div className="flex h-14 items-center gap-2.5 px-5">
        <span className="flex h-7 w-7 items-center justify-center rounded-md bg-foreground text-[12px] font-semibold text-background">
          R
        </span>
        <p className="text-[14px] font-semibold tracking-tight text-sidebar-foreground">Reconly</p>
      </div>

      <nav aria-label="Primary" className="mt-3 flex flex-1 flex-col gap-0.5 px-3">
        {NAVIGATION.map((item) => {
          const Icon = item.icon;
          return (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              onClick={onNavigate}
              className={({ isActive }) =>
                cn(
                  'flex items-center gap-2.5 rounded-md px-2.5 py-2 text-[13px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                  isActive
                    ? 'bg-accent text-accent-foreground'
                    : 'text-sidebar-muted hover:bg-secondary hover:text-sidebar-foreground',
                )
              }
            >
              <Icon aria-hidden="true" className="h-4 w-4" />
              {item.label}
            </NavLink>
          );
        })}
      </nav>

      <div className="border-t border-border p-4">
        <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          CSV workspace
        </p>
        <p className="mt-1.5 text-[11px] leading-relaxed text-muted-foreground">
          MYR · USD · EUR · INR · GBP
        </p>
        <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
          Currencies reconcile independently and are never converted.
        </p>
      </div>
    </div>
  );
}

export function AppShell() {
  const [mobileOpen, setMobileOpen] = useState(false);
  const location = useLocation();

  useEffect(() => {
    setMobileOpen(false);
  }, [location.pathname]);

  return (
    <div className="min-h-screen bg-background">
      <aside className="fixed inset-y-0 left-0 z-40 hidden w-[236px] border-r border-border bg-sidebar lg:block">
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
              className="absolute right-2 top-2"
              aria-label="Close navigation"
              onClick={() => setMobileOpen(false)}
            >
              <X aria-hidden="true" />
            </Button>
            <SidebarContent onNavigate={() => setMobileOpen(false)} />
          </div>
        </div>
      ) : null}

      <div className="lg:pl-[236px]">
        <header className="sticky top-0 z-30 flex h-14 items-center gap-3 border-b border-border bg-background/85 px-4 backdrop-blur sm:px-6 lg:px-8">
          <Button
            variant="ghost"
            size="icon"
            className="lg:hidden"
            aria-label="Open navigation"
            aria-expanded={mobileOpen}
            onClick={() => setMobileOpen(true)}
          >
            <Menu aria-hidden="true" />
          </Button>

          <span className="text-[13px] font-medium text-muted-foreground lg:hidden">Reconly</span>

          <p className="hidden text-[12px] font-medium text-muted-foreground lg:block">
            Reconciliation workspace
          </p>
        </header>

        <main className="mx-auto w-full max-w-[1240px] px-4 py-7 sm:px-6 sm:py-9 lg:px-8">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
