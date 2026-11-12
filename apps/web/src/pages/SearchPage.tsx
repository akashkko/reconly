import { useEffect, useMemo, useState } from 'react';
import {
  ArrowLeft,
  ArrowRight,
  ChevronDown,
  Filter,
  Loader2,
  Search,
  SlidersHorizontal,
} from 'lucide-react';
import { Link, useSearchParams } from 'react-router-dom';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { searchRecords } from '@/lib/api';
import { getActiveLanguage, translate, useLanguage } from '@/lib/i18n';
import {
  SUPPORTED_CURRENCIES,
  currencyName,
  formatDate,
  formatMoney,
  statusLabel,
} from '@/lib/format';
import { cn } from '@/lib/utils';
import {
  RECONCILIATION_STATUSES,
  isReconciliationStatus,
  type SearchQuery,
  type SearchResponse,
  type SearchResultItem,
} from '@/types';

const RECORD_TYPES: Array<{ value: SearchResultItem['record_type']; label: string }> = [
  { value: 'invoice', label: 'Invoices' },
  { value: 'payment', label: 'Payments' },
  { value: 'reconciliation', label: 'Runs' },
  { value: 'exception', label: 'Exceptions' },
  { value: 'supplier', label: 'Suppliers' },
];

const SORT_OPTIONS = [
  { value: 'relevance', label: 'Best match' },
  { value: 'date', label: 'Newest first' },
  { value: 'amount', label: 'Largest amount' },
] as const;

const STATUS_OPTIONS = [
  { value: 'open', label: 'Open' },
  { value: 'under_investigation', label: 'Under investigation' },
  { value: 'escalated', label: 'Escalated' },
  { value: 'resolved', label: 'Resolved' },
  { value: 'needs_review', label: 'Needs review' },
  { value: 'completed', label: 'Completed' },
] as const;

type FilterDraft = {
  q: string;
  types: string[];
  status: string;
  discrepancy_type: string;
  supplier: string;
  currency: string;
  date_from: string;
  date_to: string;
  min_amount: string;
  max_amount: string;
  invoice_number: string;
  payment_reference: string;
  period: string;
  sort: string;
};

function draftFromParams(params: URLSearchParams): FilterDraft {
  return {
    q: params.get('q') ?? '',
    types: (params.get('types') ?? '').split(',').filter(Boolean),
    status: params.get('status') ?? '',
    discrepancy_type: params.get('discrepancy_type') ?? '',
    supplier: params.get('supplier') ?? '',
    currency: params.get('currency') ?? '',
    date_from: params.get('date_from') ?? '',
    date_to: params.get('date_to') ?? '',
    min_amount: params.get('min_amount') ?? '',
    max_amount: params.get('max_amount') ?? '',
    invoice_number: params.get('invoice_number') ?? '',
    payment_reference: params.get('payment_reference') ?? '',
    period: params.get('period') ?? '',
    sort: params.get('sort') ?? 'relevance',
  };
}

function queryFromParams(params: URLSearchParams): SearchQuery {
  return {
    q: params.get('q') || undefined,
    types: params.get('types') || undefined,
    status: params.get('status') || undefined,
    discrepancy_type: params.get('discrepancy_type') || undefined,
    supplier: params.get('supplier') || undefined,
    currency: params.get('currency') || undefined,
    date_from: params.get('date_from') || undefined,
    date_to: params.get('date_to') || undefined,
    min_amount: params.get('min_amount') || undefined,
    max_amount: params.get('max_amount') || undefined,
    invoice_number: params.get('invoice_number') || undefined,
    payment_reference: params.get('payment_reference') || undefined,
    period: params.get('period') || undefined,
    sort: (params.get('sort') as SearchQuery['sort']) || undefined,
    page: Number(params.get('page') || '1'),
    page_size: 25,
  };
}

const TYPE_LABELS: Record<SearchResultItem['record_type'], string> = {
  invoice: 'Invoice',
  payment: 'Payment',
  reconciliation: 'Run',
  exception: 'Exception',
  supplier: 'Supplier',
};

