import { useEffect, useMemo, useState } from 'react';
import {
  ArrowLeft,
  ArrowUpRight,
  CheckCircle2,
  ClipboardList,
  FileText,
  Loader2,
  MessageSquare,
  RefreshCw,
  Send,
} from 'lucide-react';
import { Link, useParams } from 'react-router-dom';
import { CriteriaChips } from '@/components/CriteriaChips';
import { EmptyState } from '@/components/EmptyState';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { Textarea } from '@/components/ui/textarea';
import { ApiClientError, addExceptionNote, getException, updateExceptionStatus } from '@/lib/api';
import { formatDate, formatDateTime, formatMoney } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { ExceptionStatusBadge } from '@/pages/ExceptionsPage';
import { NotFoundPage } from '@/pages/NotFoundPage';
import type { ExceptionDetail, ExceptionStatus } from '@/types';

const TRANSITIONS: Record<ExceptionStatus, ExceptionStatus[]> = {
  open: ['under_investigation', 'escalated', 'resolved'],
  under_investigation: ['open', 'escalated', 'resolved'],
  escalated: ['under_investigation', 'resolved'],
  resolved: ['open'],
};

const STATUS_LABELS: Record<ExceptionStatus, string> = {
  open: 'Open',
  under_investigation: 'Under investigation',
  escalated: 'Escalated',
  resolved: 'Resolved',
};

function DetailSkeleton() {
  return (
    <div className="space-y-6">
      <Skeleton className="h-3 w-24" />
      <Skeleton className="h-8 w-64" />
      <div className="grid gap-4 lg:grid-cols-3">
        <Skeleton className="h-40 lg:col-span-2" />
        <Skeleton className="h-40" />
      </div>
      <Skeleton className="h-64 w-full" />
    </div>
  );
}

function Field({ label, value }: { label: string; value: string | null | undefined }) {
  return (
    <div>
      <dt className="text-[10px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
        {label}
      </dt>
      <dd className="mt-1 text-[12px] text-foreground">{value || '—'}</dd>
    </div>
  );
}

