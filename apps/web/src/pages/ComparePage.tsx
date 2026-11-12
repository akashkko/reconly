import { useEffect, useState } from 'react';
import { ArrowLeft, ArrowRight, ArrowUpRight, GitCompare, RefreshCw } from 'lucide-react';
import { Link, useSearchParams } from 'react-router-dom';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { compareReconciliations } from '@/lib/api';
import { useLanguage } from '@/lib/i18n';
import { formatDateTime, formatMoney } from '@/lib/format';
import { cn } from '@/lib/utils';
import type { ComparisonSide, ReconciliationComparison } from '@/types';

function numberDelta(value: number): string {
  if (value === 0) return '0';
  return value > 0 ? `+${value}` : String(value);
}

function Delta({
  value,
  money,
  positiveIsGood = false,
}: {
  value: number | string;
  money?: { currency: string };
  positiveIsGood?: boolean;
}) {
  if (money) {
    const text = String(value);
    const negative = text.startsWith('-');
    const absolute = negative ? text.slice(1) : text;
    const isZero = /^0+(?:\.0+)?$/.test(absolute);
    const formatted = formatMoney(absolute, money.currency);
    return (
      <span
        className={cn(
          'font-mono text-[12px] tabular-nums',
          isZero
            ? 'text-muted-foreground'
            : negative
              ? positiveIsGood
                ? 'text-warning'
                : 'text-success'
              : positiveIsGood
                ? 'text-success'
                : 'text-warning',
        )}
      >
        {isZero ? formatted : `${negative ? '-' : '+'}${formatted}`}
      </span>
    );
  }
  const numeric = Number(value);
  return (
    <span
      className={cn(
        'font-mono text-[12px] tabular-nums',
        numeric === 0
          ? 'text-muted-foreground'
          : numeric > 0
            ? positiveIsGood
              ? 'text-success'
              : 'text-warning'
            : positiveIsGood
              ? 'text-warning'
              : 'text-success',
      )}
    >
      {numberDelta(numeric)}
    </span>
  );
}

function MetricRow({
  label,
  base,
  compare,
  delta,
  currency,
  money,
  positiveIsGood,
}: {
  label: string;
  base: string | number;
  compare: string | number;
  delta: string | number;
  currency: string;
  money?: boolean;
  positiveIsGood?: boolean;
}) {
  const { t } = useLanguage();
  return (
    <div className="grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)_minmax(0,0.9fr)] gap-3 border-b border-border py-3 text-[12px] last:border-0">
      <span className="text-muted-foreground">{t(label)}</span>
      <span className="text-right font-mono tabular-nums">
        {money ? formatMoney(String(base), currency) : base}
      </span>
      <span className="text-right font-mono tabular-nums">
        {money ? formatMoney(String(compare), currency) : compare}
      </span>
      <span className="text-right">
        <Delta
          value={delta}
          money={money ? { currency } : undefined}
          positiveIsGood={positiveIsGood}
        />
      </span>
    </div>
  );
}

function SideCard({
  label,
  side,
  currency,
}: {
  label: string;
  side: ComparisonSide;
  currency: string;
}) {
  const { t } = useLanguage();
  return (
    <Card>
      <CardHeader>
        <div className="flex items-start justify-between gap-2">
          <div>
            <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-muted-foreground">
              {t(label)}
            </p>
            <CardTitle className="mt-1">{side.period_label ?? `Run ${side.id.slice(0, 8)}`}</CardTitle>
            <p className="mt-1 text-[11px] text-muted-foreground">
              {formatDateTime(side.created_at)}
            </p>
          </div>
          <Link
            to={`/reconciliations/${side.id}`}
            className="inline-flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-secondary hover:text-foreground"
            aria-label={`Open ${label.toLowerCase()} run`}
          >
            <ArrowUpRight aria-hidden="true" className="h-4 w-4" />
          </Link>
        </div>
      </CardHeader>
      <CardContent>
        <p className="text-[11px] uppercase tracking-[0.08em] text-muted-foreground">{t('Matched value')}</p>
        <p className="mt-1 font-mono text-[24px] font-medium tabular-nums">
          {formatMoney(side.matched_amount, currency)}
        </p>
        <p className="mt-1 text-[11px] text-muted-foreground">
          {t('{matched} matched · {exceptions} exceptions', { matched: side.matched_count, exceptions: side.exception_count })}
        </p>
      </CardContent>
    </Card>
  );
}

