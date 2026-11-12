import { useCallback, useRef, useState } from 'react';
import type { ApiErrorDetail, ImportBatch, ImportKind } from '@/types';
import type { ColumnField } from '@/types';
import { createImport, getValidationErrors } from '@/lib/api';
import {
  autoMapColumns,
  buildColumnMapping,
  getMissingRequiredColumns,
  parseCsvHeaders,
  type ColumnMappingState,
} from '@/lib/csv';

export type UploadStatus = 'idle' | 'uploading' | 'uploaded' | 'error';

export interface UploadState {
  status: UploadStatus;
  batch: ImportBatch | null;
  error: string;
  errors: ApiErrorDetail[];
}

function initialUploadState(): UploadState {
  return { status: 'idle', batch: null, error: '', errors: [] };
}

export function useCsvImport(kind: ImportKind) {
  const [file, setFile] = useState<File | null>(null);
  const [headers, setHeaders] = useState<string[]>([]);
  const [mapping, setMapping] = useState<ColumnMappingState>({});
  const [dateFormat, setDateFormatState] = useState('');
  const [parseError, setParseError] = useState('');
  const [reading, setReading] = useState(false);
  const [upload, setUpload] = useState<UploadState>(initialUploadState);
  const readToken = useRef(0);
  const uploadToken = useRef(0);

  const selectFile = useCallback(
    async (nextFile: File | null) => {
      const token = readToken.current + 1;
      readToken.current = token;
      uploadToken.current += 1;

      setFile(nextFile);
      setHeaders([]);
      setMapping({});
      setParseError('');
      setUpload(initialUploadState());

      if (!nextFile) {
        setReading(false);
        return;
      }

      setReading(true);
      try {
        const text = await nextFile.text();
        if (readToken.current !== token) {
          return;
        }
        const parsedHeaders = parseCsvHeaders(text);
        if (parsedHeaders.length === 0) {
          setParseError('No header row was found. Check that this is a CSV file with column names.');
          return;
        }
        setHeaders(parsedHeaders);
        setMapping(autoMapColumns(parsedHeaders, kind));
      } catch {
        if (readToken.current === token) {
          setParseError('This file could not be read. Choose a different CSV file.');
        }
      } finally {
        if (readToken.current === token) {
          setReading(false);
        }
      }
    },
    [kind],
  );

  const changeMapping = useCallback((field: ColumnField, value: string) => {
    uploadToken.current += 1;
    setMapping((previous) => {
      const next = { ...previous };
      if (value) {
        next[field] = value;
      } else {
        delete next[field];
      }
      return next;
    });
    setUpload((previous) => (previous.status === 'idle' ? previous : initialUploadState()));
  }, []);

  const setDateFormat = useCallback((value: string) => {
    uploadToken.current += 1;
    setDateFormatState(value);
    setUpload((previous) => (previous.status === 'idle' ? previous : initialUploadState()));
  }, []);

  const uploadImport = useCallback(async () => {
    if (!file) {
      setUpload({
        status: 'error',
        batch: null,
        error: 'Choose a CSV file before uploading.',
        errors: [],
      });
      return;
    }

    const missing = getMissingRequiredColumns(mapping, kind);
    if (missing.length > 0) {
      setUpload({
        status: 'error',
        batch: null,
        error: `Map the required fields: ${missing.map((column) => column.label).join(', ')}.`,
        errors: [],
      });
      return;
    }

    setUpload({ status: 'uploading', batch: null, error: '', errors: [] });
    const token = uploadToken.current;

    try {
      const batch = await createImport(kind, file, buildColumnMapping(mapping), dateFormat);
      if (uploadToken.current !== token) {
        return;
      }
      setUpload({ status: 'uploaded', batch, error: '', errors: [] });
    } catch (error) {
      if (uploadToken.current !== token) {
        return;
      }
      setUpload({
        status: 'error',
        batch: null,
        error: error instanceof Error ? error.message : 'The upload failed. Try again.',
        errors: getValidationErrors(error),
      });
    }
  }, [dateFormat, file, kind, mapping]);

  return {
    kind,
    file,
    headers,
    mapping,
    dateFormat,
    parseError,
    reading,
    upload,
    selectFile,
    changeMapping,
    setDateFormat,
    uploadImport,
  };
}
