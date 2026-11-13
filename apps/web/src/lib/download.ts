import type { ReportQuery } from '@/lib/api';

export function sanitizeFilenamePart(value: string | null | undefined): string {
  const trimmed = (value ?? '').trim();
  const cleaned = trimmed
    .replace(/[^a-zA-Z0-9._-]+/g, '-')
    .replace(/[-_.]{2,}/g, '-')
    .replace(/^[-_.]+|[-_.]+$/g, '')
    .slice(0, 80);
  return cleaned || 'download';
}

export function reconciliationExportFilename(id: string): string {
  return `reconciliation-${sanitizeFilenamePart(id)}.csv`;
}

export function reportFilename(
  periodLabel: string | null,
  query: Pick<ReportQuery, 'format' | 'type' | 'currency'>,
): string {
  const period = periodLabel ? sanitizeFilenamePart(periodLabel) : 'run';
  const currency = query.currency
    ? `-${sanitizeFilenamePart(query.currency).toUpperCase()}`
    : '';
  return `reconly-${sanitizeFilenamePart(query.type)}-${period}${currency}.${sanitizeFilenamePart(query.format)}`;
}

export function triggerBlobDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  anchor.rel = 'noopener';
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}
