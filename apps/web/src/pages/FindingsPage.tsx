import { useEffect, useMemo, useState } from 'react';
import { ArrowLeft, ArrowUpRight, RefreshCw } from 'lucide-react';
import { Link, useSearchParams } from 'react-router-dom';
import { CurrencySelect } from '@/components/CurrencySelect';
import { EmptyState } from '@/components/EmptyState';
import { StatusBadge } from '@/components/StatusBadge';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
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
import { getFindings } from '@/lib/api';
import { formatDateTime, formatMoney, statusLabel } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { RECONCILIATION_STATUSES } from '@/types';
import type { FindingItem } from '@/types';

const PAGE_SIZE = 50;

function FindingsSkeleton() {
  return (
    <div className="space-y-3">
      <Skeleton className="h-10 w-full" />
      {[0, 1, 2, 3, 4].map((item) => (
        <Skeleton key={item} className="h-14 w-full" />
      ))}
    </div>
  );
}

export function FindingsPage() {
  const { t } = useLanguage();
  const [searchParams, setSearchParams] = useSearchParams();
  const [items, setItems] = useState<FindingItem[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);
  const isCompact = useMediaQuery('(max-width: 1199px)');

  const from = searchParams.get('from') ?? '';
  const to = searchParams.get('to') ?? '';
  const currency = searchParams.get('currency') ?? 'MYR';
  const status = searchParams.get('status') ?? '';
  const group = searchParams.get('group') ?? '';
  const offset = Math.max(0, Number(searchParams.get('offset') ?? '0') || 0);

  const query = useMemo(
    () => ({
      from: from || undefined,
      to: to || undefined,
      currency,
      status: status || undefined,
      group: group === 'matched' || group === 'exception' ? (group as 'matched' | 'exception') : undefined,
      limit: PAGE_SIZE,
      offset,
    }),
    [currency, from, group, offset, status, to],
  );

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError(null);

    getFindings(query)
      .then((response) => {
        if (active) {
          setItems(response.items);
          setTotal(response.total);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(
            reason instanceof Error ? reason.message : 'Unable to load findings right now.',
          );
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
  }, [query, refreshKey]);

  const updateParam = (key: string, value: string) => {
    const next = new URLSearchParams(searchParams);
    if (value) {
      next.set(key, value);
    } else {
      next.delete(key);
    }
    if (key !== 'offset') {
      next.delete('offset');
    }
    setSearchParams(next, { replace: true });
  };

  const goToPage = (nextOffset: number) => {
    const next = new URLSearchParams(searchParams);
    if (nextOffset > 0) {
      next.set('offset', String(nextOffset));
    } else {
      next.delete('offset');
    }
    setSearchParams(next, { replace: true });
  };

  const title = status
    ? statusLabel(status as (typeof RECONCILIATION_STATUSES)[number])
      : group === 'matched'
      ? t('Matched findings')
      : group === 'exception'
        ? t('Exception findings')
        : t('All findings');

  return (
    <div className="space-y-6">
      <div>
        <Link
          to="/"
          className="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
          {t('Home')}
        </Link>
        <div className="mt-4">
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight">{title}</h1>
          <p className="mt-1.5 text-[13px] text-muted-foreground">
            {from || to ? t('{from} to {to}', { from: from || '—', to: to || '—' }) : t('Current period')}{' '}
            · {currency} · {t('{count} results', { count: total })}
          </p>
        </div>
      </div>

      <div className="grid gap-3 rounded-lg border border-border bg-card p-4 sm:grid-cols-2 lg:grid-cols-5">
        <div className="space-y-1">
          <Label htmlFor="findings-from" className="text-[11px] text-muted-foreground">
            {t('From')}
          </Label>
          <Input
            id="findings-from"
            type="date"
            value={from}
            onChange={(event) => updateParam('from', event.target.value)}
          />
        </div>
        <div className="space-y-1">
          <Label htmlFor="findings-to" className="text-[11px] text-muted-foreground">
            {t('To')}
          </Label>
          <Input
            id="findings-to"
            type="date"
            value={to}
            onChange={(event) => updateParam('to', event.target.value)}
          />
        </div>
        <div className="space-y-1">
          <Label htmlFor="findings-status" className="text-[11px] text-muted-foreground">
            {t('Status')}
          </Label>
          <Select
            id="findings-status"
            value={status}
            onChange={(event) => updateParam('status', event.target.value)}
          >
            <option value="">{t('All statuses')}</option>
            {RECONCILIATION_STATUSES.filter((value) => value !== 'matched').map((value) => (
              <option key={value} value={value}>
                {statusLabel(value)}
              </option>
            ))}
          </Select>
        </div>
        <div className="space-y-1">
          <Label className="text-[11px] text-muted-foreground">Currency</Label>
          <div>
            <CurrencySelect value={currency} onChange={(value) => updateParam('currency', value)} />
          </div>
        </div>
        <div className="flex items-end">
          <Button
            variant="outline"
            className="w-full"
            onClick={() => setRefreshKey((value) => value + 1)}
            disabled={loading}
          >
            <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Refresh')}
          </Button>
        </div>
      </div>

      {error ? (
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load findings')}</AlertTitle>
          <AlertDescription>
            <p>{error}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-3 border-destructive/30 text-destructive hover:bg-destructive/10"
              onClick={() => setRefreshKey((value) => value + 1)}
            >
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {loading ? <FindingsSkeleton /> : null}

      {!loading && !error && items.length === 0 ? (
        <EmptyState
          title={t('No findings in this view')}
          description={t(
            'There are no findings for the selected filters. Change the period, status or currency, or run another reconciliation.',
          )}
          action={
            <Link to="/reconciliations/new" className={buttonVariants()}>
              {t('New reconciliation')}
            </Link>
          }
        />
      ) : null}

      {!loading && items.length > 0 ? (
        <div className="overflow-hidden rounded-lg border border-border bg-card">
          {isCompact ? (
            <div className="divide-y divide-border">
              {items.map((item) => (
                <div key={`${item.reconciliation_id}-${item.invoice_number}-${item.status}`} className="space-y-3 p-4">
                  <div className="flex items-start justify-between gap-3">
                    <StatusBadge status={item.status} />
                    <span className="text-[11px] text-muted-foreground">
                      {formatDateTime(item.created_at)}
                    </span>
                  </div>
                  <div className="flex items-end justify-between gap-4">
                    <div className="min-w-0">
                      <p className="truncate font-mono text-[12px] font-medium">
                        {item.invoice_number ?? item.payment_reference ?? '—'}
                      </p>
                      <p className="truncate text-[11px] text-muted-foreground">
                        {item.supplier_name ?? 'No supplier'}
                      </p>
                    </div>
                    <p className="shrink-0 font-mono text-[12px] tabular-nums">
                      {item.invoice_amount
                        ? formatMoney(item.invoice_amount, item.currency)
                        : item.payment_amount
                          ? formatMoney(item.payment_amount, item.currency)
                          : '—'}
                    </p>
                  </div>
                  <p className="line-clamp-2 text-[12px] leading-relaxed text-muted-foreground">
                    {item.explanation}
                  </p>
                  <Link
                    to={`/reconciliations/${item.reconciliation_id}`}
                    className="inline-flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
                  >
                    {t('Open run')}
                    <ArrowUpRight aria-hidden="true" className="h-3 w-3" />
                  </Link>
                </div>
              ))}
            </div>
          ) : (
            <Table className="min-w-[900px]">
              <TableHeader>
                <TableRow className="hover:bg-transparent">
                  <TableHead className="pl-5">{t('Status')}</TableHead>
                  <TableHead>{t('Date')}</TableHead>
                  <TableHead>{t('Invoice / payment')}</TableHead>
                  <TableHead>{t('Supplier')}</TableHead>
                  <TableHead className="text-right">{t('Amount')}</TableHead>
                  <TableHead className="w-12 pr-5">
                    <span className="sr-only">{t('Open run')}</span>
                  </TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {items.map((item) => (
                  <TableRow key={`${item.reconciliation_id}-${item.invoice_number}-${item.status}`}>
                    <TableCell className="pl-5">
                      <StatusBadge status={item.status} />
                    </TableCell>
                    <TableCell className="whitespace-nowrap text-[12px] text-muted-foreground">
                      {formatDateTime(item.created_at)}
                    </TableCell>
                    <TableCell>
                      <p className="font-mono text-[12px]">
                        {item.invoice_number ?? item.payment_reference ?? '—'}
                      </p>
                      <p className="mt-0.5 max-w-[280px] truncate text-[11px] text-muted-foreground">
                        {item.explanation}
                      </p>
                    </TableCell>
                    <TableCell className="text-[12px]">{item.supplier_name ?? '—'}</TableCell>
                    <TableCell className="text-right font-mono text-[12px] tabular-nums">
                      {item.invoice_amount
                        ? formatMoney(item.invoice_amount, item.currency)
                        : item.payment_amount
                          ? formatMoney(item.payment_amount, item.currency)
                          : '—'}
                    </TableCell>
                    <TableCell className="pr-5 text-right">
                      <Link
                        to={`/reconciliations/${item.reconciliation_id}`}
                        className="inline-flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-secondary hover:text-foreground"
                        aria-label={t('Open reconciliation')}
                      >
                        <ArrowUpRight aria-hidden="true" className="h-4 w-4" />
                      </Link>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </div>
      ) : null}

      {total > PAGE_SIZE ? (
        <div className="flex items-center justify-between gap-3">
          <p className="text-[11px] text-muted-foreground">
            {t('Showing {from}-{to} of {total}', { from: offset + 1, to: Math.min(offset + PAGE_SIZE, total), total })}
          </p>
          <div className="flex gap-2">
            <Button
              variant="outline"
              size="sm"
              disabled={offset === 0 || loading}
              onClick={() => goToPage(Math.max(0, offset - PAGE_SIZE))}
            >
              {t('Previous')}
            </Button>
            <Button
              variant="outline"
              size="sm"
              disabled={offset + PAGE_SIZE >= total || loading}
              onClick={() => goToPage(offset + PAGE_SIZE)}
            >
              {t('Next')}
            </Button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
