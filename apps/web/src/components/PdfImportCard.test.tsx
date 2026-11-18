import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { LanguageProvider } from '@/lib/i18n';
import { PdfImportCard } from './PdfImportCard';
import { confirmPdfImport, previewPdfImport } from '@/lib/api';
import type { ImportBatch, PdfPreviewResponse } from '@/types';

vi.mock('@/lib/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/api')>();
  return {
    ...actual,
    previewPdfImport: vi.fn(),
    confirmPdfImport: vi.fn(),
  };
});

const preview: PdfPreviewResponse = {
  kind: 'invoice',
  original_filename: 'invoice.pdf',
  file_hash: 'abc',
  page_count: 2,
  extraction_method: 'text',
  duplicate: false,
  warnings: [],
  rows: [
    {
      row_index: 0,
      source_page: 2,
      confidence: 'medium',
      field_confidence: {
        invoice_number: 'high',
        supplier_name: 'medium',
        invoice_date: 'high',
        due_date: 'low',
        amount: 'high',
        currency: 'high',
        purchase_order: 'low',
      },
      invoice_number: 'INV-1',
      supplier_name: 'Acme Sdn Bhd',
      invoice_date: '2026-01-15',
      due_date: null,
      amount: '100.00',
      currency: 'MYR',
      purchase_order: null,
      payment_reference: null,
      payment_date: null,
      invoice_reference: null,
      warnings: ['currency_inferred'],
    },
  ],
};

const batch: ImportBatch = {
  id: '0192f000-0000-0000-0000-000000000001',
  kind: 'invoice',
  original_filename: 'invoice.pdf',
  row_count: 1,
  successful_rows: 1,
  failed_rows: 0,
  status: 'completed',
  source_format: 'pdf',
  extraction_method: 'text',
  source_page_count: 2,
  created_at: '2026-11-18T10:00:00Z',
};

function renderCard(onImported?: (batch: ImportBatch) => void) {
  return render(
    <MemoryRouter>
      <LanguageProvider>
        <PdfImportCard kind="invoice" onImported={onImported} />
      </LanguageProvider>
    </MemoryRouter>,
  );
}

describe('PdfImportCard', () => {
  beforeEach(() => {
    vi.mocked(previewPdfImport).mockReset();
    vi.mocked(confirmPdfImport).mockReset();
  });

  it('previews extracted rows and confirms edited values', async () => {
    vi.mocked(previewPdfImport).mockResolvedValue(preview);
    vi.mocked(confirmPdfImport).mockResolvedValue(batch);
    const user = userEvent.setup();
    const onImported = vi.fn();
    const { container } = renderCard(onImported);
    const input = container.querySelector('input[type="file"]');
    expect(input).not.toBeNull();

    await user.upload(
      input as HTMLInputElement,
      new File(['%PDF-1.7'], 'invoice.pdf', { type: 'application/pdf' }),
    );

    expect(await screen.findByDisplayValue('INV-1')).toBeInTheDocument();
    expect(screen.getByDisplayValue('Acme Sdn Bhd')).toHaveAttribute(
      'aria-invalid',
      'true',
    );
    expect(screen.getByDisplayValue('2026-01-15')).toBeInTheDocument();

    const amount = screen.getByDisplayValue('100.00');
    await user.clear(amount);
    await user.type(amount, '125.00');
    await user.click(screen.getByRole('button', { name: 'Confirm import' }));

    await waitFor(() => {
      expect(confirmPdfImport).toHaveBeenCalledTimes(1);
    });
    const call = vi.mocked(confirmPdfImport).mock.calls[0]!;
    expect(call[0]).toBe('invoice');
    expect(call[2][0]!.amount).toBe('125.00');
    expect(call[3]).toBe('text');
    expect(onImported).toHaveBeenCalledWith(batch);
    expect(await screen.findByText('1 rows imported')).toBeInTheDocument();
  });
});
