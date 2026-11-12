import { useEffect, useMemo, useState } from 'react';
import { ArrowUpRight, RefreshCw } from 'lucide-react';
import { Link } from 'react-router-dom';
import { CurrencyTotals } from '@/components/CurrencyTotals';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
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
import { listReconciliations } from '@/lib/api';
import { formatDateTime } from '@/lib/format';
import { cn } from '@/lib/utils';
import type { ReconciliationListItem } from '@/types';

function Kpi({ label, value, detail }: { label: string; value: string; detail: string }) {
  return (
    <div className="bg-card p-5">
      <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
        {label}
      </p>
      <p className="mt-2 text-[28px] font-semibold leading-none tracking-tight tabular-nums text-foreground">
        {value}
      </p>
      <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground">{detail}</p>
    </div>
  );
}

function DashboardSkeleton() {
  return (
    <div className="space-y-6">
      <div className="grid gap-px overflow-hidden rounded-lg border border-border bg-border sm:grid-cols-2 xl:grid-cols-4">
        {[0, 1, 2, 3].map((item) => (
          <div key={item} className="bg-card p-5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="mt-3 h-7 w-16" />
            <Skeleton className="mt-2 h-3 w-32" />
          </div>
        ))}
      </div>
      <div className="rounded-lg border border-border bg-card">
        <div className="border-b border-border p-5">
          <Skeleton className="h-4 w-28" />
        </div>
        <div className="space-y-4 p-5">
          {[0, 1, 2].map((item) => (
            <Skeleton key={item} className="h-10 w-full" />
          ))}
        </div>
      </div>
    </div>
  );
}

function RunOutcome({ item }: { item: ReconciliationListItem }) {
  const hasReview = item.summary.review_required > 0;

  return (
    <div>
      <p className="text-[13px] text-foreground">
        {item.summary.matched} of {item.summary.invoices_total} invoices matched
      </p>
      <p className="mt-0.5 flex items-center gap-1.5 text-[11px] text-muted-foreground">
        <span
          aria-hidden="true"
          className={cn(
            'h-1 w-1 rounded-full',
            hasReview ? 'bg-warning' : 'bg-success',
          )}
        />
        {hasReview ? `${item.summary.review_required} need review` : 'No review required'}
      </p>
    </div>
  );
}

