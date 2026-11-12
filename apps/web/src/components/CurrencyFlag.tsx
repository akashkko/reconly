import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

const FLAGS: Record<string, ReactNode> = {
  MYR: (
    <>
      <rect width="20" height="14" fill="#ffffff" />
      <g fill="#cc0001">
        {[0, 2, 4, 6, 8, 10, 12].map((y) => (
          <rect key={y} y={y} width="20" height="1" />
        ))}
      </g>
      <rect width="10" height="7" fill="#010066" />
      <circle cx="4.2" cy="3.5" r="2.35" fill="#ffcc00" />
      <circle cx="5.7" cy="3.5" r="1.75" fill="#010066" />
      <path
        d="m7.4 2.05.38 1.12h1.18l-.96.7.37 1.12-.97-.7-.96.7.37-1.12-.96-.7h1.18z"
        fill="#ffcc00"
      />
    </>
  ),
  USD: (
    <>
      <rect width="20" height="14" fill="#ffffff" />
      <g fill="#b22234">
        {[0, 2.15, 4.3, 6.45, 8.6, 10.75, 12.9].map((y) => (
          <rect key={y} y={y} width="20" height="1.08" />
        ))}
      </g>
      <rect width="8" height="7.5" fill="#3c3b6e" />
      <g fill="#ffffff">
        {[1.3, 3.1, 4.9, 6.7].map((x) =>
          [1.2, 2.8, 4.4, 6].map((y) => <circle key={`${x}-${y}`} cx={x} cy={y} r="0.28" />),
        )}
      </g>
    </>
  ),
  EUR: (
    <>
      <rect width="20" height="14" fill="#003399" />
      <g fill="#ffcc00">
        {Array.from({ length: 12 }, (_, index) => {
          const angle = (index / 12) * Math.PI * 2 - Math.PI / 2;
          return (
            <circle
              key={index}
              cx={10 + Math.cos(angle) * 4}
              cy={7 + Math.sin(angle) * 4}
              r="0.45"
            />
          );
        })}
      </g>
    </>
  ),
  INR: (
    <>
      <rect width="20" height="4.67" fill="#ff9933" />
      <rect y="4.67" width="20" height="4.66" fill="#ffffff" />
      <rect y="9.33" width="20" height="4.67" fill="#138808" />
      <circle cx="10" cy="7" r="1.55" fill="none" stroke="#000080" strokeWidth="0.35" />
      <g stroke="#000080" strokeWidth="0.18">
        {Array.from({ length: 12 }, (_, index) => {
          const angle = (index / 12) * Math.PI * 2;
          return (
            <line
              key={index}
              x1="10"
              y1="7"
              x2={10 + Math.cos(angle) * 1.4}
              y2={7 + Math.sin(angle) * 1.4}
            />
          );
        })}
      </g>
    </>
  ),
  GBP: (
    <>
      <rect width="20" height="14" fill="#012169" />
      <path d="M0 0l20 14M20 0L0 14" stroke="#ffffff" strokeWidth="4" />
      <path d="M0 0l20 14M20 0L0 14" stroke="#c8102e" strokeWidth="2" />
      <path d="M10 0v14M0 7h20" stroke="#ffffff" strokeWidth="5" />
      <path d="M10 0v14M0 7h20" stroke="#c8102e" strokeWidth="2.5" />
    </>
  ),
};

export function CurrencyFlag({ currency, className }: { currency: string; className?: string }) {
  const flag = FLAGS[currency.toUpperCase()];

  if (!flag) {
    return null;
  }

  return (
    <svg
      viewBox="0 0 20 14"
      aria-hidden="true"
      className={cn('h-3.5 w-5 shrink-0 rounded-[2px] ring-1 ring-inset ring-black/10', className)}
    >
      {flag}
    </svg>
  );
}
