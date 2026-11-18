import { useId, useState } from 'react';
import { Check, FileSpreadsheet, Loader2, Upload } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import type { UploadState } from '@/hooks/useCsvImport';
import { columnsForKind, type ColumnMappingState } from '@/lib/csv';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { ColumnField, ImportKind } from '@/types';

interface FileMappingCardProps {
  kind: ImportKind;
  title: string;
  description: string;
  file: File | null;
  headers: string[];
  mapping: ColumnMappingState;
  dateFormat: string;
  parseError: string;
  reading: boolean;
  upload: UploadState;
  onFileSelected: (file: File | null) => void;
  onMappingChange: (field: ColumnField, value: string) => void;
  onDateFormatChange: (value: string) => void;
  onUpload: () => void;
  onForceUpload?: () => void;
  hideFilePicker?: boolean;
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function FileMappingCard({
  kind,
  title,
  description,
  file,
  headers,
  mapping,
  dateFormat,
  parseError,
  reading,
  upload,
  onFileSelected,
  onMappingChange,
  onDateFormatChange,
  onUpload,
  onForceUpload,
  hideFilePicker = false,
}: FileMappingCardProps) {
  const { t } = useLanguage();
  const [dragging, setDragging] = useState(false);
  const inputId = useId();
  const baseId = useId();
  const columns = columnsForKind(kind);
  const requiredColumns = columns.filter((column) => column.required);
  const mappedRequired = requiredColumns.filter((column) => Boolean(mapping[column.field])).length;
  const mappingComplete = mappedRequired === requiredColumns.length;
  const uploading = upload.status === 'uploading';
  const uploaded = upload.status === 'uploaded';
  const readyToUpload = Boolean(file) && headers.length > 0 && mappingComplete && !uploaded;

  return (
    <Card className="flex h-full flex-col">
      <CardHeader>
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <CardTitle>{title}</CardTitle>
          {headers.length > 0 ? (
            <span className="text-[11px] text-muted-foreground">
              {t('{mapped} of {total} required mapped', {
                mapped: mappedRequired,
                total: requiredColumns.length,
              })}
            </span>
          ) : null}
        </div>
        <CardDescription>{description}</CardDescription>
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
                onFileSelected(dropped);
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
            accept=".csv,text/csv"
            className="sr-only"
            onChange={(event) => {
              const selected = event.target.files?.[0] ?? null;
              onFileSelected(selected);
              event.target.value = '';
            }}
          />

          <div className="flex items-start gap-3">
            <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-card text-muted-foreground">
              <FileSpreadsheet aria-hidden="true" className="h-4 w-4" />
            </span>
            <div className="min-w-0 flex-1">
              {file ? (
                <>
                  <p className="truncate text-[13px] font-medium">{file.name}</p>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    {formatFileSize(file.size)}
                    {reading
                      ? ` ${t('reading headers…')}`
                      : headers.length > 0
                        ? ` ${t('headers detected')}`
                        : ''}
                  </p>
                </>
              ) : (
                <>
                  <p className="text-[13px] font-medium">{t('Choose a CSV export')}</p>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    {t('Drag and drop a .csv file, or browse. Maximum 10 MB.')}
                  </p>
                </>
              )}
              <div className="mt-3 flex flex-wrap gap-2">
                <label
                  htmlFor={inputId}
                  className="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-card px-2.5 py-1.5 text-[12px] font-medium transition-colors hover:bg-secondary"
                >
                  <Upload aria-hidden="true" className="h-3.5 w-3.5" />
                  {file ? t('Replace file') : t('Browse files')}
                </label>
                {file ? (
                  <Button
                    size="sm"
                    variant="outline"
                    className="border-destructive/30 bg-card text-destructive hover:bg-destructive/10 hover:text-destructive"
                    onClick={() => onFileSelected(null)}
                  >
                    {t('Remove attached')}
                  </Button>
                ) : null}
              </div>
            </div>
          </div>
        </div>
        ) : null}

        {parseError ? (
          <p className="rounded-md border border-destructive/20 bg-destructive/5 p-3 text-[12px] text-destructive">
            {parseError}
          </p>
        ) : null}

