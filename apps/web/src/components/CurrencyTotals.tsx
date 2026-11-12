import { currencyEntries, formatAmount } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';

interface CurrencyTotalsProps {
  totals: Record<string, string>;
  limit?: number;
  emptyLabel?: string;
  className?: string;
  emphasis?: boolean;
  layout?: 'list' | 'grid';
}

export function CurrencyTotals({
  totals,
  limit,
  emptyLabel = '—',
  className,
  emphasis = false,
  layout = 'list',
}: CurrencyTotalsProps) {
  const { t } = useLanguage();
  const entries = currencyEntries(totals);

  if (entries.length === 0) {
    return <span className={cn('text-[13px] text-muted-foreground', className)}>{emptyLabel}</span>;
  }

  const visible = typeof limit === 'number' ? entries.slice(0, limit) : entries;
  const hidden = entries.length - visible.length;

  return (
    <div
      className={cn(
        layout === 'grid' ? 'grid grid-cols-2 gap-x-7 gap-y-1.5' : 'space-y-1',
        className,
      )}
    >
      {visible.map(({ currency, amount }) => (
        <div key={currency} className="flex items-baseline justify-between gap-3">
          <span className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
            {currency}
          </span>
          <span
            className={cn(
              'font-mono tabular-nums tracking-tight text-foreground',
              emphasis ? 'text-[14px] font-medium' : 'text-[12px]',
            )}
          >
            {formatAmount(amount)}
          </span>
        </div>
      ))}
      {hidden > 0 ? (
        <p
          className={cn(
            'pt-0.5 text-[11px] text-muted-foreground',
            layout === 'grid' && 'col-span-2',
          )}
          title={entries
            .map(({ currency, amount }) => `${currency} ${formatAmount(amount)}`)
            .join(' · ')}
        >
          {t('+{count} more currencies', { count: hidden })}
        </p>
      ) : null}
    </div>
  );
}
