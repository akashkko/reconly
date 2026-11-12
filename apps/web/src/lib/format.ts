import { getActiveLanguage, translate, type Language } from '@/lib/i18n';
import type { ReconciliationStatus } from '@/types';

export type StatusTone = 'success' | 'warning' | 'danger' | 'info' | 'neutral';

const STATUS_LABELS: Record<ReconciliationStatus, string> = {
  matched: 'Matched',
  amount_discrepancy: 'Amount discrepancy',
  date_discrepancy: 'Date discrepancy',
  supplier_mismatch: 'Supplier mismatch',
  currency_mismatch: 'Currency mismatch',
  duplicate_payment: 'Duplicate payment',
  duplicate_invoice: 'Duplicate invoice',
  missing_payment: 'Missing payment',
  unmatched_payment: 'Unmatched payment',
  ambiguous_match: 'Ambiguous match',
};

const STATUS_TONES: Record<ReconciliationStatus, StatusTone> = {
  matched: 'success',
  amount_discrepancy: 'warning',
  date_discrepancy: 'warning',
  supplier_mismatch: 'danger',
  currency_mismatch: 'danger',
  duplicate_payment: 'warning',
  duplicate_invoice: 'warning',
  missing_payment: 'danger',
  unmatched_payment: 'danger',
  ambiguous_match: 'warning',
};

const CURRENCY_PATTERN = /^[A-Za-z]{3}$/;

export const SUPPORTED_CURRENCIES = ['MYR', 'USD', 'EUR', 'INR', 'GBP'] as const;

export const CURRENCY_NAMES: Record<string, string> = {
  MYR: 'Malaysian Ringgit',
  USD: 'US Dollar',
  EUR: 'Euro',
  INR: 'Indian Rupee',
  GBP: 'British Pound',
};

const CURRENCY_NAMES_MS: Record<string, string> = {
  MYR: 'Ringgit Malaysia',
  USD: 'Dolar Amerika Syarikat',
  EUR: 'Euro',
  INR: 'Rupee India',
  GBP: 'Paun British',
};

export function currencyName(
  code: string,
  language: Language = getActiveLanguage(),
): string {
  return (language === 'ms' ? CURRENCY_NAMES_MS : CURRENCY_NAMES)[code] ?? code;
}

function groupDigits(whole: string): string {
  return whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}

