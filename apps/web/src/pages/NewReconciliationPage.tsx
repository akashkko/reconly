import { type FormEvent, useState } from 'react';
import { ArrowLeft, ArrowRight, Check, Loader2, Play } from 'lucide-react';
import { Link, useNavigate } from 'react-router-dom';
import { FileMappingCard } from '@/components/FileMappingCard';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useCsvImport } from '@/hooks/useCsvImport';
import { createReconciliation, getValidationErrors } from '@/lib/api';
import { cn } from '@/lib/utils';
import type { ApiErrorDetail, ImportBatch } from '@/types';

interface RunState {
  running: boolean;
  error: string;
  errors: ApiErrorDetail[];
}

function ImportSummary({ label, batch }: { label: string; batch: ImportBatch | null }) {
  return (
    <div className="flex items-start justify-between gap-4 py-2.5">
      <div className="min-w-0">
        <p className="text-[12px] font-medium text-foreground">{label}</p>
        <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
          {batch ? batch.original_filename : 'Not uploaded'}
        </p>
      </div>
      <span className="shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground">
        {batch ? `${batch.row_count} rows` : '—'}
      </span>
    </div>
  );
}

function ValidationErrors({ errors }: { errors: ApiErrorDetail[] }) {
  if (errors.length === 0) {
    return null;
  }

  return (
    <ul className="mt-2 max-h-48 space-y-1 overflow-y-auto text-[11px]">
      {errors.map((error, index) => (
        <li key={`${error.row ?? 'row'}-${error.field ?? 'field'}-${index}`}>
          {error.row !== undefined ? `Row ${error.row}` : 'CSV'}
          {error.field ? ` · ${error.field}` : ''}: {error.message}
        </li>
      ))}
    </ul>
  );
}

