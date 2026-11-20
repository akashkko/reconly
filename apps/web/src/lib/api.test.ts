import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  ApiClientError,
  compareReconciliations,
  createImport,
  createReconciliation,
  exportUrl,
  getReconciliation,
  getValidationErrors,
  listExceptions,
  listReconciliations,
  previewPdfImport,
  reportUrl,
  searchRecords,
  setAuthTokenGetter,
} from './api';
import type { ReconciliationDetail, ReconciliationListItem, Summary } from '@/types';

let fetchMock: ReturnType<typeof vi.fn>;

function jsonResponse(payload: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    statusText: '',
    json: async () => payload,
  } as unknown as Response;
}

const summary: Summary = {
  invoices_total: 8,
  payments_total: 8,
  matched: 3,
  amount_discrepancies: 1,
  date_discrepancies: 1,
  supplier_mismatches: 0,
  currency_mismatches: 0,
  duplicate_payments: 1,
  duplicate_invoices: 0,
  missing_payments: 1,
  unmatched_payments: 1,
  ambiguous_matches: 1,
  review_required: 5,
  matched_by_currency: { MYR: '4200.00' },
  variance_by_currency: { MYR: '25.00' },
};

const listItem: ReconciliationListItem = {
  id: '00000000-0000-0000-0000-000000000001',
  created_at: '2026-11-12T10:00:00Z',
  invoice_import_id: '00000000-0000-0000-0000-000000000002',
  payment_import_id: '00000000-0000-0000-0000-000000000003',
  config: { date_window_days: 7, amount_tolerance: '0.00' },
  period_label: '2026-11',
  period_start: '2026-11-01',
  period_end: '2026-11-30',
  overall_status: 'needs_review',
  summary,
};

const detail: ReconciliationDetail = {
  id: listItem.id,
  created_at: listItem.created_at,
  config: listItem.config,
  period_label: '2026-11',
  period_start: '2026-11-01',
  period_end: '2026-11-30',
  summary,
  results: [],
};

beforeEach(() => {
  fetchMock = vi.fn();
  vi.stubGlobal('fetch', fetchMock);
});

afterEach(() => {
  setAuthTokenGetter(null);
  vi.unstubAllGlobals();
});

describe('createImport', () => {
  it('posts multipart form data with kind, file, mapping and date format', async () => {
    fetchMock.mockResolvedValue(
      jsonResponse(
        {
          id: 'import-1',
          kind: 'invoice',
          original_filename: 'invoices.csv',
          row_count: 8,
          created_at: '2026-11-12T10:00:00Z',
        },
        201,
      ),
    );

    const file = new File(['Invoice No,Vendor\n1,Acme'], 'invoices.csv', { type: 'text/csv' });
    const result = await createImport(
      'invoice',
      file,
      { invoice_number: 'Invoice No' },
      '%d/%m/%Y',
    );

    expect(result.row_count).toBe(8);

    const call = fetchMock.mock.calls[0];
    expect(call).toBeDefined();
    if (!call) {
      throw new Error('fetch was not called');
    }

    const [url, init] = call as [string, RequestInit];
    expect(url).toBe('/api/v1/imports');
    expect(init.method).toBe('POST');

    const body = init.body;
    expect(body).toBeInstanceOf(FormData);
    if (!(body instanceof FormData)) {
      throw new Error('Expected FormData body');
    }
    expect(body.get('kind')).toBe('invoice');
    expect(body.get('mapping')).toBe(JSON.stringify({ invoice_number: 'Invoice No' }));
    expect(body.get('date_format')).toBe('%d/%m/%Y');
  });

  it('parses a validation error envelope with row details', async () => {
    const envelope = {
      error: {
        code: 'validation_failed',
        message: 'The CSV contains 1 validation error.',
        details: {
          errors: [{ row: 3, field: 'amount', message: "amount 'abc' is not a valid decimal" }],
        },
      },
    };
    fetchMock.mockResolvedValue(jsonResponse(envelope, 422));

    const file = new File(['a,b'], 'invoices.csv', { type: 'text/csv' });
    const error = await createImport('invoice', file).catch((reason: unknown) => reason);

    expect(error).toBeInstanceOf(ApiClientError);
    if (!(error instanceof ApiClientError)) {
      throw new Error('Expected ApiClientError');
    }

    expect(error.status).toBe(422);
    expect(error.code).toBe('validation_failed');
    expect(error.message).toBe('The CSV contains 1 validation error.');
    expect(getValidationErrors(error)).toEqual([
      { row: 3, field: 'amount', message: "amount 'abc' is not a valid decimal" },
    ]);
  });
});

describe('previewPdfImport', () => {
  it('sends the Clerk bearer token with the multipart request', async () => {
    setAuthTokenGetter(async () => 'clerk-session-token');
    fetchMock.mockResolvedValue(
      jsonResponse({
        kind: 'invoice',
        original_filename: 'invoice.pdf',
        file_hash: 'hash',
        page_count: 1,
        extraction_method: 'text',
        duplicate: false,
        warnings: [],
        rows: [],
      }),
    );

    await previewPdfImport('invoice', new File(['%PDF'], 'invoice.pdf', { type: 'application/pdf' }));

    const call = fetchMock.mock.calls[0];
    expect(call).toBeDefined();
    if (!call) {
      throw new Error('fetch was not called');
    }
    const [url, init] = call as [string, RequestInit];
    expect(url).toBe('/api/v1/imports/pdf/preview');
    expect(init.method).toBe('POST');
    expect(init.body).toBeInstanceOf(FormData);
    expect(init.headers).toEqual({ Authorization: 'Bearer clerk-session-token' });
  });
});

