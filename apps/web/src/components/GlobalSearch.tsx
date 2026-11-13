import { useEffect, useMemo, useRef, useState } from 'react';
import { Clock3, Loader2, Search, X } from 'lucide-react';
import { useLocation, useNavigate } from 'react-router-dom';
import { searchRecords } from '@/lib/api';
import { useAppAuth } from '@/lib/auth/context';
import { formatDate } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import {
  clearRecentSearches,
  readRecentSearches,
  rememberRecentSearch,
} from '@/lib/recentSearches';
import { cn } from '@/lib/utils';
import type { SearchResultItem } from '@/types';

const TYPE_LABELS: Record<SearchResultItem['record_type'], string> = {
  invoice: 'Invoice',
  payment: 'Payment',
  reconciliation: 'Run',
  exception: 'Exception',
  supplier: 'Supplier',
};

function resultPath(item: SearchResultItem): string {
  if (item.record_type === 'reconciliation') {
    return `/reconciliations/${item.id}`;
  }
  if (item.record_type === 'exception') {
    return `/exceptions/${item.id}`;
  }
  if (item.record_type === 'invoice' || item.record_type === 'payment') {
    return `/records/${item.record_type}/${item.id}`;
  }
  return `/search?q=${encodeURIComponent(item.reference)}&types=supplier`;
}

function resultMeta(item: SearchResultItem): string {
  return [item.supplier_name, item.status_detail ?? item.status, item.occurred_at ? formatDate(item.occurred_at) : null]
    .filter(Boolean)
    .join(' · ');
}

