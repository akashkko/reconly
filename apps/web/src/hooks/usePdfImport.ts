import { useCallback, useRef, useState } from 'react';
import type {
  ImportBatch,
  ImportKind,
  PdfEditableField,
  PdfPreviewResponse,
  PdfReviewRow,
} from '@/types';
import { ApiClientError, confirmPdfImport, previewPdfImport } from '@/lib/api';

export type PdfUploadStatus =
  | 'idle'
  | 'previewing'
  | 'ready'
  | 'confirming'
  | 'confirmed'
  | 'error';

export interface PdfUploadState {
  status: PdfUploadStatus;
  preview: PdfPreviewResponse | null;
  rows: PdfReviewRow[];
  error: string;
  batch: ImportBatch | null;
  duplicate: boolean;
}

function emptyState(): PdfUploadState {
  return {
    status: 'idle',
    preview: null,
    rows: [],
    error: '',
    batch: null,
    duplicate: false,
  };
}

function toReviewRow(
  row: PdfPreviewResponse['rows'][number],
): PdfReviewRow {
  return {
    row_index: row.row_index,
    source_page: row.source_page,
    confidence: row.confidence,
    field_confidence: { ...row.field_confidence },
    warnings: [...row.warnings],
    invoice_number: row.invoice_number ?? '',
    supplier_name: row.supplier_name ?? '',
    invoice_date: row.invoice_date ?? '',
    due_date: row.due_date ?? '',
    amount: row.amount ?? '',
    currency: row.currency ?? '',
    purchase_order: row.purchase_order ?? '',
    payment_reference: row.payment_reference ?? '',
    payment_date: row.payment_date ?? '',
    invoice_reference: row.invoice_reference ?? '',
  };
}

export function usePdfImport(kind: ImportKind) {
  const [file, setFile] = useState<File | null>(null);
  const [upload, setUpload] = useState<PdfUploadState>(emptyState);
  const requestToken = useRef(0);

  const selectFile = useCallback(
    async (nextFile: File | null) => {
      const token = requestToken.current + 1;
      requestToken.current = token;
      setFile(nextFile);
      setUpload(emptyState());
      if (!nextFile) {
        return;
      }
      setUpload({ ...emptyState(), status: 'previewing' });
      try {
        const preview = await previewPdfImport(kind, nextFile);
        if (requestToken.current !== token) {
          return;
        }
        setUpload({
          status: 'ready',
          preview,
          rows: preview.rows.map(toReviewRow),
          error: '',
          batch: null,
          duplicate: preview.duplicate,
        });
      } catch (reason) {
        if (requestToken.current !== token) {
          return;
        }
        setUpload({
          ...emptyState(),
          status: 'error',
          error:
            reason instanceof Error
              ? reason.message
              : 'The PDF could not be previewed.',
        });
      }
    },
    [kind],
  );

  const updateRow = useCallback(
    (index: number, field: PdfEditableField, value: string) => {
      setUpload((previous) => {
        const rows = previous.rows.map((row, rowIndex) => {
          if (rowIndex !== index) {
            return row;
          }
          return {
            ...row,
            [field]: value,
            field_confidence: {
              ...row.field_confidence,
              [field]: 'high' as const,
            },
            warnings: row.warnings.filter(
              (warning) => warning !== `missing_${field}`,
            ),
          };
        });
        return { ...previous, rows, status: 'ready', error: '' };
      });
    },
    [],
  );

  const removeRow = useCallback((index: number) => {
    setUpload((previous) => ({
      ...previous,
      rows: previous.rows.filter((_, rowIndex) => rowIndex !== index),
      status: 'ready',
      error: '',
    }));
  }, []);

  const confirm = useCallback(
    async (forceDuplicate = false) => {
      if (!file || !upload.preview) {
        return;
      }
      const token = requestToken.current + 1;
      requestToken.current = token;
      setUpload((previous) => ({ ...previous, status: 'confirming', error: '' }));
      try {
        const batch = await confirmPdfImport(
          kind,
          file,
          upload.rows,
          upload.preview.extraction_method,
          forceDuplicate || upload.duplicate || upload.preview.duplicate,
        );
        if (requestToken.current !== token) {
          return;
        }
        setUpload((previous) => ({
          ...previous,
          status: 'confirmed',
          batch,
          error: '',
        }));
      } catch (reason) {
        if (requestToken.current !== token) {
          return;
        }
        setUpload((previous) => ({
          ...previous,
          status: 'error',
          error:
            reason instanceof Error ? reason.message : 'The PDF import failed.',
          duplicate:
            previous.duplicate ||
            (reason instanceof ApiClientError && reason.code === 'duplicate_import'),
        }));
      }
    },
    [file, kind, upload.preview, upload.rows],
  );

  const reset = useCallback(() => {
    requestToken.current += 1;
    setFile(null);
    setUpload(emptyState());
  }, []);

  return {
    kind,
    file,
    upload,
    selectFile,
    updateRow,
    removeRow,
    confirm,
    reset,
  };
}
