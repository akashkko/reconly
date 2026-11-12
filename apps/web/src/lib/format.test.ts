import { describe, expect, it } from 'vitest';
import {
  currencyEntries,
  formatDate,
  formatDateTime,
  formatMoney,
  isZeroDecimal,
  statusLabel,
  statusTone,
  sumDecimalStrings,
} from './format';

describe('formatMoney', () => {
  it('formats GBP decimal strings with thousands separators', () => {
    const formatted = formatMoney('1200.5', 'GBP');
    expect(formatted).toContain('£');
    expect(formatted).toContain('1,200.50');
  });

  it('uses the supplied currency code', () => {
    expect(formatMoney('99.90', 'EUR')).toContain('€');
  });

  it('formats Malaysian ringgit as the default currency', () => {
    expect(formatMoney('8490.50', 'MYR')).toContain('RM');
    expect(formatMoney('8490.50', 'MYR')).toContain('8,490.50');
  });

  it('falls back to MYR when the currency is invalid', () => {
    expect(formatMoney('10', 'pounds')).toContain('RM');
  });

  it('returns the original value when the amount is not numeric', () => {
    expect(formatMoney('not-a-number', 'GBP')).toBe('not-a-number');
  });

  it('does not round monetary values unpredictably', () => {
    expect(formatMoney('0.10', 'GBP')).toContain('0.10');
    expect(formatMoney('9999999.99', 'GBP')).toContain('9,999,999.99');
  });

  it('formats large values exactly without floating-point loss', () => {
    expect(formatMoney('1234567890123.45', 'MYR')).toContain('1,234,567,890,123.45');
  });
});

describe('date formatting', () => {
  it('formats a date-only value without timezone drift', () => {
    expect(formatDate('2026-01-01')).toBe('01 Jan 2026');
  });

  it('formats month names in Bahasa Melayu when requested', () => {
    expect(formatDate('2026-01-01', 'ms')).toContain('Jan');
  });

  it('handles missing and malformed values', () => {
    expect(formatDate(null)).toBe('—');
    expect(formatDate('')).toBe('—');
    expect(formatDate('not-a-date')).toBe('not-a-date');
  });

  it('formats timestamps with a time component', () => {
    const formatted = formatDateTime('2026-11-12T10:00:00Z');
    expect(formatted).not.toBe('—');
    expect(formatted).toContain('2026');
  });
});

describe('status metadata', () => {
  it('exposes human readable labels', () => {
    expect(statusLabel('matched')).toBe('Matched');
    expect(statusLabel('amount_discrepancy')).toBe('Amount discrepancy');
    expect(statusLabel('ambiguous_match')).toBe('Ambiguous match');
  });

  it('translates status labels to Bahasa Melayu when requested', () => {
    expect(statusLabel('matched', 'ms')).toBe('Dipadankan');
    expect(statusLabel('missing_payment', 'ms')).toBe('Pembayaran tiada');
  });

  it('maps statuses to tones', () => {
    expect(statusTone('matched')).toBe('success');
    expect(statusTone('date_discrepancy')).toBe('warning');
    expect(statusTone('missing_payment')).toBe('danger');
  });
});

describe('currency ordering and zero checks', () => {
  it('sorts large decimal strings exactly', () => {
    const entries = currencyEntries({
      USD: '9007199254740993.00',
      EUR: '9007199254740992.00',
    });
    expect(entries.map((entry) => entry.currency)).toEqual(['USD', 'EUR']);
  });

  it('puts MYR first and detects zero without floating point', () => {
    const entries = currencyEntries({ USD: '99.00', MYR: '1.00' });
    expect(entries.map((entry) => entry.currency)).toEqual(['MYR', 'USD']);
    expect(isZeroDecimal('0.00')).toBe(true);
    expect(isZeroDecimal('0.01')).toBe(false);
  });
});

describe('sumDecimalStrings', () => {
  it('adds decimal strings exactly', () => {
    expect(sumDecimalStrings(['0.10', '0.20'])).toBe('0.30');
    expect(sumDecimalStrings(['1200.50', '0.50'])).toBe('1201.00');
  });

  it('supports differing decimal scales', () => {
    expect(sumDecimalStrings(['1.5', '2.25'])).toBe('3.75');
  });

  it('supports negative values', () => {
    expect(sumDecimalStrings(['10.00', '-2.50'])).toBe('7.50');
    expect(sumDecimalStrings(['-10.00', '2.50'])).toBe('-7.50');
  });

  it('returns a zero default and skips invalid values', () => {
    expect(sumDecimalStrings([])).toBe('0.00');
    expect(sumDecimalStrings(['abc', '1.00'])).toBe('1.00');
  });
});
