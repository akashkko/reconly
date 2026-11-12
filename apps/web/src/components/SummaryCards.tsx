import { useState, type ReactNode } from 'react';
import { CurrencyFlag } from '@/components/CurrencyFlag';
import { CurrencySelect } from '@/components/CurrencySelect';
import { formatAmount } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { Summary } from '@/types';

function Metric({
  label,
  value,
  detail,
  children,
  className,
  action,
}: {
  label: string;
  value?: string;
  detail?: string;
  children?: ReactNode;
  className?: string;
  action?: ReactNode;
}) {
  return (
    <div className={cn('min-w-0 bg-card p-5', className)}>
      <div className="flex items-start justify-between gap-3">
        <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          {label}
        </p>
        {action}
      </div>
      {value ? (
        <p className="mt-2 text-[28px] font-semibold leading-none tracking-tight tabular-nums text-foreground">
          {value}
        </p>
      ) : null}
      {children ? <div className="mt-3">{children}</div> : null}
      {detail ? <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground">{detail}</p> : null}
    </div>
  );
}

export function SummaryCards({ summary }: { summary: Summary }) {
  const { t } = useLanguage();
  const discrepancies =
    summary.amount_discrepancies +
    summary.date_discrepancies +
    summary.supplier_mismatches +
    summary.currency_mismatches;
  const duplicates = summary.duplicate_payments + summary.duplicate_invoices;
  const [selectedCurrency, setSelectedCurrency] = useState('MYR');
  const selectedAmount = summary.matched_by_currency[selectedCurrency];
  const selectedVariance = summary.variance_by_currency[selectedCurrency];

  return (
    <section
      aria-label={t('Reconciliation summary')}
      className="grid grid-cols-2 gap-px overflow-hidden rounded-lg border border-border bg-border xl:grid-cols-5"
    >
      <Metric
        label={t('Matched value')}
        className="col-span-2"
        action={
          <CurrencySelect value={selectedCurrency} onChange={setSelectedCurrency} />
        }
        detail={
          selectedAmount
            ? t('{count} matched invoices in this run', { count: summary.matched })
            : t('No matched value in {currency}', { currency: selectedCurrency })
        }
      >
        <div className="flex items-center gap-2">
          <CurrencyFlag currency={selectedCurrency} className="h-4 w-6" />
          <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
            {selectedCurrency}
          </span>
          <span className="ml-1 font-mono text-[24px] font-medium tabular-nums tracking-tight text-foreground">
            {selectedAmount ? formatAmount(selectedAmount) : '—'}
          </span>
        </div>
        {selectedVariance ? (
          <p className="mt-1 text-[10px] text-warning">
            {t('Variance {amount} {currency}', {
              amount: formatAmount(selectedVariance),
              currency: selectedCurrency,
            })}
          </p>
        ) : null}
      </Metric>
      <Metric
        label={t('Matched')}
        value={String(summary.matched)}
        detail={t('{invoices} invoices - {payments} payments in this run', {
          invoices: summary.invoices_total,
          payments: summary.payments_total,
        })}
      />
      <Metric
        label={t('Needs review')}
        value={String(summary.review_required)}
        detail={t('{ambiguous} ambiguous - {duplicates} duplicate - {missing} missing/unmatched', {
          ambiguous: summary.ambiguous_matches,
          duplicates,
          missing: summary.missing_payments + summary.unmatched_payments,
        })}
      />
      <Metric
        label={t('Discrepancies')}
        className="col-span-2 xl:col-span-1"
        value={String(discrepancies)}
        detail={t('{amount} amount - {date} date - {supplier} supplier/currency', {
          amount: summary.amount_discrepancies,
          date: summary.date_discrepancies,
          supplier: summary.supplier_mismatches + summary.currency_mismatches,
        })}
      />
    </section>
  );
}
