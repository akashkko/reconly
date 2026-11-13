import { cn } from '@/lib/utils';

export function PairedMark({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={cn('h-4 w-4', className)}
    >
      <path d="M2.5 6.5h6M2.5 10h6" />
      <path d="m11 10 2.1 2.1L17.5 7" />
    </svg>
  );
}