const EXCEPTION_STATUS_LABELS: Record<string, string> = {
  open: 'Open',
  under_investigation: 'Under investigation',
  escalated: 'Escalated',
  resolved: 'Resolved',
};

function statusText(item: SearchResultItem): string | null {
  if (item.record_type === 'exception' && item.status) {
    return EXCEPTION_STATUS_LABELS[item.status] ?? item.status;
  }
  const value = item.status_detail ?? item.status;
  if (!value) {
    return null;
  }
  if (value === 'completed') return translate(getActiveLanguage(), 'Completed');
  if (value === 'needs_review') return translate(getActiveLanguage(), 'Needs review');
  if (value === 'imported') return translate(getActiveLanguage(), 'Imported');
  return isReconciliationStatus(value) ? statusLabel(value) : EXCEPTION_STATUS_LABELS[value] ?? value;
}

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

function ResultRow({ item }: { item: SearchResultItem }) {
  const { t } = useLanguage();
  const status = statusText(item);
  return (
    <Link
      to={resultPath(item)}
      className="group grid gap-3 border-b border-border px-4 py-3.5 transition-colors last:border-0 hover:bg-secondary/35 sm:grid-cols-[82px_minmax(0,1.6fr)_minmax(0,1fr)_150px_24px] sm:items-center sm:px-5"
    >
      <Badge variant="secondary" className="w-fit justify-center font-normal">
        {t(TYPE_LABELS[item.record_type])}
      </Badge>
      <div className="min-w-0">
        <p className="truncate text-[13px] font-medium text-foreground">{item.reference}</p>
        <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
          {item.supplier_name ?? item.description ?? t('No supplier recorded')}
        </p>
      </div>
      <div className="min-w-0">
        <p className="truncate text-[12px] text-foreground">{status ?? t('No status')}</p>
        <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
          {item.period_label
            ? t('Period {period}', { period: item.period_label })
            : item.source ?? '—'}
        </p>
      </div>
      <div className="sm:text-right">
        <p className="font-mono text-[12px] tabular-nums text-foreground">
          {item.amount ? formatMoney(item.amount, item.currency ?? 'MYR') : '—'}
        </p>
        <p className="mt-0.5 text-[11px] text-muted-foreground">
          {item.occurred_at ? formatDate(item.occurred_at) : item.currency ?? ''}
        </p>
      </div>
      <ArrowRight
        aria-hidden="true"
        className="hidden h-4 w-4 text-muted-foreground transition-transform group-hover:translate-x-0.5 sm:block"
      />
    </Link>
  );
}