export function DashboardPage() {
  const [items, setItems] = useState<ReconciliationListItem[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);
  const isCompact = useMediaQuery('(max-width: 1023px)');

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError(null);

    listReconciliations()
      .then((next) => {
        if (active) {
          setItems(next);
        }
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(
            reason instanceof Error
              ? reason.message
              : 'Unable to load reconciliation history right now.',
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
  }, [refreshKey]);

  const stats = useMemo(() => {
    const list = items ?? [];
    return {
      total: list.length,
      matched: list.reduce((sum, item) => sum + item.summary.matched, 0),
      reviewRequired: list.reduce((sum, item) => sum + item.summary.review_required, 0),
      findings: list.reduce(
        (sum, item) =>
          sum +
          item.summary.matched +
          item.summary.amount_discrepancies +
          item.summary.date_discrepancies +
          item.summary.supplier_mismatches +
          item.summary.currency_mismatches +
          item.summary.duplicate_payments +
          item.summary.duplicate_invoices +
          item.summary.missing_payments +
          item.summary.unmatched_payments +
          item.summary.ambiguous_matches,
        0,
      ),
    };
  }, [items]);

  const recent = useMemo(
    () =>
      [...(items ?? [])]
        .sort((left, right) => right.created_at.localeCompare(left.created_at))
        .slice(0, 8),
    [items],
  );

  const showInitialLoading = loading && items === null;
  const showError = error !== null && (items === null || items.length === 0);

  return (
    <div className="space-y-7">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight text-foreground">
            Reconciliation overview
          </h1>
          <p className="mt-1.5 max-w-xl text-[13px] leading-relaxed text-muted-foreground">
            Review supplier payment matches, investigate exceptions, and keep a clear audit trail.
          </p>
        </div>
        <Link to="/reconciliations/new" className={buttonVariants()}>
          New reconciliation
          <ArrowUpRight aria-hidden="true" className="h-3.5 w-3.5" />
        </Link>
      </div>

      {showInitialLoading ? <DashboardSkeleton /> : null}

      {showError ? (
        <Alert variant="destructive">
          <AlertTitle>Could not load reconciliation history</AlertTitle>
          <AlertDescription>
            <p>{error}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-3 border-destructive/30 text-destructive hover:bg-destructive/10"
              onClick={() => setRefreshKey((value) => value + 1)}
            >
              <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
              Try again
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {!showInitialLoading && !showError && items ? (
        items.length === 0 ? (
          <>
            <EmptyState
              title="No reconciliations yet"
              description="Upload a supplier invoice CSV and a payment CSV to run your first deterministic match. Every finding will carry its evidence."
              action={
                <Link to="/reconciliations/new" className={buttonVariants()}>
                  Start a reconciliation
                  <ArrowUpRight aria-hidden="true" className="h-3.5 w-3.5" />
                </Link>
              }
            />
            <div className="grid gap-5 border-t border-border pt-6 sm:grid-cols-3">
              {[
                ['01', 'Upload and map', 'Import invoice and payment CSVs, then confirm the column mapping.'],
                ['02', 'Run the match', 'Set a date window and amount tolerance for deterministic matching.'],
                ['03', 'Review and export', 'Inspect criteria evidence, resolve exceptions, and export the audit CSV.'],
              ].map(([number, title, detail]) => (
                <div key={number}>
                  <p className="font-mono text-[11px] text-primary">{number}</p>
                  <p className="mt-2 text-[13px] font-medium">{title}</p>
                  <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">{detail}</p>
                </div>
              ))}
            </div>
          </>
        ) : (
          <>
            <section
              aria-label="Workspace totals"
              className="grid grid-cols-2 gap-px overflow-hidden rounded-lg border border-border bg-border xl:grid-cols-4"
            >
              <Kpi
                label="Runs"
                value={String(stats.total)}
                detail="Recorded reconciliations"
              />
              <Kpi
                label="Matched"
                value={String(stats.matched)}
                detail="Invoices matched across all runs"
              />
              <Kpi
                label="Needs review"
                value={String(stats.reviewRequired)}
                detail="Findings flagged for a human check"
              />
              <Kpi
                label="Results"
                value={String(stats.findings)}
                detail="Matches, discrepancies and exceptions"
              />
            </section>

            {error ? (
              <Alert variant="warning">
                <AlertDescription>{error} Showing the last loaded history.</AlertDescription>
              </Alert>
            ) : null}

            <Card>
              <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
                <div>
                  <h2 className="text-[15px] font-semibold tracking-tight">Recent runs</h2>
                  <p className="mt-0.5 text-[12px] text-muted-foreground">
                    Latest reconciliations in this workspace
                  </p>
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => setRefreshKey((value) => value + 1)}
                  disabled={loading}
                >
                  <RefreshCw
                    aria-hidden="true"
                    className={cn('h-3.5 w-3.5', loading && 'animate-spin')}
                  />
                  Refresh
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
                        Window ±{item.config.date_window_days} days · Tolerance{' '}
                        {item.config.amount_tolerance}
                      </p>
                    </Link>
                  ))}
                </div>
              ) : (
                <Table className="min-w-[820px]">
                  <TableHeader>
                    <TableRow className="hover:bg-transparent">
                      <TableHead className="pl-5">Run</TableHead>
                      <TableHead>Settings</TableHead>
                      <TableHead>Outcome</TableHead>
                      <TableHead>Matched value</TableHead>
                      <TableHead className="w-12 pr-5">
                        <span className="sr-only">Open</span>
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
                            Window ±{item.config.date_window_days} days
                          </p>
                          <p className="mt-0.5 text-[11px] text-muted-foreground">
                            Tolerance {item.config.amount_tolerance}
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
                            aria-label={`Open reconciliation ${item.id.slice(0, 8)}`}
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
          </>
        )
      ) : null}
    </div>
  );
}