export function ExceptionDetailPage() {
  const { t } = useLanguage();
  const { id } = useParams<{ id: string }>();
  const [detail, setDetail] = useState<ExceptionDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [notFound, setNotFound] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  const [note, setNote] = useState('');
  const [noteBusy, setNoteBusy] = useState(false);
  const [noteError, setNoteError] = useState('');
  const [targetStatus, setTargetStatus] = useState<ExceptionStatus | ''>('');
  const [statusNote, setStatusNote] = useState('');
  const [resolution, setResolution] = useState('');
  const [statusBusy, setStatusBusy] = useState(false);
  const [statusError, setStatusError] = useState('');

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
    getException(id)
      .then((next) => {
        if (active) {
          setDetail(next);
          setTargetStatus('');
          setStatusNote('');
          setResolution(next.resolution ?? '');
        }
      })
      .catch((reason: unknown) => {
        if (!active) return;
        if (reason instanceof ApiClientError && reason.status === 404) {
          setNotFound(true);
          return;
        }
        setError(reason instanceof Error ? reason.message : t('The exception could not be loaded.'));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [id, refreshKey]);

  const displayStatus = (value: string | null) =>
    value
      ? t(
          { open: 'Open', under_investigation: 'Under investigation', escalated: 'Escalated', resolved: 'Resolved' }[value] ??
            value,
        )
      : null;

  const availableTransitions = useMemo(
    () => (detail ? TRANSITIONS[detail.status] : []),
    [detail],
  );

  if (!id) return <NotFoundPage />;
  if (loading) return <DetailSkeleton />;
  if (notFound) {
    return (
      <EmptyState
        icon={ClipboardList}
        title={t('Exception not found')}
        description={t('This exception does not exist, or the reconciliation it belongs to has been removed.')}
        action={
          <Link to="/exceptions" className={buttonVariants()}>
            <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
            {t('Back to inbox')}
          </Link>
        }
      />
    );
  }
  if (!detail) {
    return (
      <div className="space-y-4">
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load this exception')}</AlertTitle>
          <AlertDescription>
            <p>{error || 'An unexpected error occurred.'}</p>
            <Button variant="outline" size="sm" className="mt-3" onClick={() => setRefreshKey((v) => v + 1)}>
              <RefreshCw aria-hidden="true" className="h-3.5 w-3.5" />
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
        <Link to="/exceptions" className="text-[12px] text-muted-foreground hover:text-foreground">
          {t('Back to exception inbox')}
        </Link>
      </div>
    );
  }

  const amount = detail.invoice?.amount ?? detail.payment?.amount ?? null;
  const reference = detail.invoice?.invoice_number ?? detail.payment?.payment_reference ?? detail.reference;

  async function handleNote() {
    if (!id || !note.trim()) return;
    setNoteBusy(true);
    setNoteError('');
    try {
      await addExceptionNote(id, note.trim());
      setNote('');
      setRefreshKey((v) => v + 1);
    } catch (reason) {
      setNoteError(reason instanceof Error ? reason.message : t('The note could not be added.'));
    } finally {
      setNoteBusy(false);
    }
  }

  async function handleStatus() {
    if (!id || !targetStatus) return;
    if (targetStatus === 'resolved' && !statusNote.trim() && !resolution.trim()) {
      setStatusError(t('Add a note or resolution before marking this exception resolved.'));
      return;
    }
    setStatusBusy(true);
    setStatusError('');
    try {
      const next = await updateExceptionStatus(id, {
        status: targetStatus,
        note: statusNote.trim() || undefined,
        resolution: resolution.trim() || undefined,
      });
      setDetail(next);
      setTargetStatus('');
      setStatusNote('');
      setStatusError('');
    } catch (reason) {
      setStatusError(reason instanceof Error ? reason.message : t('The status could not be updated.'));
    } finally {
      setStatusBusy(false);
    }
  }

  return (
    <div className="space-y-7">
      <div>
        <Link
          to="/exceptions"
          className="inline-flex items-center gap-1.5 text-[12px] font-medium text-muted-foreground transition-colors hover:text-foreground"
        >
          <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
          {t('Exception inbox')}
        </Link>

        <div className="mt-4 flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-3">
              <h1 className="font-mono text-[24px] font-semibold tracking-tight">{detail.reference}</h1>
              <ExceptionStatusBadge status={detail.status} />
            </div>
            <p className="mt-2 text-[13px] text-muted-foreground">
              {detail.period_label ? `Period ${detail.period_label} · ` : ''}
              {detail.source_files.length > 0 ? detail.source_files.join(' + ') : 'Source files unavailable'}
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Link
              to={`/reconciliations/${detail.reconciliation_id}`}
              className={buttonVariants({ variant: 'outline' })}
            >
              {t('View reconciliation')}
              <ArrowUpRight aria-hidden="true" className="h-3.5 w-3.5" />
            </Link>
            <Link
              to={`/reports?run=${detail.reconciliation_id}&type=exceptions&currency=${detail.currency}`}
              className={buttonVariants({ variant: 'outline' })}
            >
              <FileText aria-hidden="true" className="h-3.5 w-3.5" />
              {t('Exception report')}
            </Link>
          </div>
        </div>
      </div>

      <div className="grid gap-4 lg:grid-cols-[minmax(0,1.6fr)_minmax(280px,1fr)]">
        <Card>
          <CardHeader>
            <CardTitle>{t('Finding')}</CardTitle>
            <CardDescription>
              Deterministic explanation recorded by the reconciliation engine.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-5">
            <p className="text-[13px] leading-relaxed text-foreground">{detail.explanation}</p>
            <CriteriaChips criteria={detail.criteria} />
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>{t('Transaction')}</CardTitle>
            <CardDescription>{t('Currency-isolated details for this finding.')}</CardDescription>
          </CardHeader>
          <CardContent>
            <dl className="grid grid-cols-2 gap-x-4 gap-y-4">
              <Field label={t('Reference')} value={reference} />
              <Field
                label="Amount"
                value={amount ? formatMoney(amount, detail.currency) : null}
              />
              <Field
                label="Supplier"
                value={detail.invoice?.supplier_name ?? detail.payment?.supplier_name}
              />
              <Field label={t('Currency')} value={detail.currency} />
              <Field
                label="Transaction date"
                value={
                  detail.invoice?.invoice_date
                    ? formatDate(detail.invoice.invoice_date)
                    : detail.payment?.payment_date
                      ? formatDate(detail.payment.payment_date)
                      : null
                }
              />
              <Field
                label="Type"
                value={detail.invoice ? 'Invoice' : detail.payment ? 'Payment' : null}
              />
            </dl>
            {detail.resolution ? (
              <div className="mt-5 rounded-md border border-success/20 bg-success/5 p-3">
                <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-success">
                  {t('Resolution')}
                </p>
                <p className="mt-1 text-[12px] leading-relaxed">{detail.resolution}</p>
              </div>
            ) : null}
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-5 lg:grid-cols-[minmax(0,1.5fr)_minmax(300px,1fr)]">
        <div className="space-y-5">
          <Card>
            <CardHeader>
              <CardTitle>{t('Investigation notes')}</CardTitle>
              <CardDescription>{t('Add context for the next reviewer.')}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              {detail.notes.length === 0 ? (
                <p className="rounded-md border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                  {t('No notes yet.')}
                </p>
              ) : (
                <div className="space-y-3">
                  {detail.notes.map((entry) => (
                    <div key={entry.id} className="rounded-md border border-border bg-secondary/25 p-3">
                      <div className="flex items-center justify-between gap-3">
                        <span className="inline-flex items-center gap-1.5 text-[11px] font-medium text-foreground">
                          <MessageSquare aria-hidden="true" className="h-3 w-3 text-muted-foreground" />
                          {entry.author || t('Team member')}
                        </span>
                        <span className="text-[10px] text-muted-foreground">
                          {formatDateTime(entry.created_at)}
                        </span>
                      </div>
                      <p className="mt-1.5 whitespace-pre-wrap text-[12px] leading-relaxed">{entry.body}</p>
                    </div>
                  ))}
                </div>
              )}

              <div className="space-y-2 border-t border-border pt-4">
                <Label htmlFor="note" className="text-[12px]">
                  {t('New note')}
                </Label>
                <Textarea
                  id="note"
                  value={note}
                  onChange={(event) => setNote(event.target.value)}
                  placeholder={t('What did you check? What did you find?')}
                  rows={3}
                  maxLength={2000}
                />
                {noteError ? <p className="text-[11px] text-destructive">{noteError}</p> : null}
                <div className="flex justify-end">
                  <Button size="sm" onClick={() => void handleNote()} disabled={noteBusy || !note.trim()}>
                    {noteBusy ? (
                      <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Send aria-hidden="true" className="h-3.5 w-3.5" />
                    )}
                    {t('Add note')}
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>{t('Audit trail')}</CardTitle>
              <CardDescription>{t('Status changes and the notes attached to them.')}</CardDescription>
            </CardHeader>
            <CardContent>
              <ol className="space-y-3">
                {detail.history.map((entry) => (
                  <li key={entry.id} className="relative border-l border-border pb-3 pl-4 last:pb-0">
                    <span
                      aria-hidden="true"
                      className="absolute -left-[3px] top-1 h-1.5 w-1.5 rounded-full bg-primary"
                    />
                    <p className="text-[12px] font-medium">
                      {entry.from_status ? `${displayStatus(entry.from_status)} → ` : ''}
                      {displayStatus(entry.to_status)}
                    </p>
                    <p className="mt-0.5 text-[10px] text-muted-foreground">
                      {formatDateTime(entry.changed_at)}
                      {entry.changed_by ? ` · ${entry.changed_by}` : ''}
                    </p>
                    {entry.note ? (
                      <p className="mt-1 whitespace-pre-wrap text-[11px] leading-relaxed text-muted-foreground">
                        {entry.note}
                      </p>
                    ) : null}
                  </li>
                ))}
              </ol>
            </CardContent>
          </Card>
        </div>

        <Card className="h-fit">
          <CardHeader>
            <CardTitle>{t('Update status')}</CardTitle>
            <CardDescription>{t('Move this finding through the investigation workflow.')}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="flex flex-wrap gap-2">
              {availableTransitions.map((next) => (
                <Button
                  key={next}
                  size="sm"
                  variant={next === 'resolved' ? 'default' : 'outline'}
                  onClick={() => setTargetStatus(next)}
                  disabled={statusBusy}
                >
                  {next === 'resolved' ? (
                    <CheckCircle2 aria-hidden="true" className="h-3.5 w-3.5" />
                  ) : null}
                  {t(STATUS_LABELS[next])}
                </Button>
              ))}
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="status" className="text-[12px]">
                {t('Target status')}
              </Label>
              <Select
                id="status"
                value={targetStatus}
                onChange={(event) => setTargetStatus(event.target.value as ExceptionStatus | '')}
              >
                <option value="">{t('Choose a status')}</option>
                {availableTransitions.map((next) => (
                  <option key={next} value={next}>
                    {t(STATUS_LABELS[next])}
                  </option>
                ))}
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="resolution" className="text-[12px]">
                {t('Resolution')}
              </Label>
              <Textarea
                id="resolution"
                value={resolution}
                onChange={(event) => setResolution(event.target.value)}
                placeholder={t('What resolved this exception?')}
                rows={3}
                maxLength={4000}
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="status-note" className="text-[12px]">
                {t('Status note')}
              </Label>
              <Textarea
                id="status-note"
                value={statusNote}
                onChange={(event) => setStatusNote(event.target.value)}
                placeholder={t('Optional context for this change')}
                rows={2}
                maxLength={2000}
              />
            </div>

            {statusError ? <p className="text-[11px] text-destructive">{statusError}</p> : null}

            <Button
              className="w-full"
              onClick={() => void handleStatus()}
              disabled={statusBusy || !targetStatus}
            >
              {statusBusy ? (
                <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
              ) : null}
              {t('Update status')}
            </Button>

            <div className="rounded-md border border-border bg-secondary/35 p-3 text-[11px] leading-relaxed text-muted-foreground">
              <span className="font-medium text-foreground">Audit note:</span> every status change
              is written to the exception history with its note. Resolving requires a resolution or
              a note.
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
