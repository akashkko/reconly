import { useEffect, useMemo, useState } from 'react';
import { ArrowLeft, Download, FileBarChart2, FileSpreadsheet, FileText, Loader2 } from 'lucide-react';
import { Link, useSearchParams } from 'react-router-dom';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { downloadReport, listReconciliations, type ReportFormat, type ReportType } from '@/lib/api';
import { reportFilename, triggerBlobDownload } from '@/lib/download';
import { formatDateTime, formatMoney } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import type { ReconciliationListItem } from '@/types';

const REPORT_TYPES: Array<{ value: ReportType; label: string; description: string }> = [
  { value: 'summary', label: 'Reconciliation summary', description: 'Run metadata, totals and currency-isolated matched value.' },
  { value: 'matched', label: 'Matched transactions', description: 'Every invoice and payment pair confirmed in this run.' },
  { value: 'unmatched_invoices', label: 'Unmatched invoices', description: 'Invoices with no confirmed payment, including value totals.' },
  { value: 'unmatched_payments', label: 'Unmatched payments', description: 'Payments with no confirmed invoice.' },
  { value: 'amount_discrepancies', label: 'Amount discrepancies', description: 'Matched candidates whose amounts differ beyond tolerance.' },
  { value: 'duplicates', label: 'Duplicate records', description: 'Duplicate invoices and payments flagged for review.' },
  { value: 'exceptions', label: 'Exception register', description: 'All non-matched findings with their investigation status.' },
];

const FORMATS: Array<{ value: ReportFormat; label: string; icon: typeof FileText; description: string }> = [
  { value: 'csv', label: 'CSV', icon: FileText, description: 'Audit-friendly rows' },
  { value: 'xlsx', label: 'Excel', icon: FileSpreadsheet, description: 'Formatted spreadsheet' },
  { value: 'pdf', label: 'PDF', icon: FileBarChart2, description: 'Shareable summary' },
];

function isReportType(value: string): value is ReportType {
  return REPORT_TYPES.some((entry) => entry.value === value);
}

