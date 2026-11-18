import { useEffect, useId, useState } from 'react';
import {
  AlertCircle,
  Check,
  FileText,
  Loader2,
  Trash2,
  Upload,
} from 'lucide-react';
import { Link } from 'react-router-dom';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { usePdfImport } from '@/hooks/usePdfImport';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type {
  ImportBatch,
  ImportKind,
  PdfEditableField,
  PdfReviewRow,
} from '@/types';

type FieldDefinition = {
  key: PdfEditableField;
  label: string;
  required: boolean;
  date?: boolean;
};

const INVOICE_FIELDS: FieldDefinition[] = [
  { key: 'invoice_number', label: 'Invoice number', required: true },
  { key: 'supplier_name', label: 'Supplier name', required: true },
  { key: 'invoice_date', label: 'Invoice date', required: true, date: true },
  { key: 'due_date', label: 'Due date', required: false, date: true },
  { key: 'amount', label: 'Amount', required: true },
  { key: 'currency', label: 'Currency', required: true },
  { key: 'purchase_order', label: 'Purchase order', required: false },
];

const PAYMENT_FIELDS: FieldDefinition[] = [
  { key: 'payment_reference', label: 'Payment reference', required: false },
  { key: 'supplier_name', label: 'Supplier name', required: true },
  { key: 'payment_date', label: 'Payment date', required: true, date: true },
  { key: 'amount', label: 'Amount', required: true },
  { key: 'currency', label: 'Currency', required: true },
  { key: 'invoice_reference', label: 'Invoice reference', required: false },
];

