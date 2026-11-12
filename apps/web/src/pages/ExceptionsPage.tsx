import { useEffect, useMemo, useState } from 'react';
import { ArrowLeft, ArrowRight, Loader2, RefreshCw, ShieldAlert } from 'lucide-react';
import { Link, useSearchParams } from 'react-router-dom';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge, type BadgeVariant } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { listExceptions } from '@/lib/api';
import { formatDate, formatDateTime, formatMoney } from '@/lib/format';
import { cn } from '@/lib/utils';
import {
  isReconciliationStatus,
  type ExceptionListItem,
  type ExceptionListQuery,
  type ExceptionStatus,
  type ReconciliationStatus,
} from '@/types';

const STATUS_TABS: Array<{ value: string; label: string }> = [
  { value: '', label: 'All' },
  { value: 'open', label: 'Open' },
  { value: 'under_investigation', label: 'Investigating' },
  { value: 'escalated', label: 'Escalated' },
  { value: 'resolved', label: 'Resolved' },
];

const STATUS_TONES: Record<ExceptionStatus, BadgeVariant> = {
  open: 'warning',
  under_investigation: 'info',
  escalated: 'destructive',
  resolved: 'success',
};

export function ExceptionStatusBadge({ status }: { status: ExceptionStatus | string }) {
  const tone = STATUS_TONES[status as ExceptionStatus] ?? 'secondary';
  const label =
    {
      open: 'Open',
      under_investigation: 'Investigating',
      escalated: 'Escalated',
      resolved: 'Resolved',
    }[status] ?? status;
  return <Badge variant={tone}>{label}</Badge>;
}

function typeLabel(status: string): string {
  if (!isReconciliationStatus(status)) {
    return status;
  }
  return {
    matched: 'Matched',
    amount_discrepancy: 'Amount discrepancy',
    date_discrepancy: 'Date discrepancy',
    supplier_mismatch: 'Supplier mismatch',
    currency_mismatch: 'Currency mismatch',
    duplicate_payment: 'Duplicate payment',
    duplicate_invoice: 'Duplicate invoice',
    missing_payment: 'Missing payment',
    unmatched_payment: 'Unmatched payment',
    ambiguous_match: 'Ambiguous match',
  }[status as ReconciliationStatus];
}

function refOf(item: ExceptionListItem): string {
  return item.invoice_number ?? item.payment_reference ?? item.reference;
}

function queryFromParams(params: URLSearchParams): ExceptionListQuery {
  return {
    status: params.get('status') || undefined,
    exception_type: params.get('exception_type') || undefined,
    supplier: params.get('supplier') || undefined,
    currency: params.get('currency') || undefined,
    q: params.get('q') || undefined,
    period: params.get('period') || undefined,
    date_from: params.get('date_from') || undefined,
    date_to: params.get('date_to') || undefined,
    sort: (params.get('sort') as ExceptionListQuery['sort']) || 'updated',
    page: Number(params.get('page') || '1'),
    page_size: 25,
  };
}

