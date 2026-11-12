import * as React from 'react';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';

type Point = { label: string; value: number; display: string };
type ActivityPoint = { label: string; matched: number; exceptions: number };
type ExceptionItem = { status: string; label: string; count: number };
type MonthlyItem = {
  label: string;
  from: string;
  to: string;
  matched: number;
  exceptions: number;
};

type OpenFilter = {
  status?: string;
  group?: 'matched' | 'exception';
  from?: string;
  to?: string;
};

export interface AnalyticsBentoProps {
  currency: string;
  matchedValue: { total: string; series: Point[] };
  activity: { total: number; series: ActivityPoint[] };
  exceptions: { total: number; items: ExceptionItem[] };
  monthly: { items: MonthlyItem[]; sufficientHistory: boolean };
  onOpen: (filter: OpenFilter) => void;
  className?: string;
}

const COLOR_MATCHED = '#08149c';
const COLOR_EXCEPTION = '#b54708';

const STATUS_COLORS: Record<string, string> = {
  amount_discrepancy: '#b54708',
  date_discrepancy: '#b7791f',
  supplier_mismatch: '#b42318',
  currency_mismatch: '#912018',
  duplicate_payment: '#7a2e0e',
  duplicate_invoice: '#8b4513',
  missing_payment: '#475467',
  unmatched_payment: '#344054',
  ambiguous_match: '#667085',
};

function useReducedMotion() {
  const [reduced, setReduced] = React.useState(false);
  React.useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
      return;
    }
    const media = window.matchMedia('(prefers-reduced-motion: reduce)');
    const update = () => setReduced(media.matches);
    update();
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  }, []);
  return reduced;
}

function useSize() {
  const ref = React.useRef<HTMLDivElement | null>(null);
  const [size, setSize] = React.useState({ w: 0, h: 0 });
  React.useEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === 'undefined') {
      return;
    }
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) {
        return;
      }
      const w = Math.round(entry.contentRect.width);
      const h = Math.round(entry.contentRect.height);
      setSize((previous) => (previous.w === w && previous.h === h ? previous : { w, h }));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return [ref, size] as const;
}

function smoothPath(points: Array<[number, number]>) {
  if (points.length === 0) {
    return '';
  }
  if (points.length === 1) {
    const [x, y] = points[0]!;
    return `M${x},${y}`;
  }
  const at = (index: number) => points[Math.max(0, Math.min(points.length - 1, index))]!;
  let path = `M${points[0]![0]},${points[0]![1]}`;
  for (let index = 0; index < points.length - 1; index += 1) {
    const p0 = at(index - 1);
    const p1 = at(index);
    const p2 = at(index + 1);
    const p3 = at(index + 2);
    const tension = 0.16;
    path += `C${p1[0] + (p2[0] - p0[0]) * tension},${p1[1] + (p2[1] - p0[1]) * tension} ${
      p2[0] - (p3[0] - p1[0]) * tension
    },${p2[1] - (p3[1] - p1[1]) * tension} ${p2[0]},${p2[1]}`;
  }
  return path;
}

type TooltipState = {
  x: number;
  y: number;
  title: string;
  rows: Array<{ label: string; value: string; color?: string }>;
};

function ChartTooltip({ tip }: { tip: TooltipState | null }) {
  if (!tip) {
    return null;
  }
  const left =
    typeof window !== 'undefined' ? Math.min(tip.x + 14, window.innerWidth - 220) : tip.x + 14;
  const top = typeof window !== 'undefined' ? Math.max(8, tip.y - 20) : tip.y;
  return (
    <div
      role="tooltip"
      className="pointer-events-none fixed z-50 min-w-[150px] rounded-lg border border-border bg-popover/95 px-3 py-2 text-[11px] text-popover-foreground shadow-popover backdrop-blur"
      style={{ left, top }}
    >
      <p className="mb-1 text-muted-foreground">{tip.title}</p>
      {tip.rows.map((row) => (
        <div key={row.label} className="flex items-center justify-between gap-4">
          <span className="inline-flex items-center gap-1.5 text-muted-foreground">
            {row.color ? (
              <i className="h-1.5 w-1.5 rounded-full" style={{ background: row.color }} />
            ) : null}
            {row.label}
          </span>
          <b className="font-mono font-medium tabular-nums">{row.value}</b>
        </div>
      ))}
    </div>
  );
}