export function formatMoney(amount: string, currency: string): string {
  const parsed = parseDecimal(amount);
  if (!parsed) {
    return amount;
  }

  const code = CURRENCY_PATTERN.test(currency) ? currency.toUpperCase() : 'MYR';
  const fraction = parsed.fraction.padEnd(2, '0').slice(0, 2);
  const whole = groupDigits(parsed.whole);

  try {
    const parts = new Intl.NumberFormat('en-MY', {
      style: 'currency',
      currency: code,
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).formatToParts(0);

    const formatted = parts
      .map((part) => {
        if (part.type === 'integer') {
          return whole;
        }
        if (part.type === 'group') {
          return '';
        }
        if (part.type === 'fraction') {
          return fraction;
        }
        return part.value;
      })
      .join('');

    return parsed.negative ? `-${formatted}` : formatted;
  } catch {
    return `${parsed.negative ? '-' : ''}${whole}.${fraction} ${code}`;
  }
}

export function isZeroDecimal(value: string): boolean {
  const parsed = parseDecimal(value);
  return parsed !== null && parsed.whole === '0' && /^0*$/.test(parsed.fraction);
}

export function formatAmount(amount: string): string {
  const parsed = parseDecimal(amount);
  if (!parsed) {
    return amount;
  }
  const fraction = parsed.fraction.padEnd(2, '0').slice(0, 2);
  return `${parsed.negative ? '-' : ''}${groupDigits(parsed.whole)}.${fraction}`;
}

function compareDecimalStrings(left: string, right: string): number {
  const a = parseDecimal(left);
  const b = parseDecimal(right);
  if (!a || !b) {
    return left.localeCompare(right);
  }
  if (a.negative !== b.negative) {
    return a.negative ? -1 : 1;
  }
  const sign = a.negative ? -1 : 1;
  const aWhole = a.whole.replace(/^0+/, '') || '0';
  const bWhole = b.whole.replace(/^0+/, '') || '0';
  if (aWhole.length !== bWhole.length) {
    return sign * (aWhole.length - bWhole.length);
  }
  if (aWhole !== bWhole) {
    return sign * (aWhole < bWhole ? -1 : 1);
  }
  const scale = Math.max(a.fraction.length, b.fraction.length);
  const aFraction = a.fraction.padEnd(scale, '0');
  const bFraction = b.fraction.padEnd(scale, '0');
  if (aFraction === bFraction) {
    return 0;
  }
  return sign * (aFraction < bFraction ? -1 : 1);
}

export function currencyEntries(
  totals: Record<string, string>,
): Array<{ currency: string; amount: string }> {
  return Object.entries(totals)
    .map(([currency, amount]) => ({ currency, amount }))
    .sort((left, right) => {
      if (left.currency === 'MYR' && right.currency !== 'MYR') {
        return -1;
      }
      if (right.currency === 'MYR' && left.currency !== 'MYR') {
        return 1;
      }
      const amountDifference = compareDecimalStrings(right.amount, left.amount);
      return amountDifference !== 0
        ? amountDifference
        : left.currency.localeCompare(right.currency);
    });
}

function parseDateValue(value: string): Date | null {
  const dateOnly = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (dateOnly) {
    const year = dateOnly[1];
    const month = dateOnly[2];
    const day = dateOnly[3];
    if (!year || !month || !day) {
      return null;
    }
    const date = new Date(Number(year), Number(month) - 1, Number(day));
    return Number.isNaN(date.getTime()) ? null : date;
  }

  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? null : parsed;
}

export function formatDate(
  value: string | null | undefined,
  language: Language = getActiveLanguage(),
): string {
  if (!value) {
    return '—';
  }

  const date = parseDateValue(value);
  if (!date) {
    return value;
  }

  return new Intl.DateTimeFormat(language === 'ms' ? 'ms-MY' : 'en-GB', {
    day: '2-digit',
    month: 'short',
    year: 'numeric',
  }).format(date);
}

export function formatDateTime(
  value: string | null | undefined,
  language: Language = getActiveLanguage(),
): string {
  if (!value) {
    return '—';
  }

  const date = parseDateValue(value);
  if (!date) {
    return value;
  }

  return new Intl.DateTimeFormat(language === 'ms' ? 'ms-MY' : 'en-GB', {
    day: '2-digit',
    month: 'short',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  }).format(date);
}

export function statusLabel(
  status: ReconciliationStatus,
  language: Language = getActiveLanguage(),
): string {
  return translate(language, STATUS_LABELS[status]);
}

export function statusTone(status: ReconciliationStatus): StatusTone {
  return STATUS_TONES[status];
}

function parseDecimal(value: string): { negative: boolean; whole: string; fraction: string } | null {
  const match = /^([+-])?(\d+)(?:\.(\d+))?$/.exec(value.trim());
  if (!match) {
    return null;
  }

  const whole = match[2];
  if (!whole) {
    return null;
  }

  return {
    negative: match[1] === '-',
    whole: whole.replace(/^0+(?=\d)/, ''),
    fraction: match[3] ?? '',
  };
}

/**
 * Adds decimal strings without converting them to floating point. Used only for
 * aggregate display totals; individual amounts stay strings end to end.
 */
export function sumDecimalStrings(values: readonly string[]): string {
  const parsed = values
    .map(parseDecimal)
    .filter((value): value is NonNullable<ReturnType<typeof parseDecimal>> => value !== null);

  if (parsed.length === 0) {
    return '0.00';
  }

  const scale = Math.max(2, ...parsed.map((value) => value.fraction.length));
  let total = 0n;

  for (const value of parsed) {
    const digits = `${value.whole}${value.fraction.padEnd(scale, '0')}`;
    const scaled = BigInt(digits);
    total += value.negative ? -scaled : scaled;
  }

  const negative = total < 0n;
  const absolute = negative ? -total : total;
  const asString = absolute.toString().padStart(scale + 1, '0');
  const whole = asString.slice(0, asString.length - scale);
  const fraction = asString.slice(asString.length - scale);

  return `${negative ? '-' : ''}${whole}.${fraction}`;
}
