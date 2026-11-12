import { statusLabel, statusTone, type StatusTone } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { ReconciliationStatus } from '@/types';

const TONE_DOTS: Record<StatusTone, string> = {
  success: 'bg-success',
  warning: 'bg-warning',
  danger: 'bg-destructive',
  info: 'bg-info',
  neutral: 'bg-muted-foreground',
};

export function StatusBadge({ status }: { status: ReconciliationStatus }) {
  useLanguage();
  const tone = statusTone(status);

  return (
    <span className="inline-flex items-center gap-2 whitespace-nowrap text-[13px] font-medium text-foreground">
      <span
        data-status-dot
        aria-hidden="true"
        className={cn('h-1.5 w-1.5 shrink-0 rounded-full', TONE_DOTS[tone])}
      />
      {statusLabel(status)}
    </span>
  );
}