function Card({
  children,
  className,
  label,
}: {
  children: React.ReactNode;
  className?: string;
  label: string;
}) {
  const { t } = useLanguage();
  return (
    <section
      aria-label={t(label)}
      className={cn(
        'relative min-w-0 overflow-hidden rounded-[20px] border border-border bg-card p-5 text-card-foreground shadow-sm sm:p-6 xl:p-4',
        className,
      )}
    >
      {children}
    </section>
  );
}

function EmptyChart({ message }: { message: string }) {
  return (
    <div className="flex h-[150px] items-center justify-center rounded-xl border border-dashed border-border bg-secondary/20 px-4 text-center text-[11px] leading-relaxed text-muted-foreground">
      {message}
    </div>
  );
}

function compact(value: number): string {
  if (Math.abs(value) >= 1_000_000) {
    return `${(value / 1_000_000).toFixed(1)}m`;
  }
  if (Math.abs(value) >= 1_000) {
    return `${(value / 1_000).toFixed(1)}k`;
  }
  return String(Math.round(value));
}

function MatchedValueCard({
  currency,
  total,
  series,
  onOpen,
  onTip,
}: {
  currency: string;
  total: string;
  series: Point[];
  onOpen: AnalyticsBentoProps['onOpen'];
  onTip: (tip: TooltipState | null) => void;
}) {
  const { t } = useLanguage();
  const [ref, { w, h }] = useSize();
  const reduced = useReducedMotion();
  const [drawn, setDrawn] = React.useState(false);
  const [hover, setHover] = React.useState<number | null>(null);
  const hasValue = series.some((point) => point.value !== 0);

  React.useEffect(() => {
    if (!w) {
      return;
    }
    const frame = requestAnimationFrame(() => setDrawn(true));
    return () => cancelAnimationFrame(frame);
  }, [w]);

  const values = series.map((point) => point.value);
  const max = Math.max(...values, 1);
  const top = 22;
  const bottom = 18;
  const point = (index: number): [number, number] => {
    const x =
      series.length === 1
        ? w / 2
        : 10 + (index / Math.max(1, series.length - 1)) * (w - 58);
    const y = top + (1 - values[index]! / max) * (h - top - bottom);
    return [x, y];
  };
  const points = series.map((_, index) => point(index));
  const path = w > 0 ? smoothPath(points) : '';
  const ticks = [0, max / 2, max];

  return (
    <Card label="Matched value" className="col-span-12 lg:col-span-5">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
            {t('Matched value')}
          </p>
          <p className="mt-2 font-mono text-[32px] font-medium leading-none tracking-tight tabular-nums text-foreground">
            {total}
          </p>
          <p className="mt-1.5 text-[11px] text-muted-foreground">
            {t('{currency} - selected currency', { currency })}
          </p>
        </div>
        <span className="rounded-md border border-border bg-secondary/50 px-2 py-1 font-mono text-[10px] font-medium tabular-nums text-muted-foreground">
          {currency}
        </span>
      </div>

      {!hasValue ? (
        <div className="mt-4">
          <EmptyChart
            message={t('No matched value in {currency} for this period.', { currency })}
          />
        </div>
      ) : (
        <div
          ref={ref}
          className="relative mt-4 h-[144px] xl:mt-3 xl:h-[104px]"
          role="img"
          aria-label={t('Matched value in {currency} over time', { currency })}
        >
          {w > 0 ? (
            <svg width={w} height={h} className="block overflow-visible">
              <defs>
                <linearGradient id="matched-line" x1="0" x2="1" y1="0" y2="0">
                  <stop offset="0" stopColor={COLOR_MATCHED} stopOpacity="0.45" />
                  <stop offset="1" stopColor={COLOR_MATCHED} />
                </linearGradient>
                <linearGradient id="matched-area" x1="0" x2="0" y1="0" y2="1">
                  <stop offset="0" stopColor={COLOR_MATCHED} stopOpacity="0.16" />
                  <stop offset="1" stopColor={COLOR_MATCHED} stopOpacity="0" />
                </linearGradient>
              </defs>
              {ticks.map((tick) => {
                const y = top + (1 - tick / max) * (h - top - bottom);
                return (
                  <g key={tick}>
                    <line x1={0} x2={w - 46} y1={y} y2={y} className="stroke-border" strokeWidth={1} />
                    <text x={w - 4} y={y - 4} textAnchor="end" fontSize={9} className="fill-muted-foreground">
                      {compact(tick)}
                    </text>
                  </g>
                );
              })}
              <path d={`${path}L${points[points.length - 1]![0]},${h - bottom}L${points[0]![0]},${h - bottom}Z`} fill="url(#matched-area)" />
              <path
                d={path}
                fill="none"
                stroke="url(#matched-line)"
                strokeWidth={2.5}
                strokeLinecap="round"
                pathLength={1}
                style={{
                  strokeDasharray: 1,
                  strokeDashoffset: drawn || reduced ? 0 : 1,
                  transition: reduced ? 'none' : 'stroke-dashoffset 900ms ease-out',
                }}
              />
              <circle cx={points[points.length - 1]![0]} cy={points[points.length - 1]![1]} r={3.5} fill={COLOR_MATCHED} className="stroke-card" strokeWidth={2} />
              {series.map((entry, index) => (
                <circle
                  key={entry.label}
                  cx={points[index]![0]}
                  cy={points[index]![1]}
                  r={hover === index ? 5 : 2.5}
                  fill={COLOR_MATCHED}
                  className="cursor-pointer stroke-card"
                  strokeWidth={1.5}
                  tabIndex={0}
                  role="button"
                  aria-label={`Open matched findings for ${entry.label}: ${entry.display}`}
                  onMouseEnter={(event) => {
                    setHover(index);
                    onTip({
                      x: event.clientX,
                      y: event.clientY,
                      title: entry.label,
                      rows: [{ label: `Matched ${currency}`, value: entry.display, color: COLOR_MATCHED }],
                    });
                  }}
                  onMouseLeave={() => {
                    setHover(null);
                    onTip(null);
                  }}
                  onClick={() => onOpen({ status: 'matched', from: entry.label, to: entry.label })}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter' || event.key === ' ') {
                      event.preventDefault();
                      onOpen({ status: 'matched', from: entry.label, to: entry.label });
                    }
                  }}
                />
              ))}
              <text x={0} y={h - 2} fontSize={9} className="fill-muted-foreground">
                {series[0]?.label}
              </text>
              <text x={w - 46} y={h - 2} textAnchor="end" fontSize={9} className="fill-muted-foreground">
                {series[series.length - 1]?.label}
              </text>
            </svg>
          ) : null}
        </div>
      )}
      {series.length < 2 ? (
        <p className="mt-3 text-[10px] leading-relaxed text-muted-foreground xl:mt-2">
          {t('One period of data; add another reconciliation run to see a trend.')}
        </p>
      ) : null}
    </Card>
  );
}

