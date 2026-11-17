import { describe, expect, it } from 'vitest';
import {
  reconciliationExportFilename,
  reportFilename,
  sanitizeFilenamePart,
} from './download';

describe('safe download filenames', () => {
  it('builds the reconciliation export filename', () => {
    expect(reconciliationExportFilename('run-123')).toBe('reconciliation-run-123.csv');
  });

  it('builds report filenames from the selected period and currency', () => {
    expect(
      reportFilename('2026-11', {
        format: 'xlsx',
        type: 'matched',
        currency: 'MYR',
      }),
    ).toBe('reconly-matched-2026-11-MYR.xlsx');
  });

  it('removes path separators and unsafe characters from filename parts', () => {
    expect(sanitizeFilenamePart('../../Acme / Q1\\2026')).toBe('Acme-Q1-2026');
    expect(sanitizeFilenamePart('   ')).toBe('download');
  });

  it('falls back when the period label is missing', () => {
    expect(
      reportFilename(null, {
        format: 'pdf',
        type: 'summary',
      }),
    ).toBe('reconly-summary-run.pdf');
  });
});