export function ReportsPage() {
  const { t } = useLanguage();
  const [searchParams, setSearchParams] = useSearchParams();
  const [runs, setRuns] = useState<ReconciliationListItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const selectedRun = searchParams.get('run') ?? '';
  const reportType = searchParams.get('type') ?? 'summary';
  const [currency, setCurrency] = useState(searchParams.get('currency') ?? '');
  const [format, setFormat] = useState<ReportFormat>('csv');
  const [supplier, setSupplier] = useState('');
  const [status, setStatus] = useState('');
  const [dateFrom, setDateFrom] = useState('');
  const [dateTo, setDateTo] = useState('');
  const [downloading, setDownloading] = useState(false);
  const [downloadError, setDownloadError] = useState('');

  useEffect(() => {
    let active = true;
    setLoading(true);
    setError('');
    listReconciliations()
      .then((next) => {
        if (active) setRuns(next);
      })
      .catch((reason: unknown) => {
        if (active) {
          setError(reason instanceof Error ? reason.message : 'Runs could not be loaded.');
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const selected = runs.find((run) => run.id === selectedRun) ?? null;
  const currencies = useMemo(() => {
    if (!selected) return [];
    return Object.keys(selected.summary.matched_by_currency);
  }, [selected]);

  useEffect(() => {
    if (!selected) {
      return;
    }
    if (!currency || !currencies.includes(currency)) {
      setCurrency(currencies.includes('MYR') ? 'MYR' : currencies[0] ?? '');
    }
  }, [currency, currencies, selected]);

  const updateParams = (updates: Record<string, string | undefined>) => {
    const next = new URLSearchParams(searchParams);
    for (const [key, value] of Object.entries(updates)) {
      if (value) next.set(key, value);
      else next.delete(key);
    }
    setSearchParams(next);
  };

  const effectiveType: ReportType = isReportType(reportType) ? reportType : 'summary';
  const typeInfo = REPORT_TYPES.find((entry) => entry.value === effectiveType) ?? REPORT_TYPES[0];

  const handleDownload = async () => {
    if (!selected) {
      return;
    }
    const query = {
      format,
      type: effectiveType,
      currency: currency || undefined,
      supplier: supplier.trim() || undefined,
      status: status || undefined,
      date_from: dateFrom || undefined,
      date_to: dateTo || undefined,
    };
    setDownloading(true);
    setDownloadError('');
    try {
      const blob = await downloadReport(selected.id, query);
      triggerBlobDownload(blob, reportFilename(selected.period_label, query));
    } catch (reason) {
      setDownloadError(
        reason instanceof Error
          ? reason.message
          : t('The report could not be downloaded right now.'),
      );
    } finally {
      setDownloading(false);
    }
  };

  if (!loading && runs.length === 0 && !error) {
    return (
      <EmptyState
        icon={FileBarChart2}
        title={t('No reports available yet')}
        description={t('Run a reconciliation first. Reports are generated from stored results and always preserve currency isolation.')}
        action={
          <Link to="/reconciliations/new" className={buttonVariants()}>
            Start a reconciliation
          </Link>
        }
      />
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-[26px] font-semibold leading-tight tracking-tight">{t('Reports')}</h1>
          <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
            {t('Download currency-isolated CSV, Excel or PDF reports for any reconciliation run.')}
          </p>
        </div>
        <Link to="/reconciliations" className={buttonVariants({ variant: 'outline' })}>
          <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
          {t('History')}
        </Link>
      </div>

      {error ? (
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load reports')}</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_320px]">
        <div className="space-y-5">
          <Card>
            <CardHeader>
              <CardTitle>{t('Select a run')}</CardTitle>
              <CardDescription>{t('Reports are generated from the stored reconciliation.')}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              {loading ? (
                <Skeleton className="h-9 w-full" />
              ) : (
                <Select
                  value={selectedRun}
                  onChange={(event) => {
                    updateParams({ run: event.target.value || undefined, currency: undefined });
                    setCurrency('');
                  }}
                  aria-label={t('Reconciliation run')}
                >
                  <option value="">{t('Choose a reconciliation…')}</option>
                  {runs.map((run) => (
                    <option key={run.id} value={run.id}>
                      {run.period_label ?? `Run ${run.id.slice(0, 8)}`} — {formatDateTime(run.created_at)}
                    </option>
                  ))}
                </Select>
              )}

              {selected ? (
                <div className="rounded-md border border-border bg-secondary/30 p-3">
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge variant={selected.overall_status === 'completed' ? 'success' : 'warning'}>
                      {selected.overall_status === 'completed' ? t('Completed') : t('Needs review')}
                    </Badge>
                    <span className="text-[11px] text-muted-foreground">
                      {selected.summary.matched} matched · {selected.summary.review_required} need review
                    </span>
                  </div>
                  <p className="mt-2 text-[12px]">
                    {selected.period_label ?? 'No period label'} · {selected.summary.invoices_total}{' '}
                    invoices · {selected.summary.payments_total} payments
                  </p>
                  <div className="mt-2 flex flex-wrap gap-3 text-[11px] text-muted-foreground">
                    {Object.entries(selected.summary.matched_by_currency).map(([code, amount]) => (
                      <span key={code} className="font-mono">
                        {code} {formatMoney(amount, code)}
                      </span>
                    ))}
                  </div>
                </div>
              ) : null}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>{t('Report contents')}</CardTitle>
              <CardDescription>{t(typeInfo?.description ?? '')}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <div className="grid gap-2 sm:grid-cols-2">
                {REPORT_TYPES.map((entry) => (
                  <button
                    key={entry.value}
                    type="button"
                    onClick={() => updateParams({ type: entry.value })}
                    className={`rounded-md border px-3 py-2.5 text-left transition-colors ${
                      effectiveType === entry.value
                        ? 'border-primary/40 bg-accent/55'
                        : 'border-border hover:bg-secondary/50'
                    }`}
                  >
                    <span className="block text-[12px] font-medium">{t(entry.label)}</span>
                    <span className="mt-0.5 block text-[10px] leading-relaxed text-muted-foreground">
                      {t(entry.description)}
                    </span>
                  </button>
                ))}
              </div>

              <div className="grid gap-4 border-t border-border pt-4 sm:grid-cols-2">
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('Currency')}</Label>
                  <Select value={currency} onChange={(event) => setCurrency(event.target.value)}>
                    <option value="">{t('All currencies')}</option>
                    {(currencies.length > 0 ? currencies : ['MYR', 'USD', 'EUR', 'INR', 'GBP']).map(
                      (code) => (
                        <option key={code} value={code}>
                          {code}
                        </option>
                      ),
                    )}
                  </Select>
                </div>
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('Status')}</Label>
                  <Select value={status} onChange={(event) => setStatus(event.target.value)}>
                    <option value="">{t('All statuses')}</option>
                    <option value="matched">{t('Matched')}</option>
                    <option value="missing_payment">{t('Missing payment')}</option>
                    <option value="unmatched_payment">{t('Unmatched payment')}</option>
                    <option value="amount_discrepancy">{t('Amount discrepancy')}</option>
                    <option value="date_discrepancy">{t('Date discrepancy')}</option>
                    <option value="supplier_mismatch">{t('Supplier mismatch')}</option>
                    <option value="currency_mismatch">{t('Currency mismatch')}</option>
                    <option value="duplicate_invoice">{t('Duplicate invoice')}</option>
                    <option value="duplicate_payment">{t('Duplicate payment')}</option>
                    <option value="ambiguous_match">{t('Ambiguous match')}</option>
                  </Select>
                </div>
                <div className="space-y-1.5">
                  <Label className="text-[11px] text-muted-foreground">{t('Supplier contains')}</Label>
                  <Input
                    value={supplier}
                    onChange={(event) => setSupplier(event.target.value)}
                    placeholder={t('Optional')}
                  />
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <div className="space-y-1.5">
                    <Label className="text-[11px] text-muted-foreground">{t('From')}</Label>
                    <Input type="date" value={dateFrom} onChange={(event) => setDateFrom(event.target.value)} />
                  </div>
                  <div className="space-y-1.5">
                    <Label className="text-[11px] text-muted-foreground">{t('To')}</Label>
                    <Input type="date" value={dateTo} onChange={(event) => setDateTo(event.target.value)} />
                  </div>
                </div>
              </div>
            </CardContent>
          </Card>
        </div>

        <div className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle>{t('Download')}</CardTitle>
              <CardDescription>{t('Choose a format and generate the report.')}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              {FORMATS.map((entry) => {
                const Icon = entry.icon;
                return (
                  <button
                    key={entry.value}
                    type="button"
                    onClick={() => setFormat(entry.value)}
                    className={`flex w-full items-center gap-3 rounded-md border px-3 py-2.5 text-left transition-colors ${
                      format === entry.value
                        ? 'border-primary/40 bg-accent/55'
                        : 'border-border hover:bg-secondary/50'
                    }`}
                  >
                    <Icon aria-hidden="true" className="h-4 w-4 text-muted-foreground" />
                    <span className="flex-1">
                      <span className="block text-[12px] font-medium">{t(entry.label)}</span>
                      <span className="block text-[10px] text-muted-foreground">
                        {t(entry.description)}
                      </span>
                    </span>
                    {format === entry.value ? (
                      <span className="h-1.5 w-1.5 rounded-full bg-primary" aria-hidden="true" />
                    ) : null}
                  </button>
                );
              })}

              {selected ? (
                <Button className="w-full" onClick={() => void handleDownload()} disabled={downloading}>
                  {downloading ? (
                    <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Download aria-hidden="true" className="h-3.5 w-3.5" />
                  )}
                  {t('Download {format}', { format: format.toUpperCase() })}
                </Button>
              ) : (
                <Button className="w-full" disabled>
                  {t('Select a run to download')}
                </Button>
              )}

              {downloadError ? (
                <p className="text-[11px] text-destructive">{downloadError}</p>
              ) : null}

              <p className="text-[10px] leading-relaxed text-muted-foreground">
                {t('PDF reports include a summary page and the selected transaction detail. CSV and Excel preserve machine-readable amounts.')}
              </p>
            </CardContent>
          </Card>

          {selected ? (
            <div className="rounded-lg border border-border bg-card p-4 text-[11px] leading-relaxed text-muted-foreground">
              Need to compare this run?{' '}
              <Link to="/reconciliations" className="font-medium text-primary hover:underline">
                Select two runs in history
              </Link>
              .
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