function ActivityCard({
  total,
  series,
  currency,
  onOpen,
  onTip,
}: {
  total: number;
  series: ActivityPoint[];
  currency: string;
  onOpen: AnalyticsBentoProps['onOpen'];
  onTip: (tip: TooltipState | null) => void;
}) {
  const { t } = useLanguage();
  const [ref, { w, h }] = useSize();
  const reduced = useReducedMotion();
  const [drawn, setDrawn] = React.useState(false);
  const [hover, setHover] = React.useState<number | null>(null);
  const hasActivity = series.some((point) => point.matched + point.exceptions > 0);

  React.useEffect(() => {
    if (!w) {
      return;
    }
    const frame = requestAnimationFrame(() => setDrawn(true));
    return () => cancelAnimationFrame(frame);
  }, [w]);

  const max = Math.max(...series.map((point) => Math.max(point.matched, point.exceptions)), 1);
  const top = 22;
  const bottom = 18;
  const xAt = (index: number) =>
    series.length === 1 ? w / 2 : 8 + (index / Math.max(1, series.length - 1)) * (w - 58);
  const yAt = (value: number) => top + (1 - value / max) * (h - top - bottom);
  const matchedPoints = series.map((point, index) => [xAt(index), yAt(point.matched)] as [number, number]);
  const exceptionPoints = series.map((point, index) => [xAt(index), yAt(point.exceptions)] as [number, number]);

  return (
    <Card label="Reconciliation activity" className="col-span-12 lg:col-span-7">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
            {t('Reconciliation activity')}
          </p>
          <p className="mt-2 text-[32px] font-semibold leading-none tracking-tight tabular-nums text-foreground">
            {total}
          </p>
          <p className="mt-1.5 text-[11px] text-muted-foreground">
            {t('matched and exception findings - {currency}', { currency })}
          </p>
        </div>
        <div className="flex gap-3 text-[10px] text-muted-foreground">
          <span className="inline-flex items-center gap-1.5">
            <i className="h-1.5 w-1.5 rounded-full" style={{ background: COLOR_MATCHED }} />
            {t('Matched')}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <i className="h-1.5 w-1.5 rounded-full" style={{ background: COLOR_EXCEPTION }} />
            {t('Exceptions')}
          </span>
        </div>
      </div>

      {!hasActivity ? (
        <div className="mt-4">
          <EmptyChart message={t('No reconciliation activity in this period.')} />
        </div>
      ) : (
        <div
          ref={ref}
          className="relative mt-4 h-[150px] xl:mt-3 xl:h-[106px]"
          role="img"
          aria-label={t('Matched versus exception findings over time')}
        >
          {w > 0 ? (
            <svg width={w} height={h} className="block overflow-visible">
              {[0, max / 2, max].map((tick) => {
                const y = yAt(tick);
                return (
                  <g key={tick}>
                    <line x1={0} x2={w - 46} y1={y} y2={y} className="stroke-border" strokeWidth={1} />
                    <text x={w - 4} y={y - 4} textAnchor="end" fontSize={9} className="fill-muted-foreground">
                      {compact(tick)}
                    </text>
                  </g>
                );
              })}
              <path
                d={smoothPath(matchedPoints)}
                fill="none"
                stroke={COLOR_MATCHED}
                strokeWidth={2.2}
                strokeLinecap="round"
                pathLength={1}
                style={{
                  strokeDasharray: 1,
                  strokeDashoffset: drawn || reduced ? 0 : 1,
                  transition: reduced ? 'none' : 'stroke-dashoffset 900ms ease-out',
                }}
              />
              <path
                d={smoothPath(exceptionPoints)}
                fill="none"
                stroke={COLOR_EXCEPTION}
                strokeWidth={2.2}
                strokeLinecap="round"
                pathLength={1}
                style={{
                  strokeDasharray: 1,
                  strokeDashoffset: drawn || reduced ? 0 : 1,
                  transition: reduced ? 'none' : 'stroke-dashoffset 900ms ease-out 100ms',
                }}
              />
              {series.map((entry, index) => (
                <g key={entry.label}>
                  <circle cx={matchedPoints[index]![0]} cy={matchedPoints[index]![1]} r={hover === index ? 4.5 : 2.2} fill={COLOR_MATCHED} />
                  <circle cx={exceptionPoints[index]![0]} cy={exceptionPoints[index]![1]} r={hover === index ? 4.5 : 2.2} fill={COLOR_EXCEPTION} />
                  <rect
                    x={xAt(index) - Math.max(4, (w - 58) / Math.max(1, series.length) / 2)}
                    y={0}
                    width={Math.max(8, (w - 58) / Math.max(1, series.length))}
                    height={h}
                    fill="transparent"
                    className="cursor-pointer"
                    tabIndex={0}
                    role="button"
                    aria-label={`Open findings for ${entry.label}`}
                    onMouseEnter={(event) => {
                      setHover(index);
                      onTip({
                        x: event.clientX,
                        y: event.clientY,
                        title: entry.label,
                        rows: [
                          { label: 'Matched', value: String(entry.matched), color: COLOR_MATCHED },
                          { label: 'Exceptions', value: String(entry.exceptions), color: COLOR_EXCEPTION },
                        ],
                      });
                    }}
                    onMouseLeave={() => {
                      setHover(null);
                      onTip(null);
                    }}
                    onClick={() => onOpen({ from: entry.label, to: entry.label })}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' || event.key === ' ') {
                        event.preventDefault();
                        onOpen({ from: entry.label, to: entry.label });
                      }
                    }}
                  />
                </g>
              ))}
              <text x={0} y={h - 2} fontSize={9} className="fill-muted-foreground">
                {series[0]?.label}
              </text>
              <text x={w - 46} y={h - 2} textAnchor="end" fontSize={9} className="fill-muted-foreground">
                {series[series.length - 1]?.label}
              </text>
            </svg>
          ) : null}
        </div>
      )}
      {series.length < 2 ? (
        <p className="mt-3 text-[10px] leading-relaxed text-muted-foreground xl:mt-2">
          {t(
            'One period of data; add another reconciliation run to see matched versus exception trends.',
          )}
        </p>
      ) : null}
    </Card>
  );
}

