import { Fragment, useId, useMemo, useState } from 'react';
import { ChevronDown, FileSearch, RotateCcw, Search } from 'lucide-react';
import { CriteriaChips } from '@/components/CriteriaChips';
import { EmptyState } from '@/components/EmptyState';
import { StatusBadge } from '@/components/StatusBadge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { formatDate, formatMoney, isZeroDecimal, statusLabel } from '@/lib/format';
import { cn } from '@/lib/utils';
import {
  RECONCILIATION_STATUSES,
  isReconciliationStatus,
  type ReconciliationResult,
  type ReconciliationStatus,
} from '@/types';

function buildHaystack(result: ReconciliationResult): string {
  return [
    result.invoice?.invoice_number,
    result.invoice?.supplier_name,
    result.invoice?.purchase_order,
    result.payment?.payment_reference,
    result.payment?.supplier_name,
    result.payment?.invoice_reference,
    result.explanation,
  ]
    .filter((value): value is string => typeof value === 'string' && value.length > 0)
    .join(' ')
    .toLowerCase();
}

function InvoiceValue({ result }: { result: ReconciliationResult }) {
  if (!result.invoice) {
    return <span className="text-muted-foreground">—</span>;
  }
  return (
    <span className="font-mono text-[12px] tabular-nums text-foreground">
      {formatMoney(result.invoice.amount, result.invoice.currency)}
    </span>
  );
}

function PaymentValue({ result }: { result: ReconciliationResult }) {
  if (!result.payment) {
    return <span className="text-muted-foreground">—</span>;
  }
  const variance = result.criteria.amount_variance;
  const hasVariance =
    result.criteria.currency_matched && variance !== null && !isZeroDecimal(variance);

  return (
    <div>
      <span className="font-mono text-[12px] tabular-nums text-foreground">
        {formatMoney(result.payment.amount, result.payment.currency)}
      </span>
      {hasVariance ? (
        <p className="mt-0.5 font-mono text-[10px] tabular-nums text-warning">
          Δ {formatMoney(variance, result.payment.currency)}
        </p>
      ) : null}
    </div>
  );
}

interface RecordDetailProps {
  title: string;
  rows: ReadonlyArray<readonly [string, string]>;
  emptyLabel: string;
}

function RecordDetail({ title, rows, emptyLabel }: RecordDetailProps) {
  return (
    <div>
      <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
        {title}
      </p>
      {rows.length > 0 ? (
        <dl className="mt-2 space-y-1.5">
          {rows.map(([label, value]) => (
            <div key={label} className="flex items-start justify-between gap-4 text-[12px]">
              <dt className="text-muted-foreground">{label}</dt>
              <dd className="text-right font-medium text-foreground">{value}</dd>
            </div>
          ))}
        </dl>
      ) : (
        <p className="mt-2 text-[12px] text-muted-foreground">{emptyLabel}</p>
      )}
    </div>
  );
}

function ResultDetails({ result }: { result: ReconciliationResult }) {
  const invoiceRows: ReadonlyArray<readonly [string, string]> = result.invoice
    ? [
        ['Supplier', result.invoice.supplier_name],
        ['Invoice date', formatDate(result.invoice.invoice_date)],
        ['Due date', formatDate(result.invoice.due_date)],
        ['Amount', formatMoney(result.invoice.amount, result.invoice.currency)],
        ['Currency', result.invoice.currency],
        ['Purchase order', result.invoice.purchase_order ?? '—'],
        ['Source row', String(result.invoice.source_row)],
      ]
    : [];

  const paymentRows: ReadonlyArray<readonly [string, string]> = result.payment
    ? [
        ['Supplier', result.payment.supplier_name],
        ['Payment date', formatDate(result.payment.payment_date)],
        ['Amount', formatMoney(result.payment.amount, result.payment.currency)],
        ['Currency', result.payment.currency],
        ['Payment reference', result.payment.payment_reference ?? '—'],
        ['Invoice reference', result.payment.invoice_reference ?? '—'],
        ['Source row', String(result.payment.source_row)],
      ]
    : [];

  return (
    <div className="space-y-5">
      <div>
        <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          Explanation
        </p>
        <p className="mt-1.5 max-w-3xl text-[13px] leading-relaxed text-foreground">
          {result.explanation}
        </p>
      </div>

      <div>
        <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          Matching criteria
        </p>
        <div className="mt-2">
          <CriteriaChips criteria={result.criteria} />
        </div>
      </div>

      <div className="grid gap-6 border-t border-border pt-4 sm:grid-cols-2">
        <RecordDetail
          title="Invoice record"
          rows={invoiceRows}
          emptyLabel="No invoice was matched to this finding."
        />
        <RecordDetail
          title="Payment record"
          rows={paymentRows}
          emptyLabel="No payment was matched to this finding."
        />
      </div>
    </div>
  );
}

