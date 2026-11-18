import { useEffect, useMemo, useState } from 'react';
import { ArrowUpRight, Plus, RefreshCw } from 'lucide-react';
import { Link, useNavigate } from 'react-router-dom';
import { AnalyticsBento } from '@/components/ui/analytics-bento';
import { CurrencySelect } from '@/components/CurrencySelect';
import { PairedMark } from '@/components/PairedMark';
import { CurrencyTotals } from '@/components/CurrencyTotals';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { getAnalytics, listReconciliations } from '@/lib/api';
import { formatDateTime, formatMoney, statusLabel } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type {
  AnalyticsResponse,
  ReconciliationListItem,
  ReconciliationStatus,
} from '@/types';

const RANGE_OPTIONS = [
  { value: '30', label: 'Last 30 days' },
  { value: '90', label: 'Last 90 days' },
  { value: '365', label: 'Last 12 months' },
] as const;

function isoDate(date: Date): string {
  return date.toISOString().slice(0, 10);
}

function rangeFromDays(days: number): { from: string; to: string } {
  const to = new Date();
  const from = new Date(to);
  from.setUTCDate(from.getUTCDate() - (days - 1));
  return { from: isoDate(from), to: isoDate(to) };
}

function monthLabel(month: string, language: 'en' | 'ms'): string {
  const date = new Date(`${month}T00:00:00Z`);
  return new Intl.DateTimeFormat(language === 'ms' ? 'ms-MY' : 'en-MY', {
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(date);
}

function monthBounds(month: string): { from: string; to: string } {
  const date = new Date(`${month}T00:00:00Z`);
  const year = date.getUTCFullYear();
  const monthIndex = date.getUTCMonth();
  const end = new Date(Date.UTC(year, monthIndex + 1, 0));
  return { from: month, to: isoDate(end) };
}

function RunOutcome({ item }: { item: ReconciliationListItem }) {
  const { t } = useLanguage();
  const hasReview = item.summary.review_required > 0;

  return (
    <div>
      <p className="text-[13px] text-foreground">
        {t('{matched} of {total} invoices matched', {
          matched: item.summary.matched,
          total: item.summary.invoices_total,
        })}
      </p>
      <p className="mt-0.5 flex items-center gap-1.5 text-[11px] text-muted-foreground">
        <span
          aria-hidden="true"
          className={cn('h-1 w-1 rounded-full', hasReview ? 'bg-warning' : 'bg-success')}
        />
        {hasReview
          ? t('{count} need review', { count: item.summary.review_required })
          : t('No review required')}
      </p>
    </div>
  );
}

function AnalyticsSkeleton() {
  return (
    <div className="grid grid-cols-12 gap-4" aria-label="Loading analytics">
      {[0, 1, 2, 3].map((item) => (
        <div
          key={item}
          className={cn(
            'rounded-[20px] border border-border bg-card p-5 sm:p-6',
            item < 2 ? 'col-span-12 lg:col-span-6' : 'col-span-12 lg:col-span-6',
          )}
        >
          <Skeleton className="h-3 w-28" />
          <Skeleton className="mt-3 h-8 w-32" />
          <Skeleton className="mt-4 h-[150px] w-full rounded-xl" />
        </div>
      ))}
    </div>
  );
}

function RecentRuns({
  items,
  loading,
  onRefresh,
}: {
  items: ReconciliationListItem[];
  loading: boolean;
  onRefresh: () => void;
}) {
  const { t } = useLanguage();
  const isCompact = useMediaQuery('(max-width: 1199px)');
  const recent = useMemo(
    () =>
      [...items]
        .sort((left, right) => right.created_at.localeCompare(left.created_at))
        .slice(0, 8),
    [items],
  );

  return (
    <Card className="rounded-2xl">
      <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
        <div>
          <h2 className="text-[15px] font-semibold tracking-tight">{t('Recent runs')}</h2>
          <p className="mt-0.5 text-[12px] text-muted-foreground">
            {t('Latest runs across all currencies')}
          </p>
        </div>
        <Button variant="ghost" size="sm" onClick={onRefresh} disabled={loading}>
          <RefreshCw aria-hidden="true" className={cn('h-3.5 w-3.5', loading && 'animate-spin')} />
          {t('Refresh')}
        </Button>
      </div>

      {isCompact ? (
        <div className="divide-y divide-border">
          {recent.map((item) => (
            <Link
              key={item.id}
              to={`/reconciliations/${item.id}`}
              className="block p-4 transition-colors hover:bg-secondary/40"
            >
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <p className="text-[13px] font-medium">{formatDateTime(item.created_at)}</p>
                  <p className="mt-0.5 font-mono text-[10px] text-muted-foreground">
                    {item.id.slice(0, 8)}
                  </p>
                </div>
                <ArrowUpRight aria-hidden="true" className="h-4 w-4 text-muted-foreground" />
              </div>
              <div className="mt-3 grid grid-cols-2 gap-3">
                <RunOutcome item={item} />
                <CurrencyTotals totals={item.summary.matched_by_currency} limit={2} />
              </div>
              <p className="mt-3 text-[11px] text-muted-foreground">
                {t('Window {days} days - Tolerance {tolerance}', {
                  days: item.config.date_window_days,
                  tolerance: item.config.amount_tolerance,
                })}
              </p>
            </Link>
          ))}
        </div>
      ) : (
        <Table className="min-w-[820px]">
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead className="pl-5">{t('Run')}</TableHead>
              <TableHead>{t('Criteria')}</TableHead>
              <TableHead>{t('Result')}</TableHead>
              <TableHead>{t('Matched value')}</TableHead>
              <TableHead className="w-12 pr-5">
                <span className="sr-only">{t('Open')}</span>
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {recent.map((item) => (
              <TableRow key={item.id}>
                <TableCell className="pl-5">
                  <p className="text-[13px] font-medium">{formatDateTime(item.created_at)}</p>
                  <p className="mt-0.5 font-mono text-[10px] text-muted-foreground">
                    {item.id.slice(0, 8)}
                  </p>
                </TableCell>
                <TableCell>
                  <p className="text-[12px] text-foreground">
                    {t('Window {days} days', { days: item.config.date_window_days }) }
                  </p>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    {t('Tolerance {tolerance}', { tolerance: item.config.amount_tolerance })}
                  </p>
                </TableCell>
                <TableCell>
                  <RunOutcome item={item} />
                </TableCell>
                <TableCell>
                  <CurrencyTotals totals={item.summary.matched_by_currency} limit={2} />
                </TableCell>
                <TableCell className="pr-5 text-right">
                  <Link
                    to={`/reconciliations/${item.id}`}
                    className="inline-flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                    aria-label={t('Open reconciliation {id}', { id: item.id.slice(0, 8) })}
                  >
                    <ArrowUpRight aria-hidden="true" className="h-4 w-4" />
                  </Link>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </Card>
  );
}

export function DashboardPage() {
  const navigate = useNavigate();
  const { language, t } = useLanguage();
  const [items, setItems] = useState<ReconciliationListItem[] | null>(null);
  const [listLoading, setListLoading] = useState(true);
  const [listError, setListError] = useState<string | null>(null);
  const [rangeDays, setRangeDays] = useState(90);
  const [currency, setCurrency] = useState('MYR');
  const [analytics, setAnalytics] = useState<AnalyticsResponse | null>(null);
  const [analyticsLoading, setAnalyticsLoading] = useState(true);
  const [analyticsError, setAnalyticsError] = useState<string | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);

  const { from, to } = useMemo(() => rangeFromDays(rangeDays), [rangeDays]);

  useEffect(() => {
    let active = true;
    setListLoading(true);
    setListError(null);
    listReconciliations()
      .then((next) => {
        if (active) {
          setItems(next);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setListError(
            reason instanceof Error
              ? reason.message
              : t('Unable to load reconciliation history right now.'),
          );
        }
      })
      .finally(() => {
        if (active) {
          setListLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [refreshKey]);

  useEffect(() => {
    let active = true;
    setAnalyticsLoading(true);
    setAnalyticsError(null);
    getAnalytics({ from, to, currency })
      .then((next) => {
        if (active) {
          setAnalytics(next);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setAnalyticsError(
            reason instanceof Error
              ? reason.message
              : t('Unable to load reconciliation analytics right now.'),
          );
        }
      })
      .finally(() => {
        if (active) {
          setAnalyticsLoading(false);
        }
      });
    return () => {
      active = false;
    };
  }, [currency, from, refreshKey, to]);

  const openFindings = (filter: {
    status?: string;
    group?: 'matched' | 'exception';
    from?: string;
    to?: string;
  }) => {
    const params = new URLSearchParams({
      from: filter.from ?? from,
      to: filter.to ?? to,
      currency,
    });
    if (filter.status) {
      params.set('status', filter.status);
    }
    if (filter.group) {
      params.set('group', filter.group);
    }
    navigate(`/findings?${params.toString()}`);
  };

  const exceptionItems = (analytics?.discrepancy_breakdown ?? [])
    .filter((entry) => entry.count > 0 && entry.status !== 'matched')
    .map((entry) => ({
      status: entry.status,
      label: statusLabel(entry.status as ReconciliationStatus),
      count: entry.count,
    }));

  const exceptionTotal = exceptionItems.reduce((total, entry) => total + entry.count, 0);

  const bentoData =
    analytics === null
      ? null
      : {
          currency,
          matchedValue: {
            total: formatMoney(analytics.matched_value.total, currency),
            series: analytics.matched_value.series.map((point) => ({
              label: point.bucket,
              value: Number(point.value),
              display: formatMoney(point.value, currency),
            })),
          },
          activity: {
            total: analytics.totals.matched + analytics.totals.exceptions,
            series: analytics.activity.map((point) => ({
              label: point.bucket,
              matched: point.matched,
              exceptions: point.exceptions,
            })),
          },
          exceptions: { total: exceptionTotal, items: exceptionItems },
          monthly: {
            items: analytics.monthly_performance.map((point) => {
              const bounds = monthBounds(point.month);
              return {
                label: monthLabel(point.month, language),
                from: bounds.from,
                to: bounds.to,
                matched: point.matched,
                exceptions: point.exceptions,
                matchedValue: Number(point.matched_value),
                unmatchedValue: Number(point.unmatched_value),
                matchedDisplay: formatMoney(point.matched_value, currency),
                unmatchedDisplay: formatMoney(point.unmatched_value, currency),
              };
            }),
            sufficientHistory: analytics.sufficient_history,
          },
        };

  const resetFilters = () => {
    setRangeDays(90);
    setCurrency('MYR');
  };

  return (
    <div className="space-y-7 pt-6 sm:pt-10 xl:space-y-4 xl:pt-2">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <PairedMark className="h-5 w-5 text-primary" />
            <h1 className="text-[30px] font-semibold leading-tight tracking-tight text-foreground sm:text-[34px] xl:text-[30px]">
              {t('Reconciliation overview')}
            </h1>
          </div>
          <p className="mt-2 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
            {t(
              'Matched invoice and payment pairs, open exceptions and review work for the selected period.',
            )}
          </p>
        </div>
        <Link
          to="/reconciliations/new"
          className={cn(buttonVariants(), 'xl:h-8 xl:px-3 xl:text-[12px]')}
        >
          {t('New reconciliation')}
          <Plus aria-hidden="true" className="h-3.5 w-3.5" />
        </Link>
      </div>

      <div className="flex flex-col gap-3 border-b border-border pb-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[11px] font-medium text-muted-foreground">
            {t('Period')}
          </span>
          <Select
            aria-label={t('Analytics period')}
            value={String(rangeDays)}
            onChange={(event) => setRangeDays(Number(event.target.value))}
            className="w-[160px]"
          >
            {RANGE_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {t(option.label)}
              </option>
            ))}
          </Select>
          <span className="font-mono text-[10px] text-muted-foreground">
            {from} → {to}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <span className="text-[11px] font-medium text-muted-foreground">
            {t('Currency')}
          </span>
          <CurrencySelect value={currency} onChange={setCurrency} />
        </div>
      </div>

      {analyticsError ? (
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load analytics')}</AlertTitle>
          <AlertDescription>
            <p>{analyticsError}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-3 border-destructive/30 text-destructive hover:bg-destructive/10"
              onClick={() => setRefreshKey((value) => value + 1)}
            >
              <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {analyticsLoading && analytics === null ? <AnalyticsSkeleton /> : null}

      {!analyticsLoading && analytics && analytics.totals.runs === 0 ? (
        <EmptyState
          title={t('No activity for this view')}
          description={t(
            'There are no {currency} findings between {from} and {to}. Adjust the period or currency, or run a reconciliation to build history.',
            { currency, from, to },
          )}
          action={
            <div className="flex flex-wrap items-center justify-center gap-2">
              <Button variant="outline" onClick={resetFilters}>
                {t('Reset filters')}
              </Button>
              <Link to="/reconciliations/new" className={buttonVariants()}>
                {t('New reconciliation')}
              </Link>
            </div>
          }
        />
      ) : null}

      {!analyticsLoading && bentoData && analytics && analytics.totals.runs > 0 ? (
        <AnalyticsBento
          currency={bentoData.currency}
          matchedValue={bentoData.matchedValue}
          activity={bentoData.activity}
          exceptions={bentoData.exceptions}
          monthly={bentoData.monthly}
          onOpen={openFindings}
        />
      ) : null}

      {listError ? (
        <Alert variant="warning">
          <AlertDescription>{listError} Showing the last loaded history.</AlertDescription>
        </Alert>
      ) : null}

      {items && items.length === 0 ? (
        <EmptyState
          title={t('No reconciliations yet')}
          description={t(
            'Upload a supplier invoice CSV and a payment CSV to run your first deterministic match.',
          )}
          action={
            <Link to="/reconciliations/new" className={buttonVariants()}>
              {t('Start a reconciliation')}
            </Link>
          }
        />
      ) : items ? (
        <RecentRuns
          items={items}
          loading={listLoading}
          onRefresh={() => setRefreshKey((value) => value + 1)}
        />
      ) : null}
    </div>
  );
}