type Rect = { item: ExceptionItem; x: number; y: number; w: number; h: number };

function squarify(items: ExceptionItem[], x: number, y: number, w: number, h: number): Rect[] {
  const total = items.reduce((sum, item) => sum + item.count, 0) || 1;
  const scale = (w * h) / total;
  let remaining = items.map((item) => ({ item, area: item.count * scale }));
  const out: Rect[] = [];

  const worst = (row: typeof remaining, length: number) => {
    const sum = row.reduce((acc, entry) => acc + entry.area, 0);
    const max = Math.max(...row.map((entry) => entry.area));
    const min = Math.min(...row.map((entry) => entry.area));
    return Math.max((length * length * max) / (sum * sum), (sum * sum) / (length * length * min));
  };

  while (remaining.length > 0) {
    const length = Math.min(w, h);
    const row = [remaining[0]!];
    let index = 1;
    while (index < remaining.length && worst([...row, remaining[index]!], length) <= worst(row, length)) {
      row.push(remaining[index]!);
      index += 1;
    }
    remaining = remaining.slice(index);
    const area = row.reduce((sum, entry) => sum + entry.area, 0);
    if (w >= h) {
      const columnWidth = area / h;
      let cursor = y;
      for (const entry of row) {
        const tileHeight = entry.area / columnWidth;
        out.push({ item: entry.item, x, y: cursor, w: columnWidth, h: tileHeight });
        cursor += tileHeight;
      }
      x += columnWidth;
      w -= columnWidth;
    } else {
      const rowHeight = area / w;
      let cursor = x;
      for (const entry of row) {
        const tileWidth = entry.area / rowHeight;
        out.push({ item: entry.item, x: cursor, y, w: tileWidth, h: rowHeight });
        cursor += tileWidth;
      }
      y += rowHeight;
      h -= rowHeight;
    }
  }

  return out;
}

