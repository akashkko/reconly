import { useId, useRef, useState } from 'react';
import { FileSpreadsheet, FileText, Upload } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { FileMappingCard } from '@/components/FileMappingCard';
import { PdfImportCard } from '@/components/PdfImportCard';
import { useCsvImport } from '@/hooks/useCsvImport';
import { usePdfImport } from '@/hooks/usePdfImport';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { ImportKind } from '@/types';

interface AutoImportCardProps {
  kind: ImportKind;
  label: string;
  source: 'csv' | 'pdf';
  file: File | null;
  error: string;
  csv: ReturnType<typeof useCsvImport>;
  pdf: ReturnType<typeof usePdfImport>;
  onFileSelected: (file: File | null) => void;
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

export function AutoImportCard({
  kind,
  label,
  source,
  file,
  error,
  csv,
  pdf,
  onFileSelected,
}: AutoImportCardProps) {
  const { t } = useLanguage();
  const inputId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = useState(false);
  const isInvoice = kind === 'invoice';
  const title = isInvoice ? t('Supplier invoices') : t('Payments');
  const browseLabel = isInvoice
    ? t('Browse supplier invoice files')
    : t('Browse payment files');
  const replaceLabel = isInvoice
    ? t('Replace supplier invoice file')
    : t('Replace payment file');

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-3">
        <span className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          {label}
        </span>
        <span className="text-[10px] text-muted-foreground">
          {t('CSV or PDF detected automatically')}
        </span>
      </div>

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
          ref={inputRef}
          id={inputId}
          type="file"
          accept=".csv,.pdf,text/csv,application/pdf"
          className="sr-only"
          tabIndex={-1}
          aria-hidden="true"
          onChange={(event) => {
            const selected = event.target.files?.[0] ?? null;
            onFileSelected(selected);
            event.target.value = '';
          }}
        />
        <div className="flex items-start gap-3">
          <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-card text-muted-foreground">
            {source === 'pdf' ? (
              <FileText aria-hidden="true" className="h-4 w-4" />
            ) : (
              <FileSpreadsheet aria-hidden="true" className="h-4 w-4" />
            )}
          </span>
          <div className="min-w-0 flex-1">
            {file ? (
              <>
                <p className="truncate text-[13px] font-medium">{file.name}</p>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  {formatFileSize(file.size)} · {source === 'pdf' ? t('PDF') : t('CSV')}
                </p>
              </>
            ) : (
              <>
                <p className="text-[13px] font-medium">{title}</p>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  {t('Drag and drop a .csv or .pdf file, or browse. Maximum 10 MB.')}
                </p>
              </>
            )}
            <div className="mt-3 flex flex-wrap gap-2">
              <button
                type="button"
                aria-controls={inputId}
                aria-label={file ? replaceLabel : browseLabel}
                className="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-card px-2.5 py-1.5 text-[12px] font-medium transition-colors hover:bg-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                onClick={() => inputRef.current?.click()}
              >
                <Upload aria-hidden="true" className="h-3.5 w-3.5" />
                {file ? t('Replace file') : t('Browse files')}
              </button>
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

      {error ? (
        <p className="rounded-md border border-destructive/20 bg-destructive/5 p-3 text-[12px] text-destructive">
          {error}
        </p>
      ) : null}

      {file ? (
        source === 'csv' ? (
          <FileMappingCard
            kind={kind}
            title={title}
            description={
              isInvoice
                ? t('Required: invoice number, supplier, invoice date, amount and currency.')
                : t(
                    'Required: supplier, payment date, amount and currency. Invoice reference improves matching.',
                  )
            }
            file={csv.file}
            headers={csv.headers}
            mapping={csv.mapping}
            dateFormat={csv.dateFormat}
            parseError={csv.parseError}
            reading={csv.reading}
            upload={csv.upload}
            hideFilePicker
            onFileSelected={(next) => {
              void csv.selectFile(next);
            }}
            onMappingChange={csv.changeMapping}
            onDateFormatChange={csv.setDateFormat}
            onUpload={() => {
              void csv.uploadImport();
            }}
            onForceUpload={() => {
              void csv.uploadImport(true);
            }}
          />
        ) : (
          <PdfImportCard kind={kind} controller={pdf} hideFilePicker />
        )
      ) : null}
    </div>
  );
}
