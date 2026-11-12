import { useEffect, useMemo, useState } from 'react';
import { ArrowLeft, ArrowRight, ArrowUpRight, BarChart3, Check, History } from 'lucide-react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import { CurrencyTotals } from '@/components/CurrencyTotals';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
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
import { listReconciliationPage, type ReconciliationListQuery } from '@/lib/api';
import { formatDateTime } from '@/lib/format';
import type { ReconciliationListItem } from '@/types';

function queryFromParams(params: URLSearchParams): ReconciliationListQuery {
  return {
    period: params.get('period') || undefined,
    currency: params.get('currency') || undefined,
    status: (params.get('status') as ReconciliationListQuery['status']) || undefined,
    page: Number(params.get('page') || '1'),
    page_size: 25,
  };
}

export function HistoryPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const navigate = useNavigate();
  const paramsKey = searchParams.toString();
  const query = useMemo(() => queryFromParams(new URLSearchParams(paramsKey)), [paramsKey]);
  const [items, setItems] = useState<ReconciliationListItem[]>([]);
  const [total, setTotal] = useState(0);
  const [pageSize, setPageSize] = useState(25);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [selected, setSelected] = useState<string[]>([]);
  const [period, setPeriod] = useState(searchParams.get('period') ?? '');
  const page = Math.max(1, Number(searchParams.get('page') ?? '1') || 1);

  useEffect(() => {
    setPeriod(searchParams.get('period') ?? '');
    setSelected([]);
  }, [paramsKey, searchParams]);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    listReconciliationPage(query)
      .then((response) => {
        if (active) {
          setItems(response.items);
          setTotal(response.total ?? response.items.length);
          setPageSize(response.page_size ?? 25);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(reason instanceof Error ? reason.message : 'History could not be loaded.');
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [query]);

  const update = (updates: Record<string, string | undefined>) => {
    const next = new URLSearchParams(paramsKey);
    for (const [key, value] of Object.entries(updates)) {
      if (value) next.set(key, value);
      else next.delete(key);
    }
    if (!('page' in updates)) next.delete('page');
    setSearchParams(next);
  };

  const toggleSelected = (id: string) => {
    setSelected((current) => {
      if (current.includes(id)) return current.filter((entry) => entry !== id);
      if (current.length >= 2) {
        const latest = current[1];
        return latest ? [latest, id] : [id];
      }
      return [...current, id];
    });
  };

  const compare = () => {
    if (selected.length !== 2) return;
    navigate(`/reconciliations/compare?base=${selected[0]}&compare=${selected[1]}`);
  };

  const totalPages = Math.max(1, Math.ceil(total / pageSize));

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight">
            Reconciliation history
          </h1>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
            Browse past runs by period, currency and outcome. Select two runs to compare their
            latest results.
          </p>
        </div>
        <Link to="/reconciliations/new" className={buttonVariants()}>
          New reconciliation
        </Link>
      </div>

      <div className="flex flex-col gap-3 rounded-lg border border-border bg-card p-3 lg:flex-row lg:items-center">
        <div className="flex flex-1 flex-wrap items-center gap-2">
          <form
            className="flex gap-2"
            onSubmit={(event) => {
              event.preventDefault();
              update({ period: period.trim() || undefined });
            }}
          >
            <Input
              value={period}
              onChange={(event) => setPeriod(event.target.value)}
              placeholder="Filter period, e.g. 2026-11"
              aria-label="Period filter"
              className="w-[190px]"
            />
            <Button type="submit" variant="outline" size="sm">
              Filter
            </Button>
          </form>
          <Select
            aria-label="Currency filter"
            value={searchParams.get('currency') ?? ''}
            onChange={(event) => update({ currency: event.target.value || undefined })}
            className="w-[120px]"
          >
            <option value="">Currency</option>
            {['MYR', 'USD', 'EUR', 'INR', 'GBP'].map((currency) => (
              <option key={currency} value={currency}>
                {currency}
              </option>
            ))}
          </Select>
          <Select
            aria-label="Status filter"
            value={searchParams.get('status') ?? ''}
            onChange={(event) => update({ status: event.target.value || undefined })}
            className="w-[150px]"
          >
            <option value="">Any outcome</option>
            <option value="completed">Completed</option>
            <option value="needs_review">Needs review</option>
          </Select>
        </div>
        <div className="flex items-center gap-2">
          <span className="text-[11px] text-muted-foreground">
            {selected.length}/2 selected
          </span>
          <Button size="sm" onClick={compare} disabled={selected.length !== 2}>
            Compare runs
            <ArrowRight aria-hidden="true" className="h-3.5 w-3.5" />
          </Button>
        </div>
      </div>

      {error ? (
        <Alert variant="destructive">
          <AlertTitle>Could not load history</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      ) : null}

      <div className="flex items-center justify-between text-[12px] text-muted-foreground">
        <span>{loading ? 'Loading…' : `${total.toLocaleString()} run${total === 1 ? '' : 's'}`}</span>
        {selected.length === 2 ? (
          <span className="inline-flex items-center gap-1 text-primary">
            <Check aria-hidden="true" className="h-3.5 w-3.5" />
            Ready to compare
          </span>
        ) : null}
      </div>

      {loading ? (
        <Skeleton className="h-72 w-full" />
      ) : items.length === 0 ? (
        <EmptyState
          icon={History}
          title="No runs match these filters"
          description="Adjust the period, currency or outcome filter, or start a new reconciliation."
          action={
            <Link to="/reconciliations/new" className={buttonVariants()}>
              Start a reconciliation
            </Link>
          }
        />
      ) : (
        <div className="overflow-hidden rounded-lg border border-border bg-card">
          <Table className="min-w-[900px]">
            <TableHeader>
              <TableRow className="hover:bg-transparent">
                <TableHead className="w-10 pl-5">
                  <span className="sr-only">Compare</span>
                </TableHead>
                <TableHead>Run</TableHead>
                <TableHead>Outcome</TableHead>
                <TableHead>Matched value</TableHead>
                <TableHead className="pr-5 text-right">Open</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {items.map((item) => (
                <TableRow key={item.id} className={selected.includes(item.id) ? 'bg-accent/35' : undefined}>
                  <TableCell className="pl-5">
                    <input
                      type="checkbox"
                      checked={selected.includes(item.id)}
                      onChange={() => toggleSelected(item.id)}
                      aria-label={`Select run ${item.period_label ?? item.id.slice(0, 8)} for comparison`}
                      className="h-4 w-4 rounded border-input accent-primary"
                    />
                  </TableCell>
                  <TableCell>
                    <Link
                      to={`/reconciliations/${item.id}`}
                      className="text-[13px] font-medium hover:text-primary hover:underline"
                    >
                      {item.period_label ?? `Run ${item.id.slice(0, 8)}`}
                    </Link>
                    <p className="mt-1 text-[11px] text-muted-foreground">
                      {formatDateTime(item.created_at)} · {item.id.slice(0, 8)}
                    </p>
                  </TableCell>
                  <TableCell>
                    <p className="text-[12px]">
                      {item.summary.matched} of {item.summary.invoices_total} invoices matched
                    </p>
                    <p className="mt-0.5 text-[11px] text-muted-foreground">
                      {item.summary.review_required} need review
                    </p>
                  </TableCell>
                  <TableCell>
                    <CurrencyTotals totals={item.summary.matched_by_currency} limit={2} />
                  </TableCell>
                  <TableCell className="pr-5">
                    <div className="flex items-center justify-end gap-1">
                      <Link
                        to={`/reports?run=${item.id}`}
                        className="inline-flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-secondary hover:text-foreground"
                        aria-label={`Reports for ${item.period_label ?? item.id.slice(0, 8)}`}
                      >
                        <BarChart3 aria-hidden="true" className="h-4 w-4" />
                      </Link>
                      <Link
                        to={`/reconciliations/${item.id}`}
                        className="inline-flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-secondary hover:text-foreground"
                        aria-label={`Open reconciliation ${item.period_label ?? item.id.slice(0, 8)}`}
                      >
                        <ArrowUpRight aria-hidden="true" className="h-4 w-4" />
                      </Link>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      )}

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
              onClick={() => update({ page: String(page - 1) })}
            >
              <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
              Previous
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={page >= totalPages || loading}
              onClick={() => update({ page: String(page + 1) })}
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