export function ResultsTable({ results }: { results: ReconciliationResult[] }) {
  const [statusFilter, setStatusFilter] = useState<ReconciliationStatus | 'all'>('all');
  const [query, setQuery] = useState('');
  const [reviewOnly, setReviewOnly] = useState(false);
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(new Set());
  const searchId = useId();
  const statusId = useId();
  const isCompact = useMediaQuery('(max-width: 1023px)');

  const normalizedQuery = query.trim().toLowerCase();

  const filtered = useMemo(
    () =>
      results
        .map((result, index) => ({ result, index }))
        .filter(({ result }) => {
          if (statusFilter !== 'all' && result.status !== statusFilter) {
            return false;
          }
          if (reviewOnly && !result.review_required) {
            return false;
          }
          if (normalizedQuery && !buildHaystack(result).includes(normalizedQuery)) {
            return false;
          }
          return true;
        }),
    [normalizedQuery, results, reviewOnly, statusFilter],
  );

  const filtersActive = statusFilter !== 'all' || reviewOnly || normalizedQuery.length > 0;

  function clearFilters() {
    setStatusFilter('all');
    setQuery('');
    setReviewOnly(false);
  }

  function toggleExpanded(index: number) {
    setExpanded((previous) => {
      const next = new Set(previous);
      if (next.has(index)) {
        next.delete(index);
      } else {
        next.add(index);
      }
      return next;
    });
  }

  if (results.length === 0) {
    return (
      <EmptyState
        icon={FileSearch}
        title="No findings recorded"
        description="This reconciliation returned no results. Upload both CSV files and run the reconciliation again."
      />
    );
  }

  return (
    <Card>
      <div className="flex flex-wrap items-start justify-between gap-3 px-5 py-4">
        <div>
          <h2 className="text-[15px] font-semibold tracking-tight">Findings</h2>
          <p className="mt-0.5 text-[12px] text-muted-foreground">
            Showing {filtered.length} of {results.length} findings
          </p>
        </div>
        {filtersActive ? (
          <Button variant="ghost" size="sm" onClick={clearFilters}>
            <RotateCcw aria-hidden="true" className="h-3.5 w-3.5" />
            Clear filters
          </Button>
        ) : null}
      </div>

      <div className="grid gap-2 border-y border-border bg-secondary/30 px-5 py-3 sm:grid-cols-[minmax(0,1fr)_200px_auto]">
        <div className="relative">
          <Search
            aria-hidden="true"
            className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
          />
          <Label htmlFor={searchId} className="sr-only">
            Search results
          </Label>
          <Input
            id={searchId}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search invoice, supplier or payment reference"
            className="pl-9"
          />
        </div>

        <div>
          <Label htmlFor={statusId} className="sr-only">
            Filter by status
          </Label>
          <Select
            id={statusId}
            value={statusFilter}
            onChange={(event) => {
              const value = event.target.value;
              if (value === 'all' || isReconciliationStatus(value)) {
                setStatusFilter(value);
              }
            }}
          >
            <option value="all">All statuses</option>
            {RECONCILIATION_STATUSES.map((status) => (
              <option key={status} value={status}>
                {statusLabel(status)}
              </option>
            ))}
          </Select>
        </div>

        <Button
          variant="outline"
          aria-pressed={reviewOnly}
          onClick={() => setReviewOnly((previous) => !previous)}
          className={cn(reviewOnly && 'border-warning/40 bg-warning/5 text-warning')}
        >
          Review only
        </Button>
      </div>

      {filtered.length === 0 ? (
        <div className="px-5 py-10 text-center">
          <p className="text-[13px] font-medium">No findings match these filters</p>
          <p className="mt-1 text-[12px] text-muted-foreground">
            Try a different status or search term.
          </p>
          <Button variant="outline" size="sm" className="mt-4" onClick={clearFilters}>
            Clear filters
          </Button>
        </div>
      ) : isCompact ? (
        <div className="divide-y divide-border">
          {filtered.map(({ result, index }) => {
            const isExpanded = expanded.has(index);
            const invoiceLabel = result.invoice?.invoice_number ?? 'Unknown invoice';

            return (
              <div
                key={`${invoiceLabel}-${result.payment?.source_row ?? 'none'}-${index}`}
                className="p-4"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <StatusBadge status={result.status} />
                  {result.review_required ? (
                    <span className="text-[11px] font-medium text-warning">Review needed</span>
                  ) : (
                    <span className="text-[11px] text-muted-foreground">—</span>
                  )}
                </div>

                <div className="mt-3 grid grid-cols-2 gap-3">
                  <div className="min-w-0">
                    <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
                      Invoice
                    </p>
                    <p className="mt-0.5 truncate font-mono text-[12px] font-medium">
                      {result.invoice?.invoice_number ?? '—'}
                    </p>
                    <p className="truncate text-[11px] text-muted-foreground">
                      {result.invoice?.supplier_name ?? 'No invoice record'}
                    </p>
                  </div>
                  <div className="min-w-0 text-right">
                    <p className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
                      Payment
                    </p>
                    <p className="mt-0.5 truncate font-mono text-[12px] font-medium">
                      {result.payment?.payment_reference ??
                        result.payment?.invoice_reference ??
                        '—'}
                    </p>
                    <p className="truncate text-[11px] text-muted-foreground">
                      {result.payment?.supplier_name ?? 'No payment record'}
                    </p>
                  </div>
                </div>

                <div className="mt-3 flex items-end justify-between gap-3">
                  <div>
                    <p className="font-mono text-[12px] tabular-nums">
                      {result.invoice
                        ? formatMoney(result.invoice.amount, result.invoice.currency)
                        : result.payment
                          ? formatMoney(result.payment.amount, result.payment.currency)
                          : '—'}
                    </p>
                    <p className="mt-0.5 text-[11px] text-muted-foreground">
                      {result.invoice
                        ? formatDate(result.invoice.invoice_date)
                        : result.payment
                          ? formatDate(result.payment.payment_date)
                          : '—'}
                    </p>
                  </div>
                  <Button
                    variant="outline"
                    size="sm"
                    aria-expanded={isExpanded}
                    aria-label={`${isExpanded ? 'Hide' : 'Show'} explanation for ${invoiceLabel}`}
                    onClick={() => toggleExpanded(index)}
                  >
                    {isExpanded ? 'Hide details' : 'Details'}
                    <ChevronDown
                      aria-hidden="true"
                      className={cn('h-3.5 w-3.5 transition-transform', isExpanded && 'rotate-180')}
                    />
                  </Button>
                </div>

                {isExpanded ? (
                  <div className="mt-4 border-l-2 border-primary/30 pl-4">
                    <ResultDetails result={result} />
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      ) : (
        <Table className="min-w-[960px]">
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead className="w-[168px] pl-5">Status</TableHead>
              <TableHead className="w-[210px]">Invoice</TableHead>
              <TableHead className="w-[210px]">Payment</TableHead>
              <TableHead className="text-right">Invoice value</TableHead>
              <TableHead className="text-right">Payment value</TableHead>
              <TableHead className="w-[116px]">Review</TableHead>
              <TableHead className="w-12 pr-5">
                <span className="sr-only">Explanation</span>
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {filtered.map(({ result, index }) => {
              const isExpanded = expanded.has(index);
              const invoiceLabel = result.invoice?.invoice_number ?? 'Unknown invoice';
              const toggleLabel = isExpanded
                ? `Hide explanation for ${invoiceLabel}`
                : `Show explanation for ${invoiceLabel}`;

              return (
                <Fragment
                  key={`${invoiceLabel}-${result.payment?.source_row ?? 'none'}-${index}`}
                >
                  <TableRow data-state={isExpanded ? 'selected' : undefined}>
                    <TableCell className="pl-5">
                      <StatusBadge status={result.status} />
                    </TableCell>
                    <TableCell>
                      <p className="font-mono text-[12px] font-medium">
                        {result.invoice?.invoice_number ?? '—'}
                      </p>
                      <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
                        {result.invoice?.supplier_name ?? 'No invoice record'}
                      </p>
                      {result.invoice ? (
                        <p className="mt-0.5 text-[10px] text-muted-foreground">
                          {formatDate(result.invoice.invoice_date)}
                        </p>
                      ) : null}
                    </TableCell>
                    <TableCell>
                      <p className="font-mono text-[12px] font-medium">
                        {result.payment?.payment_reference ??
                          result.payment?.invoice_reference ??
                          '—'}
                      </p>
                      <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
                        {result.payment?.supplier_name ?? 'No payment record'}
                      </p>
                      {result.payment ? (
                        <p className="mt-0.5 text-[10px] text-muted-foreground">
                          {formatDate(result.payment.payment_date)}
                        </p>
                      ) : null}
                    </TableCell>
                    <TableCell className="text-right">
                      <InvoiceValue result={result} />
                    </TableCell>
                    <TableCell className="text-right">
                      <PaymentValue result={result} />
                    </TableCell>
                    <TableCell>
                      {result.review_required ? (
                        <span className="text-[11px] font-medium text-warning">Review needed</span>
                      ) : (
                        <span className="text-[11px] text-muted-foreground">—</span>
                      )}
                    </TableCell>
                    <TableCell className="pr-5 text-right">
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={toggleLabel}
                        aria-expanded={isExpanded}
                        onClick={() => toggleExpanded(index)}
                      >
                        <ChevronDown
                          aria-hidden="true"
                          className={cn(
                            'h-4 w-4 transition-transform',
                            isExpanded && 'rotate-180',
                          )}
                        />
                      </Button>
                    </TableCell>
                  </TableRow>

                  {isExpanded ? (
                    <TableRow className="bg-secondary/20 hover:bg-secondary/20">
                      <TableCell colSpan={7} className="p-0">
                        <div className="animate-expand-in border-l-2 border-primary/30 px-5 py-5">
                          <ResultDetails result={result} />
                        </div>
                      </TableCell>
                    </TableRow>
                  ) : null}
                </Fragment>
              );
            })}
          </TableBody>
        </Table>
      )}
    </Card>
  );
}