export function ExceptionsPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const paramsKey = searchParams.toString();
  const query = useMemo(() => queryFromParams(new URLSearchParams(paramsKey)), [paramsKey]);
  const [items, setItems] = useState<ExceptionListItem[]>([]);
  const [total, setTotal] = useState(0);
  const [pageSize, setPageSize] = useState(25);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [refreshKey, setRefreshKey] = useState(0);
  const [search, setSearch] = useState(searchParams.get('q') ?? '');
  const [period, setPeriod] = useState(searchParams.get('period') ?? '');
  const page = Math.max(1, Number(searchParams.get('page') ?? '1') || 1);

  useEffect(() => {
    setSearch(searchParams.get('q') ?? '');
    setPeriod(searchParams.get('period') ?? '');
  }, [paramsKey, searchParams]);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    listExceptions(query)
      .then((response) => {
        if (active) {
          setItems(response.items);
          setTotal(response.total);
          setPageSize(response.page_size);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(reason instanceof Error ? reason.message : 'The exception inbox could not be loaded.');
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

  const updateParams = (updates: Record<string, string | undefined>) => {
    const next = new URLSearchParams(paramsKey);
    for (const [key, value] of Object.entries(updates)) {
      if (value) next.set(key, value);
      else next.delete(key);
    }
    if (!('page' in updates)) next.delete('page');
    setSearchParams(next);
  };

  const totalPages = Math.max(1, Math.ceil(total / pageSize));
  const status = searchParams.get('status') ?? '';

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight">Exception inbox</h1>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
            Review every unmatched or discrepant transaction, record your investigation and keep a
            complete audit trail.
          </p>
        </div>
        <Link to="/search?types=exception" className={buttonVariants({ variant: 'outline' })}>
          <ShieldAlert aria-hidden="true" className="h-3.5 w-3.5" />
          Search exceptions
        </Link>
      </div>

      <div className="flex gap-1 overflow-x-auto rounded-lg border border-border bg-card p-1">
        {STATUS_TABS.map((tab) => (
          <button
            key={tab.value || 'all'}
            type="button"
            onClick={() => updateParams({ status: tab.value || undefined })}
            className={cn(
              'rounded-md px-3 py-1.5 text-[12px] font-medium transition-colors',
              status === tab.value
                ? 'bg-primary text-primary-foreground'
                : 'text-muted-foreground hover:bg-secondary hover:text-foreground',
            )}
          >
            {tab.label}
          </button>
        ))}
      </div>

      <div className="flex flex-col gap-2 rounded-lg border border-border bg-card p-3 sm:flex-row sm:items-center">
        <form
          className="flex flex-1 gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            updateParams({
              q: search.trim() || undefined,
              period: period.trim() || undefined,
              page: undefined,
            });
          }}
        >
          <Input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search reference, invoice, payment or supplier"
            aria-label="Search exceptions"
          />
          <Input
            value={period}
            onChange={(event) => setPeriod(event.target.value)}
            placeholder="Period"
            aria-label="Period filter"
            className="w-[130px]"
          />
          <Button type="submit" variant="outline">
            Search
          </Button>
        </form>
        <div className="flex gap-2">
          <Select
            aria-label="Currency filter"
            value={searchParams.get('currency') ?? ''}
            onChange={(event) => updateParams({ currency: event.target.value || undefined })}
            className="w-[115px]"
          >
            <option value="">Currency</option>
            {['MYR', 'USD', 'EUR', 'INR', 'GBP'].map((currency) => (
              <option key={currency} value={currency}>
                {currency}
              </option>
            ))}
          </Select>
          <Select
            aria-label="Exception type filter"
            value={searchParams.get('exception_type') ?? ''}
            onChange={(event) => updateParams({ exception_type: event.target.value || undefined })}
            className="w-[180px]"
          >
            <option value="">All findings</option>
            {[
              'amount_discrepancy',
              'date_discrepancy',
              'supplier_mismatch',
              'currency_mismatch',
              'duplicate_payment',
              'duplicate_invoice',
              'missing_payment',
              'unmatched_payment',
              'ambiguous_match',
            ].map((value) => (
              <option key={value} value={value}>
                {typeLabel(value)}
              </option>
            ))}
          </Select>
          <Select
            aria-label="Sort exceptions"
            value={searchParams.get('sort') ?? 'updated'}
            onChange={(event) => updateParams({ sort: event.target.value })}
            className="w-[145px]"
          >
            <option value="updated">Recently updated</option>
            <option value="created">Newest</option>
            <option value="amount">Largest amount</option>
          </Select>
        </div>
      </div>

      {error ? (
        <Alert variant="destructive">
          <AlertTitle>Could not load exceptions</AlertTitle>
          <AlertDescription>
            <p>{error}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-3"
              onClick={() => setRefreshKey((value) => value + 1)}
            >
              <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
              Try again
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      <div className="flex items-center justify-between gap-3 text-[12px] text-muted-foreground">
        <span>
          {loading ? 'Loading…' : `${total.toLocaleString()} exception${total === 1 ? '' : 's'}`}
        </span>
        {loading ? <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" /> : null}
      </div>

      {!loading && !error && items.length === 0 ? (
        <EmptyState
          icon={ShieldAlert}
          title="No exceptions in this view"
          description="Every transaction is matched for the selected filters, or no reconciliation has produced findings yet."
          action={
            <Link to="/reconciliations/new" className={buttonVariants()}>
              Start a reconciliation
            </Link>
          }
        />
      ) : items.length > 0 ? (
        <div className="overflow-hidden rounded-lg border border-border bg-card">
          <Table className="min-w-[900px]">
            <TableHeader>
              <TableRow className="hover:bg-transparent">
                <TableHead className="pl-5">Exception</TableHead>
                <TableHead>Finding</TableHead>
                <TableHead>Transaction</TableHead>
                <TableHead>Amount</TableHead>
                <TableHead>Status</TableHead>
                <TableHead>Updated</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {items.map((item) => (
                <TableRow key={item.id}>
                  <TableCell className="pl-5">
                    <Link
                      to={`/exceptions/${item.id}`}
                      className="font-mono text-[11px] font-medium text-primary hover:underline"
                    >
                      {item.reference}
                    </Link>
                    <p className="mt-1 text-[11px] text-muted-foreground">
                      {item.period_label ?? 'No period'}
                    </p>
                  </TableCell>
                  <TableCell>
                    <p className="text-[12px] font-medium">{typeLabel(item.exception_type)}</p>
                    <p className="mt-0.5 max-w-[220px] truncate text-[11px] text-muted-foreground">
                      {item.supplier_name ?? 'Unknown supplier'}
                    </p>
                  </TableCell>
                  <TableCell>
                    <p className="text-[12px]">{refOf(item)}</p>
                    <p className="mt-0.5 text-[11px] text-muted-foreground">
                      {item.transaction_date ? formatDate(item.transaction_date) : '—'}
                    </p>
                  </TableCell>
                  <TableCell className="font-mono text-[12px] tabular-nums">
                    {item.amount ? formatMoney(item.amount, item.currency) : '—'}
                  </TableCell>
                  <TableCell>
                    <ExceptionStatusBadge status={item.status} />
                  </TableCell>
                  <TableCell>
                    <p className="text-[12px]">{formatDateTime(item.updated_at)}</p>
                    <Link
                      to={`/reconciliations/${item.reconciliation_id}`}
                      className="mt-0.5 inline-flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground"
                    >
                      View run
                    </Link>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      ) : null}

      {total > pageSize ? (
        <div className="flex items-center justify-between gap-3 text-[12px] text-muted-foreground">
          <span>
            Page {page} of {totalPages}
          </span>
          <div className="flex gap-2">
            <Button
              size="sm"
              variant="outline"
              disabled={page <= 1 || loading}
              onClick={() => updateParams({ page: String(page - 1) })}
            >
              <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
              Previous
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={page >= totalPages || loading}
              onClick={() => updateParams({ page: String(page + 1) })}
            >
              Next
              <ArrowRight aria-hidden="true" className="h-3.5 w-3.5" />
            </Button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
