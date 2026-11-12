import { useEffect, useState } from 'react';
import { ArrowLeft, ArrowUpRight, FileQuestion, RefreshCw } from 'lucide-react';
import { Link, useParams } from 'react-router-dom';
import { EmptyState } from '@/components/EmptyState';
import { StatusBadge } from '@/components/StatusBadge';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { ApiClientError, getRecordDetail } from '@/lib/api';
import { formatDate, formatDateTime, formatMoney } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import type { RecordDetailResponse } from '@/types';

function Field({ label, value }: { label: string; value: string | null | undefined }) {
  const { t } = useLanguage();
  return (
    <div>
      <dt className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
        {t(label)}
      </dt>
      <dd className="mt-1 text-[12px] text-foreground">{value || '—'}</dd>
    </div>
  );
}

export function RecordDetailPage() {
  const { t } = useLanguage();
  const { recordType, id } = useParams<{ recordType: string; id: string }>();
  const [detail, setDetail] = useState<RecordDetailResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notFound, setNotFound] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);

  const kind = recordType === 'payment' ? 'payment' : 'invoice';

  useEffect(() => {
    if (!id || (recordType !== 'invoice' && recordType !== 'payment')) {
      setLoading(false);
      setNotFound(true);
      return;
    }
    let active = true;
    setLoading(true);
    setError('');
    setNotFound(false);
    getRecordDetail(kind, id)
      .then((next) => {
        if (active) setDetail(next);
      })
      .catch((reason: unknown) => {
        if (!active) return;
        if (reason instanceof ApiClientError && reason.status === 404) {
          setNotFound(true);
          return;
        }
        setError(reason instanceof Error ? reason.message : t('The record could not be loaded.'));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [id, kind, recordType, refreshKey]);

  if (notFound) {
    return (
      <EmptyState
        icon={FileQuestion}
        title={t('Record not found')}
        description={t('This invoice or payment could not be found. It may belong to a deleted import.')}
        action={
          <Link to="/search" className={buttonVariants()}>
            <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Back to search')}
          </Link>
        }
      />
    );
  }

  if (loading) {
    return (
      <div className="space-y-5">
        <Skeleton className="h-3 w-24" />
        <Skeleton className="h-8 w-64" />
        <Skeleton className="h-72 w-full" />
      </div>
    );
  }

  if (!detail) {
    return (
      <Alert variant="destructive">
        <AlertTitle>{t('Could not load this record')}</AlertTitle>
        <AlertDescription>
          <p>{error || 'An unexpected error occurred.'}</p>
          <Button variant="outline" size="sm" className="mt-3" onClick={() => setRefreshKey((v) => v + 1)}>
            <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Try again')}
          </Button>
        </AlertDescription>
      </Alert>
    );
  }

  const invoice = detail.invoice;
  const payment = detail.payment;
  const reference = invoice?.invoice_number ?? payment?.payment_reference ?? t('Record');

  return (
    <div className="space-y-6">
      <div>
        <Link
          to="/search"
          className="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
          {t('Search')}
        </Link>
        <div className="mt-4 flex flex-wrap items-baseline gap-3">
          <h1 className="text-[26px] font-semibold tracking-tight">{reference}</h1>
          <span className="rounded-full border border-border bg-secondary px-2 py-0.5 text-[11px] font-medium text-muted-foreground">
            {kind === 'invoice' ? t('Invoice') : t('Payment')}
          </span>
        </div>
        <p className="mt-1.5 text-[13px] text-muted-foreground">
          {invoice?.supplier_name ?? payment?.supplier_name ?? t('Unknown supplier')}
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>{t('Record details')}</CardTitle>
          <CardDescription>{t('Imported transaction data.')}</CardDescription>
        </CardHeader>
        <CardContent>
          {invoice ? (
            <dl className="grid gap-x-6 gap-y-4 sm:grid-cols-2 lg:grid-cols-4">
              <Field label="Invoice number" value={invoice.invoice_number} />
              <Field label="Supplier" value={invoice.supplier_name} />
              <Field label="Invoice date" value={formatDate(invoice.invoice_date)} />
              <Field label="Due date" value={invoice.due_date ? formatDate(invoice.due_date) : null} />
              <Field label="Amount" value={formatMoney(invoice.amount, invoice.currency)} />
              <Field label="Currency" value={invoice.currency} />
              <Field label="Purchase order" value={invoice.purchase_order} />
              <Field label={t('CSV row')} value={String(invoice.source_row)} />
            </dl>
          ) : payment ? (
            <dl className="grid gap-x-6 gap-y-4 sm:grid-cols-2 lg:grid-cols-4">
              <Field label="Payment reference" value={payment.payment_reference} />
              <Field label="Supplier" value={payment.supplier_name} />
              <Field label="Payment date" value={formatDate(payment.payment_date)} />
              <Field label="Invoice reference" value={payment.invoice_reference} />
              <Field label="Amount" value={formatMoney(payment.amount, payment.currency)} />
              <Field label="Currency" value={payment.currency} />
              <Field label={t('CSV row')} value={String(payment.source_row)} />
            </dl>
          ) : null}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>{t('Related reconciliation results')}</CardTitle>
          <CardDescription>
            {t('Every run that included this {kind}.', { kind: kind === 'invoice' ? t('invoice') : t('payment') })}
          </CardDescription>
        </CardHeader>
        <CardContent>
          {detail.related_results.length === 0 ? (
            <p className="rounded-md border border-dashed border-border px-4 py-8 text-center text-[12px] text-muted-foreground">
              {t('No reconciliation has used this record yet.')}
            </p>
          ) : (
            <div className="divide-y divide-border">
              {detail.related_results.map((entry) => (
                <div
                  key={`${entry.reconciliation_id}-${entry.status}`}
                  className="flex flex-col gap-2 py-3 sm:flex-row sm:items-center sm:justify-between"
                >
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <StatusBadge status={entry.status} />
                      {entry.review_required ? (
                        <span className="text-[10px] font-medium uppercase tracking-[0.08em] text-warning">
                          {t('Review required')}
                        </span>
                      ) : null}
                    </div>
                    <p className="mt-1 max-w-2xl text-[11px] leading-relaxed text-muted-foreground">
                      {entry.explanation}
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-3">
                    <span className="text-[11px] text-muted-foreground">
                      {formatDateTime(entry.created_at)}
                    </span>
                    <Link
                      to={`/reconciliations/${entry.reconciliation_id}`}
                      className="inline-flex items-center gap-1 text-[11px] font-medium text-primary hover:underline"
                    >
                      {t('Open run')}
                      <ArrowUpRight aria-hidden="true" className="h-3 w-3" />
                    </Link>
                  </div>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
