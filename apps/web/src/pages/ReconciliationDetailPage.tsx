import { useEffect, useState } from 'react';
import {
  ArrowLeft,
  Download,
  FileQuestion,
  FileText,
  Loader2,
  RefreshCw,
  ShieldAlert,
} from 'lucide-react';
import { Link, useParams } from 'react-router-dom';
import { EmptyState } from '@/components/EmptyState';
import { ResultsTable } from '@/components/ResultsTable';
import { SummaryCards } from '@/components/SummaryCards';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { ApiClientError, downloadReconciliationExport, getReconciliation } from '@/lib/api';
import { reconciliationExportFilename, triggerBlobDownload } from '@/lib/download';
import { formatDateTime } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { NotFoundPage } from '@/pages/NotFoundPage';
import type { ReconciliationDetail } from '@/types';

function DetailSkeleton() {
  return (
    <div className="space-y-6">
      <Skeleton className="h-3 w-28" />
      <Skeleton className="h-8 w-64" />
      <Skeleton className="h-4 w-96" />
      <div className="grid gap-px overflow-hidden rounded-lg border border-border bg-border sm:grid-cols-2 xl:grid-cols-4">
        {[0, 1, 2, 3].map((item) => (
          <div key={item} className="bg-card p-5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="mt-3 h-8 w-24" />
            <Skeleton className="mt-2 h-3 w-32" />
          </div>
        ))}
      </div>
      <Skeleton className="h-96 w-full" />
    </div>
  );
}

export function ReconciliationDetailPage() {
  const { t } = useLanguage();
  const { id } = useParams<{ id: string }>();
  const [detail, setDetail] = useState<ReconciliationDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notFound, setNotFound] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  const [exporting, setExporting] = useState(false);
  const [downloadError, setDownloadError] = useState('');

  const handleExport = async () => {
    if (!detail) {
      return;
    }
    setExporting(true);
    setDownloadError('');
    try {
      const blob = await downloadReconciliationExport(detail.id);
      triggerBlobDownload(blob, reconciliationExportFilename(detail.id));
    } catch (reason) {
      setDownloadError(
        reason instanceof Error
          ? reason.message
          : t('The export could not be downloaded right now.'),
      );
    } finally {
      setExporting(false);
    }
  };

  useEffect(() => {
    if (!id) {
      setLoading(false);
      setNotFound(true);
      return;
    }

    let active = true;
    setLoading(true);
    setError('');
    setNotFound(false);
    setDetail(null);

    getReconciliation(id)
      .then((next) => {
        if (active) {
          setDetail(next);
        }
      })
      .catch((reason: unknown) => {
        if (!active) {
          return;
        }
        if (reason instanceof ApiClientError && reason.status === 404) {
          setNotFound(true);
          return;
        }
        setError(
          reason instanceof Error
            ? reason.message
            : t('The reconciliation could not be loaded right now.'),
        );
      })
      .finally(() => {
        if (active) {
          setLoading(false);
        }
      });

    return () => {
      active = false;
    };
  }, [id, refreshKey]);

  if (!id) {
    return <NotFoundPage />;
  }

  if (loading) {
    return <DetailSkeleton />;
  }

  if (notFound) {
    return (
      <EmptyState
        icon={FileQuestion}
        title={t('Reconciliation not found')}
        description={t(
          'This run does not exist, or it may have been removed. Check the history on Home.',
        )}
        action={
          <Link to="/" className={buttonVariants()}>
            <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Back to Home')}
          </Link>
        }
      />
    );
  }

  if (!detail) {
    return (
      <div className="space-y-4">
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load this reconciliation')}</AlertTitle>
          <AlertDescription>
            <p>{error || 'An unexpected error occurred.'}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-3 border-destructive/30 text-destructive hover:bg-destructive/10"
              onClick={() => setRefreshKey((value) => value + 1)}
            >
              <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
        <Link
          to="/"
          className="inline-flex items-center gap-1.5 text-[12px] text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
          {t('Back to Home')}
        </Link>
      </div>
    );
  }

  const needsReview = detail.summary.review_required > 0;

  return (
    <div className="space-y-7">
      <div>
        <Link
          to="/"
          className="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
          {t('Home')}
        </Link>

        <div className="mt-4 flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
          <div className="min-w-0">
            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
              <h1 className="text-[26px] font-semibold leading-tight tracking-tight">
                {t('Reconciliation')}
              </h1>
              <span className="font-mono text-[11px] text-muted-foreground">
                {detail.id.slice(0, 8)}
              </span>
            </div>
            <p className="mt-1.5 text-[13px] text-muted-foreground">
              {detail.period_label ? `${detail.period_label} · ` : ''}
              {t(
                '{date} · Window {days} days · Tolerance {tolerance} · {invoices} invoices · {payments} payments',
                {
                  date: formatDateTime(detail.created_at),
                  days: detail.config.date_window_days,
                  tolerance: detail.config.amount_tolerance,
                  invoices: detail.summary.invoices_total,
                  payments: detail.summary.payments_total,
                },
              )}
            </p>
            <p className="mt-2 flex items-center gap-1.5 text-[12px]">
              <span
                aria-hidden="true"
                className={needsReview ? 'h-1.5 w-1.5 rounded-full bg-warning' : 'h-1.5 w-1.5 rounded-full bg-success'}
              />
              <span className={needsReview ? 'font-medium text-warning' : 'text-muted-foreground'}>
                {needsReview
                  ? t('{count} findings need review', { count: detail.summary.review_required })
                  : t('No findings need review')}
              </span>
            </p>
          </div>

          <div className="flex flex-col items-end gap-2">
            <div className="flex flex-wrap justify-end gap-2">
              <Link
                to={`/exceptions?q=${encodeURIComponent(detail.period_label ?? detail.id.slice(0, 8))}`}
                className={buttonVariants({ variant: 'outline' })}
              >
                <ShieldAlert aria-hidden="true" className="h-3.5 w-3.5" />
                {t('Exceptions')}
              </Link>
              <Link
                to={`/reports?run=${detail.id}`}
                className={buttonVariants({ variant: 'outline' })}
              >
                <FileText aria-hidden="true" className="h-3.5 w-3.5" />
                {t('Reports')}
              </Link>
              <Button variant="outline" onClick={() => void handleExport()} disabled={exporting}>
                {exporting ? (
                  <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Download aria-hidden="true" className="h-3.5 w-3.5" />
                )}
                {t('Export CSV')}
              </Button>
            </div>
            {downloadError ? (
              <p className="text-[12px] text-destructive">{downloadError}</p>
            ) : null}
          </div>
        </div>
      </div>

      <SummaryCards summary={detail.summary} />

      <ResultsTable results={detail.results} />
    </div>
  );
}