export function NewReconciliationPage() {
  const navigate = useNavigate();
  const invoice = useCsvImport('invoice');
  const payment = useCsvImport('payment');
  const [step, setStep] = useState<1 | 2>(1);
  const [dateWindow, setDateWindow] = useState('7');
  const [amountTolerance, setAmountTolerance] = useState('0.00');
  const [periodLabel, setPeriodLabel] = useState(() => new Date().toISOString().slice(0, 7));
  const [periodStart, setPeriodStart] = useState('');
  const [periodEnd, setPeriodEnd] = useState('');
  const [runState, setRunState] = useState<RunState>({ running: false, error: '', errors: [] });

  const invoiceBatch = invoice.upload.batch;
  const paymentBatch = payment.upload.batch;
  const importsReady = invoiceBatch !== null && paymentBatch !== null;

  async function handleRun(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    if (!invoiceBatch || !paymentBatch) {
      setStep(1);
      setRunState({ running: false, error: 'Upload both CSV imports before running.', errors: [] });
      return;
    }

    const days = Number(dateWindow);
    if (!dateWindow.trim() || !Number.isInteger(days) || days < 0 || days > 365) {
      setRunState({
        running: false,
        error: 'Date window must be a whole number between 0 and 365 days.',
        errors: [],
      });
      return;
    }

    const tolerance = amountTolerance.trim();
    if (!/^\d+(\.\d{1,2})?$/.test(tolerance)) {
      setRunState({
        running: false,
        error: 'Amount tolerance must be zero or a positive number with at most 2 decimal places.',
        errors: [],
      });
      return;
    }

    if (periodStart && periodEnd && periodStart > periodEnd) {
      setRunState({
        running: false,
        error: 'Period start must be earlier than or equal to period end.',
        errors: [],
      });
      return;
    }

    setRunState({ running: true, error: '', errors: [] });

    try {
      const detail = await createReconciliation({
        invoice_import_id: invoiceBatch.id,
        payment_import_id: paymentBatch.id,
        date_window_days: days,
        amount_tolerance: tolerance,
        period_label: periodLabel.trim() || undefined,
        period_start: periodStart || undefined,
        period_end: periodEnd || undefined,
      });
      navigate(`/reconciliations/${detail.id}`);
    } catch (error) {
      setRunState({
        running: false,
        error:
          error instanceof Error ? error.message : 'The reconciliation could not be started.',
        errors: getValidationErrors(error),
      });
    }
  }

  return (
    <div className="space-y-7">
      <div>
        <h1 className="text-[26px] font-semibold leading-tight tracking-tight">
          New reconciliation
        </h1>
        <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
          Bring in an invoice export and a payment export, confirm the columns, then run a
          deterministic match.
        </p>
      </div>

      <ol className="flex items-center gap-3 border-b border-border pb-4">
        <li className="flex items-center gap-2">
          <span
            className={cn(
              'flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold',
              step === 1
                ? 'bg-primary text-primary-foreground'
                : 'bg-secondary text-muted-foreground',
            )}
          >
            {step === 2 ? <Check aria-hidden="true" className="h-3.5 w-3.5" /> : '1'}
          </span>
          <span
            className={cn(
              'text-[13px] font-medium',
              step === 1 ? 'text-foreground' : 'text-muted-foreground',
            )}
          >
            Upload and map
          </span>
        </li>
        <li aria-hidden="true" className="h-px flex-1 bg-border" />
        <li className="flex items-center gap-2">
          <span
            className={cn(
              'flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold',
              step === 2
                ? 'bg-primary text-primary-foreground'
                : 'bg-secondary text-muted-foreground',
            )}
          >
            2
          </span>
          <span
            className={cn(
              'text-[13px] font-medium',
              step === 2 ? 'text-foreground' : 'text-muted-foreground',
            )}
          >
            Configure and run
          </span>
        </li>
      </ol>

      {step === 1 ? (
        <>
          <p className="text-[12px] leading-relaxed text-muted-foreground">
            Both files are validated by the API before you continue. Required columns are mapped
            automatically when header names are recognised.
          </p>

          <div className="grid gap-5 xl:grid-cols-2">
            <FileMappingCard
              kind="invoice"
              title="Supplier invoices"
              description="Required: invoice number, supplier, invoice date, amount and currency."
              file={invoice.file}
              headers={invoice.headers}
              mapping={invoice.mapping}
              dateFormat={invoice.dateFormat}
              parseError={invoice.parseError}
              reading={invoice.reading}
              upload={invoice.upload}
              onFileSelected={(file) => {
                void invoice.selectFile(file);
              }}
              onMappingChange={invoice.changeMapping}
              onDateFormatChange={invoice.setDateFormat}
              onUpload={() => {
                void invoice.uploadImport();
              }}
              onForceUpload={() => {
                void invoice.uploadImport(true);
              }}
            />

            <FileMappingCard
              kind="payment"
              title="Payments"
              description="Required: supplier, payment date, amount and currency. Invoice reference improves matching."
              file={payment.file}
              headers={payment.headers}
              mapping={payment.mapping}
              dateFormat={payment.dateFormat}
              parseError={payment.parseError}
              reading={payment.reading}
              upload={payment.upload}
              onFileSelected={(file) => {
                void payment.selectFile(file);
              }}
              onMappingChange={payment.changeMapping}
              onDateFormatChange={payment.setDateFormat}
              onUpload={() => {
                void payment.uploadImport();
              }}
              onForceUpload={() => {
                void payment.uploadImport(true);
              }}
            />
          </div>

          <div className="flex flex-col gap-3 border-t border-border pt-5 sm:flex-row sm:items-center sm:justify-between">
            <div className="text-[12px]">
              {importsReady ? (
                <span className="inline-flex items-center gap-1.5 text-success">
                  <Check aria-hidden="true" className="h-3.5 w-3.5" />
                  Both imports are ready.
                </span>
              ) : (
                <span className="text-muted-foreground">
                  Upload both imports to continue to the matching settings.
                </span>
              )}
            </div>
            <Button onClick={() => setStep(2)} disabled={!importsReady}>
              Continue
              <ArrowRight aria-hidden="true" className="h-3.5 w-3.5" />
            </Button>
          </div>
        </>
      ) : (
        <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_300px]">
          <Card>
            <CardHeader>
              <CardTitle>Run settings</CardTitle>
              <CardDescription>
                These settings apply to this reconciliation only.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="space-y-5" onSubmit={(event) => void handleRun(event)}>
                <div className="grid gap-4 sm:grid-cols-2">
                  <div className="space-y-1.5">
                    <Label htmlFor="date-window" className="text-[12px]">
                      Date window
                    </Label>
                    <div className="relative">
                      <Input
                        id="date-window"
                        type="number"
                        min={0}
                        max={365}
                        step={1}
                        value={dateWindow}
                        onChange={(event) => setDateWindow(event.target.value)}
                        aria-describedby="date-window-hint"
                        className="pr-12"
                      />
                      <span className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-[11px] text-muted-foreground">
                        days
                      </span>
                    </div>
                    <p id="date-window-hint" className="text-[10px] leading-relaxed text-muted-foreground">
                      Maximum invoice-to-payment difference. Default 7, range 0–365.
                    </p>
                  </div>

                  <div className="space-y-1.5">
                    <Label htmlFor="amount-tolerance" className="text-[12px]">
                      Amount tolerance
                    </Label>
                    <Input
                      id="amount-tolerance"
                      inputMode="decimal"
                      value={amountTolerance}
                      onChange={(event) => setAmountTolerance(event.target.value)}
                      aria-describedby="amount-tolerance-hint"
                      className="font-mono tabular-nums"
                    />
                    <p
                      id="amount-tolerance-hint"
                      className="text-[10px] leading-relaxed text-muted-foreground"
                    >
                      Maximum absolute variance allowed. At most 2 decimal places.
                    </p>
                  </div>
                </div>

                <div className="space-y-4 rounded-md border border-border bg-secondary/30 p-3">
                  <div>
                    <p className="text-[11px] font-medium text-foreground">Period tracking</p>
                    <p className="mt-0.5 text-[10px] leading-relaxed text-muted-foreground">
                      Label the reporting period so this run can be compared with other periods.
                      Defaults to the current month when left blank.
                    </p>
                  </div>
                  <div className="grid gap-3 sm:grid-cols-[160px_minmax(0,1fr)_minmax(0,1fr)]">
                    <div className="space-y-1.5">
                      <Label htmlFor="period-label" className="text-[12px]">
                        Period label
                      </Label>
                      <Input
                        id="period-label"
                        value={periodLabel}
                        onChange={(event) => setPeriodLabel(event.target.value)}
                        placeholder="2026-11"
                        maxLength={40}
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="period-start" className="text-[12px]">
                        Start
                      </Label>
                      <Input
                        id="period-start"
                        type="date"
                        value={periodStart}
                        onChange={(event) => setPeriodStart(event.target.value)}
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="period-end" className="text-[12px]">
                        End
                      </Label>
                      <Input
                        id="period-end"
                        type="date"
                        value={periodEnd}
                        onChange={(event) => setPeriodEnd(event.target.value)}
                      />
                    </div>
                  </div>
                </div>

                <div className="rounded-md border border-border bg-secondary/40 p-3 text-[11px] leading-relaxed text-muted-foreground">
                  Matching is deterministic. Reference, supplier, currency, amount and date are
                  checked explicitly. Ambiguous candidates are never auto-approved.
                </div>

                {runState.error ? (
                  <div className="rounded-md border border-destructive/20 bg-destructive/5 p-3 text-[12px] text-destructive">
                    <p className="font-medium">Reconciliation could not start</p>
                    <p className="mt-1">{runState.error}</p>
                    <ValidationErrors errors={runState.errors} />
                  </div>
                ) : null}

                <div className="flex flex-col-reverse gap-3 border-t border-border pt-5 sm:flex-row sm:items-center sm:justify-between">
                  <Button
                    type="button"
                    variant="ghost"
                    onClick={() => {
                      setRunState({ running: false, error: '', errors: [] });
                      setStep(1);
                    }}
                  >
                    <ArrowLeft aria-hidden="true" className="h-3.5 w-3.5" />
                    Back to uploads
                  </Button>

                  <Button type="submit" disabled={runState.running || !importsReady}>
                    {runState.running ? (
                      <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Play aria-hidden="true" className="h-3.5 w-3.5" />
                    )}
                    {runState.running ? 'Running…' : 'Run reconciliation'}
                  </Button>
                </div>
              </form>
            </CardContent>
          </Card>

          <Card className="h-fit">
            <CardHeader>
              <CardTitle>Run summary</CardTitle>
              <CardDescription>Confirmed imports and matching settings.</CardDescription>
            </CardHeader>
            <CardContent>
              <div className="divide-y divide-border">
                <ImportSummary label="Supplier invoices" batch={invoiceBatch} />
                <ImportSummary label="Payments" batch={paymentBatch} />
              </div>
              <dl className="mt-4 space-y-2 border-t border-border pt-4 text-[12px]">
                <div className="flex items-center justify-between gap-3">
                  <dt className="text-muted-foreground">Date window</dt>
                  <dd className="font-mono tabular-nums">±{dateWindow || '—'} days</dd>
                </div>
                <div className="flex items-center justify-between gap-3">
                  <dt className="text-muted-foreground">Amount tolerance</dt>
                  <dd className="font-mono tabular-nums">{amountTolerance || '�?"'}</dd>
                </div>
                <div className="flex items-center justify-between gap-3">
                  <dt className="text-muted-foreground">Period</dt>
                  <dd className="font-mono text-[11px] tabular-nums">
                    {periodLabel || 'Current month'}
                  </dd>
                </div>
              </dl>
              <p className="mt-4 text-[11px] leading-relaxed text-muted-foreground">
                After the run you can filter findings, inspect criteria evidence and export the audit
                CSV.
              </p>
              <Link
                to="/"
                className="mt-4 inline-flex text-[11px] font-medium text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
              >
                Cancel and return to overview
              </Link>
            </CardContent>
          </Card>
        </div>
      )}
    </div>
  );
}