export function ComparePage() {
  const { t } = useLanguage();
  const [searchParams] = useSearchParams();
  const base = searchParams.get('base') ?? '';
  const compare = searchParams.get('compare') ?? '';
  const [data, setData] = useState<ReconciliationComparison | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [refreshKey, setRefreshKey] = useState(0);

  useEffect(() => {
    if (!base || !compare) {
      setLoading(false);
      return;
    }
    let active = true;
    setLoading(true);
    setError('');
    compareReconciliations({ base, compare })
      .then((next) => {
        if (active) setData(next);
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(reason instanceof Error ? reason.message : t('The comparison could not be loaded.'));
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [base, compare, refreshKey]);

  if (!base || !compare) {
    return (
      <EmptyState
        icon={GitCompare}
        title={t('Choose two runs to compare')}
        description={t('Open reconciliation history and select two runs in the same compatible currency.')}
        action={
          <Link to="/reconciliations" className={buttonVariants()}>
            <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Reconciliation history')}
          </Link>
        }
      />
    );
  }

  if (loading) {
    return (
      <div className="space-y-5">
        <Skeleton className="h-3 w-24" />
        <Skeleton className="h-8 w-72" />
        <Skeleton className="h-40 w-full" />
        <Skeleton className="h-64 w-full" />
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="space-y-4">
        <Alert variant="destructive">
          <AlertTitle>{t('Could not compare these runs')}</AlertTitle>
          <AlertDescription>
            <p>{error || 'The comparison could not be loaded.'}</p>
            <div className="mt-3 flex gap-2">
              <Button variant="outline" size="sm" onClick={() => setRefreshKey((v) => v + 1)}>
                <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
                {t('Try again')}
              </Button>
              <Link to="/reconciliations" className={buttonVariants({ variant: 'outline', size: 'sm' })}>
                {t('Back to history')}
              </Link>
            </div>
          </AlertDescription>
        </Alert>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <Link
            to="/reconciliations"
            className="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground hover:text-foreground"
          >
            <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Reconciliation history')}
          </Link>
          <h1 className="mt-3 text-[26px] font-semibold leading-tight tracking-tight">
            {t('Compare runs')}
          </h1>
          <p className="mt-1.5 text-[13px] text-muted-foreground">
            {t(
              'Side-by-side movement in {currency}. Amounts are never combined across currencies.',
              { currency: data.currency },
            )}
          </p>
        </div>
        <Link to="/reconciliations/new" className={buttonVariants({ variant: 'outline' })}>
          {t('New run')}
          <ArrowRight aria-hidden="true" className="h-3.5 w-3.5" />
        </Link>
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <SideCard label={t('Base period')} side={data.base} currency={data.currency} />
        <SideCard label={t('Comparison period')} side={data.compare} currency={data.currency} />
      </div>

      <Card>
        <CardHeader>
          <CardTitle>{t('What changed')}</CardTitle>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)_minmax(0,1fr)_minmax(0,0.9fr)] gap-3 border-b border-border pb-2 text-[10px] font-semibold uppercase tracking-[0.08em] text-muted-foreground">
            <span>{t('Metric')}</span>
            <span className="text-right">{t('Base')}</span>
            <span className="text-right">{t('Compare')}</span>
            <span className="text-right">{t('Delta')}</span>
          </div>
          <MetricRow
            label="Matched amount"
            base={data.base.matched_amount}
            compare={data.compare.matched_amount}
            delta={data.deltas.matched_amount}
            currency={data.currency}
            money
            positiveIsGood
          />
          <MetricRow
            label="Matched invoices"
            base={data.base.matched_count}
            compare={data.compare.matched_count}
            delta={data.deltas.matched_count}
            currency={data.currency}
            positiveIsGood
          />
          <MetricRow
            label="Exceptions"
            base={data.base.exception_count}
            compare={data.compare.exception_count}
            delta={data.deltas.exception_count}
            currency={data.currency}
          />
          <MetricRow
            label="Unmatched invoices"
            base={data.base.unmatched_invoice_count}
            compare={data.compare.unmatched_invoice_count}
            delta={data.deltas.unmatched_invoice_count}
            currency={data.currency}
          />
          <MetricRow
            label="Unmatched invoice value"
            base={data.base.unmatched_invoice_amount}
            compare={data.compare.unmatched_invoice_amount}
            delta={data.deltas.unmatched_invoice_amount}
            currency={data.currency}
            money
          />
          <MetricRow
            label="Unmatched payments"
            base={data.base.unmatched_payment_count}
            compare={data.compare.unmatched_payment_count}
            delta={data.deltas.unmatched_payment_count}
            currency={data.currency}
          />
          <MetricRow
            label="Unmatched payment value"
            base={data.base.unmatched_payment_amount}
            compare={data.compare.unmatched_payment_amount}
            delta={data.deltas.unmatched_payment_amount}
            currency={data.currency}
            money
          />
          <MetricRow
            label="Discrepancies"
            base={data.base.discrepancy_count}
            compare={data.compare.discrepancy_count}
            delta={data.deltas.discrepancy_count}
            currency={data.currency}
          />
        </CardContent>
      </Card>

      <div className="flex flex-wrap gap-2">
        <Link
          to={`/reconciliations/${data.base.id}`}
          className={buttonVariants({ variant: 'outline', size: 'sm' })}
        >
          {t('Open base run')}
        </Link>
        <Link
          to={`/reconciliations/${data.compare.id}`}
          className={buttonVariants({ variant: 'outline', size: 'sm' })}
        >
          {t('Open comparison run')}
        </Link>
      </div>
    </div>
  );
}