function formatFileSize(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function fieldNeedsReview(
  row: PdfReviewRow,
  field: FieldDefinition,
): boolean {
  const value = row[field.key].trim();
  if (field.required && !value) {
    return true;
  }
  return Boolean(value) && (row.field_confidence[field.key] ?? 'high') !== 'high';
}

function fieldClass(
  row: PdfReviewRow,
  field: FieldDefinition,
): string {
  if (field.required && !row[field.key].trim()) {
    return 'border-destructive/60 bg-destructive/5';
  }
  return fieldNeedsReview(row, field)
    ? 'border-amber-500/60 bg-amber-500/5'
    : '';
}

export function PdfImportCard({
  kind,
  onImported,
  controller,
  hideFilePicker = false,
}: {
  kind: ImportKind;
  onImported?: (batch: ImportBatch) => void;
  controller?: ReturnType<typeof usePdfImport>;
  hideFilePicker?: boolean;
}) {
  const { t } = useLanguage();
  const internalImporter = usePdfImport(kind);
  const importer = controller ?? internalImporter;
  const [dragging, setDragging] = useState(false);
  const inputId = useId();
  const fields = kind === 'invoice' ? INVOICE_FIELDS : PAYMENT_FIELDS;
  const preview = importer.upload.preview;
  const busy =
    importer.upload.status === 'previewing' || importer.upload.status === 'confirming';
  const canConfirm =
    importer.upload.status === 'ready' &&
    importer.upload.rows.length > 0 &&
    !busy;

  useEffect(() => {
    if (importer.upload.batch) {
      onImported?.(importer.upload.batch);
    }
  }, [importer.upload.batch, onImported]);

  return (
    <Card className="flex h-full flex-col">
      <CardHeader>
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <CardTitle>{kind === 'invoice' ? t('Supplier invoices') : t('Payments')}</CardTitle>
          <Badge variant="secondary">PDF</Badge>
        </div>
        <CardDescription>
          {t(
            'Upload a PDF invoice or payment document, review the extracted fields, then confirm the import.',
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-1 flex-col gap-5">
        {!hideFilePicker ? (
          <div
            onDragOver={(event) => {
              event.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={(event) => {
              event.preventDefault();
              setDragging(false);
              const dropped = event.dataTransfer.files[0] ?? null;
              if (dropped) {
                void importer.selectFile(dropped);
              }
            }}
            className={cn(
              'rounded-md border border-dashed p-4 transition-colors focus-within:ring-2 focus-within:ring-ring/20',
              dragging ? 'border-primary bg-accent/60' : 'border-input bg-secondary/30',
            )}
          >
          <input
            id={inputId}
            type="file"
            accept=".pdf,application/pdf"
            className="sr-only"
            onChange={(event) => {
              const selected = event.target.files?.[0] ?? null;
              void importer.selectFile(selected);
              event.target.value = '';
            }}
          />
          <div className="flex items-start gap-3">
            <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-card text-muted-foreground">
              <FileText aria-hidden="true" className="h-4 w-4" />
            </span>
            <div className="min-w-0 flex-1">
              {importer.file ? (
                <>
                  <p className="truncate text-[13px] font-medium">{importer.file.name}</p>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    {formatFileSize(importer.file.size)}
                    {importer.upload.status === 'previewing'
                      ? ` ${t('reading PDF…')}`
                      : preview
                        ? ` ${t('{count} pages', { count: preview.page_count })}`
                        : ''}
                  </p>
                </>
              ) : (
                <>
                  <p className="text-[13px] font-medium">{t('Choose a PDF document')}</p>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    {t('Drag and drop a .pdf file, or browse. Maximum 10 MB and 25 pages.')}
                  </p>
                </>
              )}
              <div className="mt-3 flex flex-wrap gap-2">
                <label
                  htmlFor={inputId}
                  className="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-card px-2.5 py-1.5 text-[12px] font-medium transition-colors hover:bg-secondary"
                >
                  <Upload aria-hidden="true" className="h-3.5 w-3.5" />
                  {importer.file ? t('Replace file') : t('Browse files')}
                </label>
                {importer.file ? (
                  <Button
                    size="sm"
                    variant="outline"
                    className="border-destructive/30 bg-card text-destructive hover:bg-destructive/10 hover:text-destructive"
                    onClick={() => void importer.selectFile(null)}
                  >
                    {t('Remove attached')}
                  </Button>
                ) : null}
              </div>
            </div>
          </div>
        </div>
        ) : null}

        {importer.upload.status === 'previewing' ? (
          <div className="flex items-center gap-2 rounded-md border border-border bg-secondary/20 p-3 text-[12px] text-muted-foreground">
            <Loader2 aria-hidden="true" className="h-4 w-4 animate-spin" />
            {t('Extracting text and preparing the review…')}
          </div>
        ) : null}

        {importer.upload.error ? (
          <Alert variant="destructive">
            <AlertCircle aria-hidden="true" className="h-4 w-4" />
            <AlertDescription>
              <p>{importer.upload.error}</p>
              {importer.upload.duplicate ? (
                <Button
                  size="sm"
                  variant="outline"
                  className="mt-2 border-destructive/30 bg-card text-destructive hover:bg-destructive/10"
                  onClick={() => void importer.confirm(true)}
                >
                  {t('Import duplicate PDF')}
                </Button>
              ) : null}
            </AlertDescription>
          </Alert>
        ) : null}

        {preview ? (
          <>
            <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
              <Badge variant="secondary">
                {preview.extraction_method === 'ocr'
                  ? t('OCR')
                  : preview.extraction_method === 'mixed'
                    ? t('Mixed')
                    : t('Text')}
              </Badge>
              <span>{t('{count} pages', { count: preview.page_count })}</span>
              <span>·</span>
              <span>{t('{count} extracted rows', { count: preview.rows.length })}</span>
            </div>
            {preview.duplicate ? (
              <p className="rounded-md border border-amber-500/30 bg-amber-500/5 p-3 text-[12px] text-amber-800 dark:text-amber-300">
                {t('This PDF has already been imported. Confirm to import it again.')}
              </p>
            ) : null}
            {preview.warnings.filter((warning) => warning !== 'duplicate_import').length > 0 ? (
              <div className="rounded-md border border-border bg-secondary/20 p-3 text-[11px] leading-relaxed text-muted-foreground">
                {preview.warnings
                  .filter((warning) => warning !== 'duplicate_import')
                  .map((warning) => (
                    <p key={warning}>{t(warning)}</p>
                  ))}
              </div>
            ) : null}
            {preview.rows.length === 0 ? (
              <p className="rounded-md border border-dashed border-border p-4 text-center text-[12px] text-muted-foreground">
                {t('No rows were extracted. Choose another PDF or enter the data in a CSV.')}
              </p>
            ) : (
              <div className="overflow-x-auto rounded-lg border border-border">
                <table className="min-w-[900px] w-full text-left text-[11px]">
                  <thead className="bg-secondary/40 text-muted-foreground">
                    <tr>
                      <th className="px-2 py-2 font-medium">{t('Page')}</th>
                      {fields.map((field) => (
                        <th key={field.key} className="px-2 py-2 font-medium">
                          {t(field.label)}
                          {field.required ? <span className="ml-0.5 text-destructive">*</span> : null}
                        </th>
                      ))}
                      <th className="px-2 py-2 font-medium">
                        <span className="sr-only">{t('Remove row')}</span>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {importer.upload.rows.map((row, index) => (
                      <tr key={`${row.row_index}-${index}`} className="border-t border-border">
                        <td className="px-2 py-2 font-mono text-muted-foreground">
                          {row.source_page}
                        </td>
                        {fields.map((field) => (
                          <td key={field.key} className="px-2 py-2">
                            <Label htmlFor={`${inputId}-${index}-${field.key}`} className="sr-only">
                              {t(field.label)}
                            </Label>
                            <Input
                              id={`${inputId}-${index}-${field.key}`}
                              type={field.date ? 'date' : 'text'}
                              value={row[field.key]}
                              aria-invalid={fieldNeedsReview(row, field)}
                              title={
                                fieldNeedsReview(row, field)
                                  ? t('Needs review')
                                  : undefined
                              }
                              onChange={(event) =>
                                importer.updateRow(index, field.key, event.target.value)
                              }
                              className={cn('h-8 min-w-[100px] text-[11px]', fieldClass(row, field))}
                            />
                          </td>
                        ))}
                        <td className="px-2 py-2">
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 px-1.5 text-muted-foreground hover:text-destructive"
                            aria-label={t('Remove row')}
                            onClick={() => importer.removeRow(index)}
                          >
                            <Trash2 aria-hidden="true" className="h-3.5 w-3.5" />
                          </Button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            <div className="mt-auto flex flex-wrap items-center justify-between gap-3 border-t border-border pt-3">
              <p className="text-[10px] leading-relaxed text-muted-foreground">
                {t('Highlighted fields need review before import.')}
              </p>
              <Button
                size="sm"
                onClick={() => void (preview.duplicate ? importer.confirm(true) : importer.confirm())}
                disabled={!canConfirm}
              >
                {importer.upload.status === 'confirming' ? (
                  <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Check aria-hidden="true" className="h-3.5 w-3.5" />
                )}
                {importer.upload.status === 'confirming'
                  ? t('Importing…')
                  : preview.duplicate
                    ? t('Import duplicate PDF')
                    : t('Confirm import')}
              </Button>
            </div>
          </>
        ) : null}

        {importer.upload.status === 'confirmed' && importer.upload.batch ? (
          <div className="flex items-start gap-2 rounded-md border border-success/30 bg-success/5 p-3">
            <Check aria-hidden="true" className="mt-0.5 h-3.5 w-3.5 shrink-0 text-success" />
            <p className="text-[11px] leading-relaxed text-muted-foreground">
              <span className="font-medium text-foreground">
                {t('{count} rows imported', { count: importer.upload.batch.row_count })}
              </span>{' '}
              {t('from {filename}', { filename: importer.upload.batch.original_filename })}{' '}
              {onImported ? null : (
                <Link to="/reconciliations/new" className="font-medium text-primary hover:underline">
                  {t('New reconciliation')}
                </Link>
              )}
            </p>
          </div>
        ) : null}
      </CardContent>
    </Card>
  );
}