export function SearchPage() {
  const { t } = useLanguage();
  const [searchParams, setSearchParams] = useSearchParams();
  const paramsKey = searchParams.toString();
  const [draft, setDraft] = useState<FilterDraft>(() => draftFromParams(searchParams));
  const [data, setData] = useState<SearchResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');

  const page = Math.max(1, Number(searchParams.get('page') ?? '1') || 1);
  const resultQuery = useMemo(() => queryFromParams(new URLSearchParams(paramsKey)), [paramsKey]);
  const hasFilters = useMemo(() => {
    const params = new URLSearchParams(paramsKey);
    return [...params.keys()].some((key) => key !== 'page' && key !== 'page_size');
  }, [paramsKey]);

  useEffect(() => {
    setDraft(draftFromParams(new URLSearchParams(paramsKey)));
  }, [paramsKey]);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    searchRecords(resultQuery)
      .then((response) => {
        if (active) {
          setData(response);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setData(null);
          setError(reason instanceof Error ? reason.message : t('Search could not be completed.'));
        }
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [resultQuery]);

  const apply = (next: FilterDraft = draft) => {
    const params = new URLSearchParams();
    if (next.q.trim()) params.set('q', next.q.trim());
    if (next.types.length > 0) params.set('types', next.types.join(','));
    for (const key of [
      'status',
      'discrepancy_type',
      'supplier',
      'currency',
      'date_from',
      'date_to',
      'min_amount',
      'max_amount',
      'invoice_number',
      'payment_reference',
      'period',
    ] as const) {
      const value = next[key].trim();
      if (value) params.set(key, value);
    }
    if (next.sort !== 'relevance') params.set('sort', next.sort);
    setSearchParams(params);
  };

  const reset = () => {
    const empty = draftFromParams(new URLSearchParams());
    setDraft(empty);
    setSearchParams(new URLSearchParams());
  };

  const toggleType = (type: string) => {
    setDraft((current) => ({
      ...current,
      types: current.types.includes(type)
        ? current.types.filter((entry) => entry !== type)
        : [...current.types, type],
    }));
  };

  const update = <K extends keyof FilterDraft>(key: K, value: FilterDraft[K]) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };

  const setPage = (nextPage: number) => {
    const next = new URLSearchParams(paramsKey);
    if (nextPage <= 1) next.delete('page');
    else next.set('page', String(nextPage));
    setSearchParams(next);
  };

  const totalPages = data ? Math.max(1, Math.ceil(data.total / data.page_size)) : 1;

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight">{t('Search')}</h1>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
            {t('Find invoices, payments, reconciliation runs, exceptions and suppliers across your history.')}
          </p>
        </div>
        <Link to="/reconciliations/new" className={buttonVariants({ variant: 'outline' })}>
          <Search aria-hidden="true" className="h-3.5 w-3.5" />
          {t('New run')}
        </Link>
      </div>

      <form
        className="flex gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          apply();
        }}
      >
        <div className="relative flex-1">
          <Search
            aria-hidden="true"
            className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
          />
          <Input
            value={draft.q}
            onChange={(event) => update('q', event.target.value)}
            placeholder={t('Search by invoice number, payment reference, supplier, period or exception ID')}
            className="h-10 pl-9"
            aria-label={t('Search query')}
          />
        </div>
        <Button type="submit" className="h-10">
          {t('Search')}
        </Button>
      </form>

      <div className="flex flex-wrap items-center gap-2 text-[12px] text-muted-foreground">
        <span>
          {loading ? t('Searching…') : data ? t('{count} results', { count: data.total }) : t('No results')}
        </span>
        {hasFilters ? (
          <button type="button" className="font-medium text-primary hover:underline" onClick={reset}>
            {t('Clear filters')}
          </button>
        ) : null}
      </div>

      <div className="grid gap-5 xl:grid-cols-[250px_minmax(0,1fr)]">
        <aside className="h-fit rounded-lg border border-border bg-card">
          <details open className="group">
            <summary className="flex cursor-pointer list-none items-center gap-2 border-b border-border px-4 py-3 text-[12px] font-semibold">
              <SlidersHorizontal aria-hidden="true" className="h-3.5 w-3.5 text-muted-foreground" />
              {t('Filters')}
              <ChevronDown
                aria-hidden="true"
                className="ml-auto h-3.5 w-3.5 text-muted-foreground transition-transform group-open:rotate-180"
              />
            </summary>
            <div className="space-y-4 p-4">
              <fieldset className="space-y-2">
                <legend className="text-[11px] font-medium text-muted-foreground">{t('Record type')}</legend>
                {RECORD_TYPES.map((recordType) => (
                  <label key={recordType.value} className="flex items-center gap-2 text-[12px]">
                    <input
                      type="checkbox"
                      checked={draft.types.includes(recordType.value)}
                      onChange={() => toggleType(recordType.value)}
                      className="h-3.5 w-3.5 rounded border-input accent-primary"
                    />
                    {t(recordType.label)}
                  </label>
                ))}
              </fieldset>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Status')}</Label>
                <Select value={draft.status} onChange={(event) => update('status', event.target.value)}>
                  <option value="">{t('Any status')}</option>
                  {STATUS_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {t(option.label)}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Discrepancy type')}</Label>
                <Select
                  value={draft.discrepancy_type}
                  onChange={(event) => update('discrepancy_type', event.target.value)}
                >
                  <option value="">{t('Any finding')}</option>
                  {RECONCILIATION_STATUSES.filter((status) => status !== 'matched').map((status) => (
                    <option key={status} value={status}>
                      {statusLabel(status)}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Currency')}</Label>
                <Select value={draft.currency} onChange={(event) => update('currency', event.target.value)}>
                  <option value="">{t('All currencies')}</option>
                  {SUPPORTED_CURRENCIES.map((currency) => (
                    <option key={currency} value={currency}>
                      {currency} — {currencyName(currency)}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('From')}</Label>
                  <Input
                    type="date"
                    value={draft.date_from}
                    onChange={(event) => update('date_from', event.target.value)}
                  />
                </div>
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('To')}</Label>
                  <Input
                    type="date"
                    value={draft.date_to}
                    onChange={(event) => update('date_to', event.target.value)}
                  />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('Min amount')}</Label>
                  <Input
                    inputMode="decimal"
                    value={draft.min_amount}
                    onChange={(event) => update('min_amount', event.target.value)}
                    placeholder="0.00"
                  />
                </div>
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('Max amount')}</Label>
                  <Input
                    inputMode="decimal"
                    value={draft.max_amount}
                    onChange={(event) => update('max_amount', event.target.value)}
                    placeholder="Any"
                  />
                </div>
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Invoice number')}</Label>
                <Input
                  value={draft.invoice_number}
                  onChange={(event) => update('invoice_number', event.target.value)}
                  placeholder="INV-1004"
                />
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Payment reference')}</Label>
                <Input
                  value={draft.payment_reference}
                  onChange={(event) => update('payment_reference', event.target.value)}
                  placeholder="PAY-2001"
                />
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Period')}</Label>
                <Input
                  value={draft.period}
                  onChange={(event) => update('period', event.target.value)}
                  placeholder="2026-11"
                />
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Supplier')}</Label>
                <Input
                  value={draft.supplier}
                  onChange={(event) => update('supplier', event.target.value)}
                  placeholder="Acme"
                />
              </div>

              <div className="space-y-1.5">
                <Label className="text-[11px] text-muted-foreground">{t('Sort by')}</Label>
                <Select value={draft.sort} onChange={(event) => update('sort', event.target.value)}>
                  {SORT_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {t(option.label)}
                    </option>
                  ))}
                </Select>
              </div>

              <div className="flex gap-2 border-t border-border pt-4">
                <Button type="button" size="sm" className="flex-1" onClick={() => apply()}>
                  <Filter aria-hidden="true" className="h-3.5 w-3.5" />
                  {t('Apply')}
                </Button>
                <Button type="button" size="sm" variant="outline" onClick={reset}>
                  {t('Clear')}
                </Button>
              </div>
            </div>
          </details>
        </aside>

        <section className="min-w-0 space-y-4">
          {error ? (
            <Alert variant="destructive">
              <AlertTitle>{t('Search could not be completed')}</AlertTitle>
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          ) : null}

          {loading && data === null ? (
            <div className="flex items-center gap-2 rounded-lg border border-border bg-card px-5 py-12 text-[13px] text-muted-foreground">
              <Loader2 aria-hidden="true" className="h-4 w-4 animate-spin" />
              Searching records…
            </div>
          ) : null}

          {!loading && data && data.items.length === 0 ? (
            <EmptyState
              icon={Search}
              title={t('No records found')}
              description={t('Try a broader query or clear one of the filters. Search covers invoices, payments, reconciliations, exceptions and suppliers.')}
              action={
                <Button variant="outline" onClick={reset}>
                  {t('Clear filters')}
                </Button>
              }
            />
          ) : null}

          {data && data.items.length > 0 ? (
            <div className={cn('overflow-hidden rounded-lg border border-border bg-card', loading && 'opacity-60')}>
              {data.items.map((item) => (
                <ResultRow key={`${item.record_type}-${item.id}`} item={item} />
              ))}
            </div>
          ) : null}

          {data && data.total > data.page_size ? (
            <div className="flex items-center justify-between gap-3 text-[12px] text-muted-foreground">
              <span>
                {t('Page {page} of {total}', { page, total: totalPages })}
              </span>
              <div className="flex gap-2">
                <Button
                  size="sm"
                  variant="outline"
                  disabled={page <= 1 || loading}
                  onClick={() => setPage(page - 1)}
                >
                  <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
                  {t('Previous')}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={page >= totalPages || loading}
                  onClick={() => setPage(page + 1)}
                >
                  {t('Next')}
                  <ArrowRight aria-hidden="true" className="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}