describe('reconciliation endpoints', () => {
  it('lists reconciliations from the items envelope', async () => {
    fetchMock.mockResolvedValue(jsonResponse({ items: [listItem] }));

    const items = await listReconciliations();

    expect(items).toEqual([listItem]);
    expect(fetchMock).toHaveBeenCalledWith('/api/v1/reconciliations?page_size=100', {
      headers: { Accept: 'application/json' },
    });
  });

  it('returns an empty list when items are absent', async () => {
    fetchMock.mockResolvedValue(jsonResponse({}));
    await expect(listReconciliations()).resolves.toEqual([]);
  });

  it('fetches a reconciliation detail by id', async () => {
    fetchMock.mockResolvedValue(jsonResponse(detail));
    const result = await getReconciliation('abc 123');
    expect(result).toEqual(detail);
    expect(fetchMock).toHaveBeenCalledWith('/api/v1/reconciliations/abc%20123', {
      headers: { Accept: 'application/json' },
    });
  });

  it('posts the reconciliation configuration as JSON', async () => {
    fetchMock.mockResolvedValue(jsonResponse(detail, 201));

    await createReconciliation({
      invoice_import_id: 'invoice-import',
      payment_import_id: 'payment-import',
      date_window_days: 7,
      amount_tolerance: '0.00',
    });

    const call = fetchMock.mock.calls[0];
    if (!call) {
      throw new Error('fetch was not called');
    }
    const [url, init] = call as [string, RequestInit];
    expect(url).toBe('/api/v1/reconciliations');
    expect(init.method).toBe('POST');
    expect(init.headers).toMatchObject({ 'Content-Type': 'application/json' });
    expect(JSON.parse(String(init.body))).toEqual({
      invoice_import_id: 'invoice-import',
      payment_import_id: 'payment-import',
      date_window_days: 7,
      amount_tolerance: '0.00',
    });
  });

  it('maps a 404 to an ApiClientError with the contract code', async () => {
    fetchMock.mockResolvedValue(
      jsonResponse(
        { error: { code: 'not_found', message: 'Reconciliation not found.' } },
        404,
      ),
    );

    const error = await getReconciliation('missing').catch((reason: unknown) => reason);
    expect(error).toBeInstanceOf(ApiClientError);
    if (!(error instanceof ApiClientError)) {
      throw new Error('Expected ApiClientError');
    }
    expect(error.status).toBe(404);
    expect(error.code).toBe('not_found');
  });

  it('reports network failures without leaking internals', async () => {
    fetchMock.mockRejectedValue(new Error('ECONNREFUSED'));
    const error = await listReconciliations().catch((reason: unknown) => reason);

    expect(error).toBeInstanceOf(ApiClientError);
    if (!(error instanceof ApiClientError)) {
      throw new Error('Expected ApiClientError');
    }
    expect(error.status).toBe(0);
    expect(error.code).toBe('network_error');
    expect(error.message).not.toContain('ECONNREFUSED');
  });
});

describe('exportUrl', () => {
  it('builds the contract export path', () => {
    expect(exportUrl('abc-123')).toBe('/api/v1/reconciliations/abc-123/export.csv');
  });
});

describe('phase 3 API helpers', () => {
  it('builds currency-isolated report URLs', () => {
    expect(
      reportUrl('abc-123', {
        format: 'xlsx',
        type: 'matched',
        currency: 'MYR',
        supplier: 'Acme Sdn Bhd',
      }),
    ).toBe(
      '/api/v1/reconciliations/abc-123/report?format=xlsx&type=matched&currency=MYR&supplier=Acme+Sdn+Bhd',
    );
  });

  it('serializes search filters', async () => {
    fetchMock.mockResolvedValue(
      jsonResponse({ items: [], total: 0, page: 1, page_size: 5, query: 'INV 1', sort: 'relevance' }),
    );

    await searchRecords({
      q: 'INV 1',
      types: 'invoice,payment',
      currency: 'MYR',
      page: 1,
      page_size: 5,
    });

    expect(fetchMock).toHaveBeenCalledWith(
      '/api/v1/search?q=INV+1&types=invoice%2Cpayment&currency=MYR&page=1&page_size=5',
      { headers: { Accept: 'application/json' } },
    );
  });

  it('serializes exception filters and comparison identifiers', async () => {
    fetchMock
      .mockResolvedValueOnce(
        jsonResponse({ items: [], total: 0, page: 1, page_size: 25 }),
      )
      .mockResolvedValueOnce(
        jsonResponse({
          currency: 'MYR',
          base: {},
          compare: {},
          deltas: {},
        }),
      );

    await listExceptions({ status: 'open', currency: 'MYR', sort: 'updated' });
    await compareReconciliations({ base: 'base-id', compare: 'compare-id' });

    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      '/api/v1/exceptions?status=open&currency=MYR&sort=updated',
      { headers: { Accept: 'application/json' } },
    );
    expect(fetchMock).toHaveBeenNthCalledWith(
      2,
      '/api/v1/reconciliations/compare?base=base-id&compare=compare-id',
      { headers: { Accept: 'application/json' } },
    );
  });
});