import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { previewPdfImport } from '@/lib/api';
import { LanguageProvider } from '@/lib/i18n';
import type { PdfPreviewResponse } from '@/types';
import { NewReconciliationPage } from './NewReconciliationPage';

vi.mock('@/lib/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/api')>();
  return { ...actual, previewPdfImport: vi.fn() };
});

const pdfPreview: PdfPreviewResponse = {
  kind: 'invoice',
  original_filename: 'invoice.pdf',
  file_hash: 'abc',
  page_count: 1,
  extraction_method: 'text',
  duplicate: false,
  warnings: [],
  rows: [
    {
      row_index: 0,
      source_page: 1,
      confidence: 'high',
      field_confidence: {
        invoice_number: 'high',
        supplier_name: 'high',
        invoice_date: 'high',
        due_date: 'high',
        amount: 'high',
        currency: 'high',
        purchase_order: 'high',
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
      warnings: [],
    },
  ],
};

function renderPage() {
  return render(
    <MemoryRouter>
      <LanguageProvider>
        <NewReconciliationPage />
      </LanguageProvider>
    </MemoryRouter>,
  );
}

describe('NewReconciliationPage', () => {
  beforeEach(() => {
    vi.mocked(previewPdfImport).mockReset();
    vi.mocked(previewPdfImport).mockResolvedValue(pdfPreview);
  });

  it('auto-detects a PDF without a source toggle', async () => {
    const user = userEvent.setup();
    const { container } = renderPage();

    expect(screen.queryByRole('group', { name: 'Invoice source' })).not.toBeInTheDocument();
    expect(screen.queryByRole('group', { name: 'Payment source' })).not.toBeInTheDocument();
    expect(screen.getAllByText('CSV or PDF detected automatically')).toHaveLength(2);

    const inputs = container.querySelectorAll('input[type="file"]');
    expect(inputs).toHaveLength(2);
    await user.upload(
      inputs[0] as HTMLInputElement,
      new File(['%PDF-1.7'], 'invoice.pdf', { type: 'application/pdf' }),
    );

    expect(await screen.findByDisplayValue('INV-1')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Remove attached' })).toBeInTheDocument();
    expect(previewPdfImport).toHaveBeenCalledWith('invoice', expect.any(File));
    expect(screen.getByRole('button', { name: 'Import all' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Import all duplicates' })).toBeInTheDocument();

    const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false);
    const link = document.createElement('a');
    link.href = '/history';
    link.textContent = 'History';
    document.body.appendChild(link);
    fireEvent.click(link);
    expect(confirm).toHaveBeenCalled();
    link.remove();
    confirm.mockRestore();
  });
});