        {headers.length > 0 ? (
          <div className="space-y-4">
            <div className="flex items-baseline justify-between gap-3">
              <h4 className="text-[12px] font-semibold text-foreground">{t('Column mapping')}</h4>
              <p className="text-[10px] text-muted-foreground">{t('* required')}</p>
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              {columns.map((column) => {
                const selectId = `${baseId}-${column.field}`;
                return (
                  <div key={column.field} className="space-y-1.5">
                    <Label htmlFor={selectId} className="text-[11px] text-muted-foreground">
                      {column.label}
                      {column.required ? <span className="ml-0.5 text-destructive">*</span> : null}
                    </Label>
                    <Select
                      id={selectId}
                      value={mapping[column.field] ?? ''}
                      onChange={(event) => onMappingChange(column.field, event.target.value)}
                    >
                      <option value="">{t('Not mapped')}</option>
                      {headers.map((header) => (
                        <option key={header} value={header}>
                          {header}
                        </option>
                      ))}
                    </Select>
                  </div>
                );
              })}
            </div>

            <p className="text-[11px] leading-relaxed text-muted-foreground">
              {kind === 'payment'
                ? t(
                    'Invoice reference is the primary matching key. Payments without one are never auto-approved.',
                  )
                : t(
                    'Currency must be a three-letter ISO code. Amounts must use at most two decimal places.',
                  )}
            </p>

            <details className="group">
              <summary className="cursor-pointer list-none text-[11px] font-medium text-muted-foreground transition-colors hover:text-foreground">
                {t('Date format (optional)')}
                <span className="ml-1 text-muted-foreground group-open:hidden">+</span>
                <span className="ml-1 hidden text-muted-foreground group-open:inline">−</span>
              </summary>
              <div className="mt-2 space-y-1.5">
                <Label htmlFor={`${baseId}-date-format`} className="sr-only">
                  Date format
                </Label>
                <Input
                  id={`${baseId}-date-format`}
                  value={dateFormat}
                  placeholder="%d/%m/%Y"
                  onChange={(event) => onDateFormatChange(event.target.value)}
                  autoComplete="off"
                />
                <p className="text-[10px] text-muted-foreground">
                  {t('Chrono format. Leave blank for ISO or day-first dates.')}
                </p>
              </div>
            </details>
          </div>
        ) : null}

        <div className="mt-auto space-y-3">
          <Button
            className="w-full"
            variant={readyToUpload ? 'default' : 'outline'}
            onClick={onUpload}
            disabled={!readyToUpload || reading || uploading}
          >
            {uploading ? (
              <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" />
            ) : uploaded ? (
              <Check aria-hidden="true" className="h-3.5 w-3.5" />
            ) : (
              <Upload aria-hidden="true" className="h-3.5 w-3.5" />
            )}
            {uploading
              ? t('Uploading…')
              : uploaded
                ? t('Upload complete')
                : t('Upload {kind} CSV', {
                    kind: kind === 'invoice' ? t('invoice') : t('payment'),
                  })}
          </Button>

          {uploaded && upload.batch ? (
            <div className="flex items-start gap-2 border-t border-border pt-3">
              <Check aria-hidden="true" className="mt-0.5 h-3.5 w-3.5 shrink-0 text-success" />
              <p className="text-[11px] leading-relaxed text-muted-foreground">
                <span className="font-medium text-foreground">
                  {t('{count} rows imported', { count: upload.batch.row_count })}
                </span>{' '}
                {t('from {filename}', { filename: upload.batch.original_filename })}
              </p>
            </div>
          ) : null}

          {upload.status === 'error' ? (
            <div className="rounded-md border border-destructive/20 bg-destructive/5 p-3 text-[11px] text-destructive">
              <p>{upload.error}</p>
              {upload.errors.length > 0 ? (
                <ul className="mt-2 space-y-1">
                  {upload.errors.map((error, index) => (
                    <li key={`${error.row ?? 'row'}-${error.field ?? 'field'}-${index}`}>
                      {error.row !== undefined
                        ? t('Row {row}', { row: error.row })
                        : t('CSV')}
                      {error.field ? ` · ${error.field}` : ''}: {error.message}
                    </li>
                  ))}
                </ul>
              ) : null}
              {upload.duplicate && onForceUpload ? (
                <Button
                  size="sm"
                  variant="outline"
                  className="mt-2 border-destructive/30 bg-card text-destructive hover:bg-destructive/10"
                  onClick={onForceUpload}
                >
                  {t('Import anyway')}
                </Button>
              ) : null}
            </div>
          ) : null}
        </div>
      </CardContent>
    </Card>
  );
}