function ExceptionTreemap({
  total,
  items,
  onOpen,
  onTip,
}: {
  total: number;
  items: ExceptionItem[];
  onOpen: AnalyticsBentoProps['onOpen'];
  onTip: (tip: TooltipState | null) => void;
}) {
  const { t } = useLanguage();
  const [ref, { w, h }] = useSize();
  const nonZero = items.filter((item) => item.count > 0);
  const rects = w > 0 ? squarify(nonZero, 0, 0, w, h) : [];

  return (
    <Card label="Exception breakdown" className="col-span-12 lg:col-span-7">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
            {t('Exception breakdown')}
          </p>
          <p className="mt-2 text-[32px] font-semibold leading-none tracking-tight tabular-nums text-foreground">
            {total}
          </p>
          <p className="mt-1.5 text-[11px] text-muted-foreground">
            {t('findings requiring review, grouped by type')}
          </p>
        </div>
      </div>
      {nonZero.length === 0 ? (
        <div className="mt-4">
          <EmptyChart message={t('No exceptions in this period.')} />
        </div>
      ) : (
        <div
          ref={ref}
          className="relative mt-4 h-[250px] xl:mt-3 xl:h-[174px]"
          role="img"
          aria-label={t('Exception counts by type')}
        >
          {rects.map((rect) => {
            const color = STATUS_COLORS[rect.item.status] ?? '#667085';
            const showLabel = rect.w >= 80 && rect.h >= 44;
            return (
              <button
                key={rect.item.status}
                type="button"
                className="absolute flex flex-col justify-between rounded-lg p-2.5 text-left text-white outline-none transition-[filter] hover:brightness-110 focus-visible:ring-2 focus-visible:ring-ring"
                style={{
                  left: rect.x,
                  top: rect.y,
                  width: Math.max(0, rect.w - 4),
                  height: Math.max(0, rect.h - 4),
                  background: color,
                }}
                aria-label={t('Open {type} findings', { type: rect.item.label })}
                onMouseEnter={(event) =>
                  onTip({
                    x: event.clientX,
                    y: event.clientY,
                    title: rect.item.label,
                    rows: [{ label: 'Findings', value: String(rect.item.count), color }],
                  })
                }
                onMouseLeave={() => onTip(null)}
                onClick={() => onOpen({ status: rect.item.status })}
              >
                {showLabel ? (
                  <>
                    <span className="text-[10px] font-medium uppercase tracking-[0.04em] opacity-90">
                      {rect.item.label}
                    </span>
                    <span className="font-mono text-[22px] font-medium leading-none tabular-nums">
                      {rect.item.count}
                    </span>
                  </>
                ) : (
                  <span className="font-mono text-[12px] font-medium tabular-nums">{rect.item.count}</span>
                )}
              </button>
            );
          })}
        </div>
      )}
    </Card>
  );
}

