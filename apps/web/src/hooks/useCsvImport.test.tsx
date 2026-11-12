import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createImport } from '@/lib/api';
import type { ImportBatch } from '@/types';
import { useCsvImport } from './useCsvImport';

vi.mock('@/lib/api', () => ({
  createImport: vi.fn(),
  getValidationErrors: () => [],
}));

const mockedCreateImport = vi.mocked(createImport);

function fakeFile(name: string, text: string): File {
  return {
    name,
    size: text.length,
    text: async () => text,
  } as unknown as File;
}

const CSV =
  'invoice_number,supplier_name,invoice_date,amount,currency\nINV-001,Acme Ltd,2026-01-01,10.00,MYR\n';

describe('useCsvImport', () => {
  beforeEach(() => {
    mockedCreateImport.mockReset();
  });

  it('ignores an upload that resolves after the file has been replaced', async () => {
    let resolveImport: ((value: ImportBatch) => void) | undefined;
    const pending = new Promise<ImportBatch>((resolve) => {
      resolveImport = resolve;
    });
    mockedCreateImport.mockReturnValue(pending as never);

    const { result } = renderHook(() => useCsvImport('invoice'));

    await act(async () => {
      await result.current.selectFile(fakeFile('first.csv', CSV));
    });
    await waitFor(() => expect(result.current.mapping.invoice_number).toBe('invoice_number'));

    act(() => {
      void result.current.uploadImport();
    });
    await waitFor(() => expect(result.current.upload.status).toBe('uploading'));

    await act(async () => {
      await result.current.selectFile(fakeFile('second.csv', CSV));
    });

    await act(async () => {
      resolveImport?.({
        id: 'stale-import',
        kind: 'invoice',
        original_filename: 'first.csv',
        row_count: 1,
        created_at: '2026-01-01T00:00:00Z',
      });
      await pending;
    });

    expect(result.current.upload.status).not.toBe('uploaded');
    expect(result.current.upload.batch).toBeNull();
  });
});