export function GlobalSearch({ className }: { className?: string }) {
  const { t } = useLanguage();
  const auth = useAppAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const scope = useMemo(
    () => ({ userId: auth.userId, orgId: auth.orgId }),
    [auth.orgId, auth.userId],
  );
  const containerRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [value, setValue] = useState('');
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<SearchResultItem[]>([]);
  const [recent, setRecent] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [searchError, setSearchError] = useState('');

  useEffect(() => {
    setRecent(readRecentSearches(scope));
  }, [scope]);

  useEffect(() => {
    setOpen(false);
    if (location.pathname === '/search') {
      setValue(new URLSearchParams(location.search).get('q') ?? '');
    }
  }, [location.pathname, location.search]);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const isTyping =
        target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA' || target?.isContentEditable;
      if (event.key === '/' && !isTyping) {
        event.preventDefault();
        inputRef.current?.focus();
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, []);

  useEffect(() => {
    if (!open) {
      return;
    }
    const query = value.trim();
    if (query.length < 2) {
      setItems([]);
      setSearchError('');
      setLoading(false);
      return;
    }

    let active = true;
    setLoading(true);
    setSearchError('');
    const timer = window.setTimeout(() => {
      searchRecords({ q: query, page_size: 6 })
        .then((response) => {
          if (active) {
            setItems(response.items);
          }
        })
        .catch((reason: unknown) => {
          if (active) {
            setItems([]);
            setSearchError(
              reason instanceof Error
                ? reason.message
                : t('Search could not be completed.'),
            );
          }
        })
        .finally(() => {
          if (active) {
            setLoading(false);
          }
        });
    }, 220);

    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [open, value]);

  const goToFullSearch = () => {
    const query = value.trim();
    if (query) {
      rememberRecentSearch(scope, query);
      setRecent(readRecentSearches(scope));
    }
    setOpen(false);
    navigate(`/search${query ? `?q=${encodeURIComponent(query)}` : ''}`);
  };

  const selectResult = (item: SearchResultItem) => {
    if (item.record_type === 'supplier' || value.trim()) {
      rememberRecentSearch(scope, item.record_type === 'supplier' ? item.reference : value);
    }
    setOpen(false);
    navigate(resultPath(item));
  };

  const chooseRecent = (entry: string) => {
    setValue(entry);
    rememberRecentSearch(scope, entry);
    setRecent(readRecentSearches(scope));
    setOpen(true);
    inputRef.current?.focus();
  };

  const showRecent = open && value.trim().length === 0 && recent.length > 0;
  const showResults = open && value.trim().length >= 2;

  return (
    <div
      ref={containerRef}
      className={cn('relative w-full', className)}
      onBlur={(event) => {
        if (!containerRef.current?.contains(event.relatedTarget as Node | null)) {
          setOpen(false);
        }
      }}
    >
      <form
        role="search"
        onSubmit={(event) => {
          event.preventDefault();
          goToFullSearch();
        }}
      >
        <div className="relative">
          <Search
            aria-hidden="true"
            className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
          />
          <input
            ref={inputRef}
            value={value}
            onChange={(event) => {
              setValue(event.target.value);
              setOpen(true);
            }}
            onFocus={() => setOpen(true)}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                setOpen(false);
                inputRef.current?.blur();
              }
            }}
            aria-label={t('Search invoices, payments, exceptions and reconciliations')}
            placeholder={t('Search records')}
            className="h-10 w-full rounded-lg border border-input bg-card pl-9 pr-16 text-[13px] outline-none transition-shadow placeholder:text-muted-foreground focus:border-primary/40 focus:ring-2 focus:ring-ring/15 dark:border-[#3a3a3a] dark:bg-[#2b2b2b]"
          />
          {value ? (
            <button
              type="button"
              aria-label={t('Clear search')}
              className="absolute right-9 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground"
              onClick={() => {
                setValue('');
                setItems([]);
                inputRef.current?.focus();
              }}
            >
              <X aria-hidden="true" className="h-3.5 w-3.5" />
            </button>
          ) : (
            <kbd className="pointer-events-none absolute right-3 top-1/2 hidden -translate-y-1/2 rounded border border-border bg-secondary px-1.5 py-0.5 font-sans text-[10px] text-muted-foreground sm:block">
              /
            </kbd>
          )}
        </div>
      </form>

      {showRecent ? (
        <div className="absolute left-0 right-0 top-[calc(100%+6px)] z-50 overflow-hidden rounded-lg border border-border bg-popover shadow-xl shadow-foreground/5">
          <div className="flex items-center justify-between px-3 py-2">
            <span className="text-[10px] font-semibold uppercase tracking-[0.08em] text-muted-foreground">
              {t('Recent searches')}
            </span>
            <button
              type="button"
              className="text-[10px] text-muted-foreground hover:text-foreground"
              onClick={() => {
                clearRecentSearches();
                setRecent([]);
              }}
            >
              {t('Clear')}
            </button>
          </div>
          <div className="pb-1">
            {recent.map((entry) => (
              <button
                key={entry}
                type="button"
                className="flex w-full items-center gap-2 px-3 py-2 text-left text-[12px] hover:bg-secondary"
                onClick={() => chooseRecent(entry)}
              >
                <Clock3 aria-hidden="true" className="h-3.5 w-3.5 text-muted-foreground" />
                <span className="truncate">{entry}</span>
              </button>
            ))}
          </div>
        </div>
      ) : null}

      {showResults ? (
        <div className="absolute left-0 right-0 top-[calc(100%+6px)] z-50 overflow-hidden rounded-lg border border-border bg-popover shadow-xl shadow-foreground/5">
          {loading ? (
            <div className="flex items-center gap-2 px-3 py-4 text-[12px] text-muted-foreground">
              <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
              {t('Searching…')}
            </div>
          ) : searchError ? (
            <div className="px-3 py-4 text-[12px] text-destructive">{searchError}</div>
          ) : items.length === 0 ? (
            <div className="px-3 py-4 text-[12px] text-muted-foreground">
              {t('No records matched “{query}”.', { query: value.trim() })}
            </div>
          ) : (
            <div className="max-h-[360px] overflow-y-auto py-1">
              {items.map((item) => (
                <button
                  key={`${item.record_type}-${item.id}`}
                  type="button"
                  className="flex w-full items-start gap-3 px-3 py-2.5 text-left hover:bg-secondary"
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => selectResult(item)}
                >
                  <span className="mt-0.5 inline-flex min-w-[58px] justify-center rounded border border-border bg-secondary px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground">
                    {t(TYPE_LABELS[item.record_type])}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[12px] font-medium text-foreground">
                      {item.reference}
                    </span>
                    <span className="mt-0.5 block truncate text-[11px] text-muted-foreground">
                      {resultMeta(item) || 'No additional details'}
                    </span>
                  </span>
                  {item.amount ? (
                    <span className="shrink-0 font-mono text-[11px] tabular-nums text-foreground">
                      {item.amount} {item.currency}
                    </span>
                  ) : null}
                </button>
              ))}
            </div>
          )}
          <button
            type="button"
            className="w-full border-t border-border px-3 py-2 text-left text-[11px] font-medium text-primary hover:bg-secondary"
            onMouseDown={(event) => event.preventDefault()}
            onClick={goToFullSearch}
          >
            {t('View all results for “{query}”', { query: value.trim() })}
          </button>
        </div>
      ) : null}
    </div>
  );
}