function MonthlyPerformance({
  items,
  sufficientHistory,
  onOpen,
  onTip,
}: {
  items: MonthlyItem[];
  sufficientHistory: boolean;
  onOpen: AnalyticsBentoProps['onOpen'];
  onTip: (tip: TooltipState | null) => void;
}) {
  const { t } = useLanguage();
  const [ref, { w, h }] = useSize();
  const max = Math.max(...items.map((item) => Math.max(item.matched, item.exceptions)), 1);
  const top = 18;
  const bottom = 24;
  const groupWidth = w > 0 ? (w - 12) / Math.max(1, items.length) : 0;
  const barWidth = Math.max(5, Math.min(16, groupWidth * 0.28));
  const activeMonths = items.filter((item) => item.matched + item.exceptions > 0).length;

  return (
    <Card label="Monthly performance" className="col-span-12 lg:col-span-5">
      <div>
        <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          {t('Monthly performance')}
        </p>
        <p className="mt-2 text-[32px] font-semibold leading-none tracking-tight tabular-nums text-foreground">
          {activeMonths}
        </p>
        <p className="mt-1.5 text-[11px] text-muted-foreground">
          {t('{count} months with activity - matched vs exceptions', { count: activeMonths })}
        </p>
      </div>
      {items.length === 0 ? (
        <div className="mt-4">
          <EmptyChart message={t('No monthly history in this period.')} />
        </div>
      ) : (
        <div
          ref={ref}
          className="relative mt-4 h-[190px] xl:mt-3 xl:h-[136px]"
          role="img"
          aria-label={t('Monthly matched versus exception volumes')}
        >
          {w > 0 ? (
            <svg width={w} height={h} className="block overflow-visible">
              {[0, max / 2, max].map((tick) => {
                const y = top + (1 - tick / max) * (h - top - bottom);
                return <line key={tick} x1={0} x2={w} y1={y} y2={y} className="stroke-border" strokeWidth={1} />;
              })}
              {items.map((item, index) => {
                const center = 6 + groupWidth * index + groupWidth / 2;
                const matchedHeight = (item.matched / max) * (h - top - bottom);
                const exceptionHeight = (item.exceptions / max) * (h - top - bottom);
                return (
                  <g key={item.label}>
                    <rect
                      x={center - barWidth - 2}
                      y={h - bottom - matchedHeight}
                      width={barWidth}
                      height={Math.max(matchedHeight, item.matched > 0 ? 2 : 0)}
                      rx={2}
                      fill={COLOR_MATCHED}
                      className="cursor-pointer"
                      tabIndex={0}
                      role="button"
                      aria-label={t('Open {month} matched findings', { month: item.label })}
                      onMouseEnter={(event) =>
                        onTip({
                          x: event.clientX,
                          y: event.clientY,
                          title: item.label,
                          rows: [
                            { label: 'Matched', value: String(item.matched), color: COLOR_MATCHED },
                            { label: 'Exceptions', value: String(item.exceptions), color: COLOR_EXCEPTION },
                          ],
                        })
                      }
                      onMouseLeave={() => onTip(null)}
                      onClick={() => onOpen({ group: 'matched', from: item.from, to: item.to })}
                    />
                    <rect
                      x={center + 2}
                      y={h - bottom - exceptionHeight}
                      width={barWidth}
                      height={Math.max(exceptionHeight, item.exceptions > 0 ? 2 : 0)}
                      rx={2}
                      fill={COLOR_EXCEPTION}
                      className="cursor-pointer"
                      tabIndex={0}
                      role="button"
                      aria-label={t('Open {month} exception findings', { month: item.label })}
                      onMouseEnter={(event) =>
                        onTip({
                          x: event.clientX,
                          y: event.clientY,
                          title: item.label,
                          rows: [
                            { label: 'Matched', value: String(item.matched), color: COLOR_MATCHED },
                            { label: 'Exceptions', value: String(item.exceptions), color: COLOR_EXCEPTION },
                          ],
                        })
                      }
                      onMouseLeave={() => onTip(null)}
                      onClick={() => onOpen({ group: 'exception', from: item.from, to: item.to })}
                    />
                    <text x={center} y={h - 5} textAnchor="middle" fontSize={9} className="fill-muted-foreground">
                      {item.label}
                    </text>
                  </g>
                );
              })}
            </svg>
          ) : null}
        </div>
      )}
      {!sufficientHistory ? (
        <p className="mt-3 border-t border-border pt-3 text-[10px] leading-relaxed text-muted-foreground xl:mt-2 xl:pt-2">
          {t(
            'At least two months with reconciliation activity are needed before month-over-month comparisons are meaningful.',
          )}
        </p>
      ) : null}
    </Card>
  );
}

export function AnalyticsBento({
  currency,
  matchedValue,
  activity,
  exceptions,
  monthly,
  onOpen,
  className,
}: AnalyticsBentoProps) {
  const [tip, setTip] = React.useState<TooltipState | null>(null);

  return (
    <div className={cn('relative', className)}>
      <div className="grid grid-cols-12 gap-4 xl:gap-3">
        <MatchedValueCard
          currency={currency}
          total={matchedValue.total}
          series={matchedValue.series}
          onOpen={onOpen}
          onTip={setTip}
        />
        <ActivityCard
          total={activity.total}
          series={activity.series}
          currency={currency}
          onOpen={onOpen}
          onTip={setTip}
        />
        <ExceptionTreemap
          total={exceptions.total}
          items={exceptions.items}
          onOpen={onOpen}
          onTip={setTip}
        />
        <MonthlyPerformance
          items={monthly.items}
          sufficientHistory={monthly.sufficientHistory}
          onOpen={onOpen}
          onTip={setTip}
        />
      </div>
      <ChartTooltip tip={tip} />
    </div>
  );
}
