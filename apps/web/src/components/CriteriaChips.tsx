import { Check, X } from 'lucide-react';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { MatchCriteria } from '@/types';

interface CriterionProps {
  ok: boolean;
  label: string;
  detail?: string;
}

function Criterion({ ok, label, detail }: CriterionProps) {
  const { t } = useLanguage();
  return (
    <div className="flex items-start gap-2">
      <span
        aria-hidden="true"
        className={cn('mt-0.5 shrink-0', ok ? 'text-success' : 'text-destructive')}
      >
        {ok ? <Check className="h-3.5 w-3.5" /> : <X className="h-3.5 w-3.5" />}
      </span>
      <div className="min-w-0">
        <dt className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          {t(label)}
        </dt>
        <dd className="mt-0.5 text-[12px] text-foreground">
          {ok ? t('Matched') : t('Not matched')}
          {detail ? (
            <>
              <span aria-hidden="true" className="text-muted-foreground">
                {' · '}
              </span>
              <span className="text-muted-foreground">{detail}</span>
            </>
          ) : null}
        </dd>
      </div>
    </div>
  );
}

export function CriteriaChips({ criteria }: { criteria: MatchCriteria }) {
  const { t } = useLanguage();
  const days = criteria.date_difference_days;
  const dateDetail =
    days === null ? t('No date') : t('{count} days', { count: Math.abs(days) });
  const amountDetail =
    criteria.amount_variance === null
      ? undefined
      : criteria.currency_matched
        ? t('Variance {amount}', { amount: criteria.amount_variance })
        : t('Not comparable across currencies');

  return (
    <dl className="grid gap-x-6 gap-y-3 sm:grid-cols-2 lg:grid-cols-3">
      <Criterion ok={criteria.invoice_reference_matched} label="Invoice reference" />
      <Criterion ok={criteria.supplier_matched} label="Supplier" />
      <Criterion ok={criteria.currency_matched} label="Currency" />
      <Criterion ok={criteria.amount_matched} label="Amount" detail={amountDetail} />
      <Criterion ok={criteria.date_within_window} label="Date window" detail={dateDetail} />
      {criteria.possible_match_count > 1 ? (
        <Criterion
          ok={false}
          label="Candidate matches"
          detail={t('{count} possible invoices', { count: criteria.possible_match_count })}
        />
      ) : null}
    </dl>
  );
}
