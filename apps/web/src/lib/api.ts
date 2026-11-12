import type {
  AnalyticsQuery,
  AnalyticsResponse,
  ApiError,
  ApiErrorDetail,
  ColumnMapping,
  CreateImportTemplateInput,
  CreateReconciliationInput,
  ExceptionDetail,
  ExceptionListQuery,
  ExceptionListResponse,
  ExceptionNote,
  FindingsQuery,
  FindingsResponse,
  ImportBatch,
  ImportHistoryResponse,
  ImportKind,
  ImportTemplate,
  ReconciliationComparison,
  ReconciliationDetail,
  ReconciliationListItem,
  ReconciliationListResponse,
  RecordDetailResponse,
  SearchQuery,
  SearchResponse,
} from '@/types';

const API_BASE = (import.meta.env.VITE_API_URL || '/api').replace(/\/+$/, '');

const JSON_HEADERS = {
  Accept: 'application/json',
};

export class ApiClientError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: Record<string, unknown> | undefined;

  constructor(
    status: number,
    message: string,
    code: string,
    details?: Record<string, unknown>,
  ) {
    super(message);
    this.name = 'ApiClientError';
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function toErrorEnvelope(value: unknown): ApiError | null {
  if (!isRecord(value) || !isRecord(value['error'])) {
    return null;
  }

  const error = value['error'];
  if (typeof error['code'] !== 'string' || typeof error['message'] !== 'string') {
    return null;
  }

  return {
    error: {
      code: error['code'],
      message: error['message'],
      details: isRecord(error['details']) ? error['details'] : undefined,
    },
  };
}

function isApiErrorDetail(value: unknown): value is ApiErrorDetail {
  if (!isRecord(value) || typeof value['message'] !== 'string') {
    return false;
  }
  if (value['row'] !== undefined && typeof value['row'] !== 'number') {
    return false;
  }
  return value['field'] === undefined || typeof value['field'] === 'string';
}

function buildUrl(path: string): string {
  return `${API_BASE}${path}`;
}

async function parseErrorResponse(response: Response): Promise<ApiClientError> {
  let payload: unknown = null;

  try {
    payload = await response.json();
  } catch {
    payload = null;
  }

  const envelope = toErrorEnvelope(payload);
  const fallback = response.statusText
    ? `Request failed (${response.status} ${response.statusText}).`
    : `Request failed with status ${response.status}.`;

  return new ApiClientError(
    response.status,
    envelope?.error.message ?? fallback,
    envelope?.error.code ?? 'http_error',
    envelope?.error.details,
  );
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let response: Response;

  try {
    response = await fetch(buildUrl(path), init);
  } catch {
    throw new ApiClientError(
      0,
      'Could not reach the Reconly API. Check that the service is running and try again.',
      'network_error',
    );
  }

  if (!response.ok) {
    throw await parseErrorResponse(response);
  }

  try {
    return (await response.json()) as T;
  } catch {
    throw new ApiClientError(
      response.status,
      'The API returned a response that could not be read.',
      'invalid_response',
    );
  }
}

export function getValidationErrors(error: unknown): ApiErrorDetail[] {
  if (!(error instanceof ApiClientError) || !error.details) {
    return [];
  }

  const errors = error.details['errors'];
  if (!Array.isArray(errors)) {
    return [];
  }

  return errors.filter(isApiErrorDetail);
}

export async function createImport(
  kind: ImportKind,
  file: File,
  mapping?: ColumnMapping,
  dateFormat?: string,
  forceDuplicate = false,
): Promise<ImportBatch> {
  const form = new FormData();
  form.append('kind', kind);
  form.append('file', file);

  if (mapping && Object.keys(mapping).length > 0) {
    form.append('mapping', JSON.stringify(mapping));
  }

  const trimmedDateFormat = dateFormat?.trim();
  if (trimmedDateFormat) {
    form.append('date_format', trimmedDateFormat);
  }
  if (forceDuplicate) {
    form.append('force_duplicate', 'true');
  }

  return request<ImportBatch>('/v1/imports', {
    method: 'POST',
    body: form,
  });
}

export async function createReconciliation(
  input: CreateReconciliationInput,
): Promise<ReconciliationDetail> {
  return request<ReconciliationDetail>('/v1/reconciliations', {
    method: 'POST',
    headers: {
      ...JSON_HEADERS,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(input),
  });
}

export interface ReconciliationListQuery {
  period?: string;
  currency?: string;
  status?: 'completed' | 'needs_review';
  page?: number;
  page_size?: number;
}

export async function listReconciliationPage(
  query: ReconciliationListQuery = {},
): Promise<ReconciliationListResponse> {
  return request<ReconciliationListResponse>(
    `/v1/reconciliations${queryString({
      period: query.period,
      currency: query.currency,
      status: query.status,
      page: query.page,
      page_size: query.page_size,
    })}`,
    { headers: JSON_HEADERS },
  );
}

export async function listReconciliations(): Promise<ReconciliationListItem[]> {
  const response = await listReconciliationPage({ page_size: 100 });
  return Array.isArray(response.items) ? response.items : [];
}

export async function getReconciliation(id: string): Promise<ReconciliationDetail> {
  return request<ReconciliationDetail>(`/v1/reconciliations/${encodeURIComponent(id)}`, {
    headers: JSON_HEADERS,
  });
}

function queryString(params: Record<string, string | number | undefined>): string {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== '') {
      query.set(key, String(value));
    }
  }
  const serialized = query.toString();
  return serialized ? `?${serialized}` : '';
}

export async function getAnalytics(query: AnalyticsQuery): Promise<AnalyticsResponse> {
  return request<AnalyticsResponse>(
    `/v1/analytics${queryString({
      from: query.from,
      to: query.to,
      currency: query.currency,
    })}`,
    { headers: JSON_HEADERS },
  );
}

export async function getFindings(query: FindingsQuery = {}): Promise<FindingsResponse> {
  return request<FindingsResponse>(
    `/v1/findings${queryString({
      status: query.status,
      group: query.group,
      currency: query.currency,
      from: query.from,
      to: query.to,
      limit: query.limit,
      offset: query.offset,
    })}`,
    { headers: JSON_HEADERS },
  );
}

export function exportUrl(id: string): string {
  return buildUrl(`/v1/reconciliations/${encodeURIComponent(id)}/export.csv`);
}

export type ReportFormat = 'csv' | 'xlsx' | 'pdf';
export type ReportType =
  | 'summary'
  | 'matched'
  | 'unmatched_invoices'
  | 'unmatched_payments'
  | 'amount_discrepancies'
  | 'duplicates'
  | 'exceptions';

export interface ReportQuery {
  format: ReportFormat;
  type: ReportType;
  currency?: string;
  supplier?: string;
  status?: string;
  date_from?: string;
  date_to?: string;
}

export function reportUrl(id: string, query: ReportQuery): string {
  return buildUrl(
    `/v1/reconciliations/${encodeURIComponent(id)}/report${queryString({
      format: query.format,
      type: query.type,
      currency: query.currency,
      supplier: query.supplier,
      status: query.status,
      date_from: query.date_from,
      date_to: query.date_to,
    })}`,
  );
}

export async function searchRecords(query: SearchQuery): Promise<SearchResponse> {
  return request<SearchResponse>(
    `/v1/search${queryString({
      q: query.q,
      types: query.types,
      status: query.status,
      discrepancy_type: query.discrepancy_type,
      supplier: query.supplier,
      currency: query.currency,
      date_from: query.date_from,
      date_to: query.date_to,
      min_amount: query.min_amount,
      max_amount: query.max_amount,
      invoice_number: query.invoice_number,
      payment_reference: query.payment_reference,
      period: query.period,
      sort: query.sort,
      page: query.page,
      page_size: query.page_size,
    })}`,
    { headers: JSON_HEADERS },
  );
}

export async function getRecordDetail(
  recordType: 'invoice' | 'payment',
  id: string,
): Promise<RecordDetailResponse> {
  return request<RecordDetailResponse>(
    `/v1/records/${recordType}/${encodeURIComponent(id)}`,
    { headers: JSON_HEADERS },
  );
}

export async function listExceptions(
  query: ExceptionListQuery = {},
): Promise<ExceptionListResponse> {
  return request<ExceptionListResponse>(
    `/v1/exceptions${queryString({
      status: query.status,
      exception_type: query.exception_type,
      supplier: query.supplier,
      currency: query.currency,
      q: query.q,
      period: query.period,
      date_from: query.date_from,
      date_to: query.date_to,
      sort: query.sort,
      page: query.page,
      page_size: query.page_size,
    })}`,
    { headers: JSON_HEADERS },
  );
}

export async function getException(id: string): Promise<ExceptionDetail> {
  return request<ExceptionDetail>(`/v1/exceptions/${encodeURIComponent(id)}`, {
    headers: JSON_HEADERS,
  });
}

export async function updateExceptionStatus(
  id: string,
  input: { status: string; note?: string; resolution?: string },
): Promise<ExceptionDetail> {
  return request<ExceptionDetail>(`/v1/exceptions/${encodeURIComponent(id)}/status`, {
    method: 'PATCH',
    headers: {
      ...JSON_HEADERS,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(input),
  });
}

export async function addExceptionNote(id: string, body: string): Promise<ExceptionNote> {
  return request<ExceptionNote>(`/v1/exceptions/${encodeURIComponent(id)}/notes`, {
    method: 'POST',
    headers: {
      ...JSON_HEADERS,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({ body }),
  });
}

export async function listImportTemplates(kind?: ImportKind): Promise<ImportTemplate[]> {
  return request<ImportTemplate[]>(`/v1/import-templates${queryString({ kind })}`, {
    headers: JSON_HEADERS,
  });
}

export async function createImportTemplate(
  input: CreateImportTemplateInput,
): Promise<ImportTemplate> {
  return request<ImportTemplate>('/v1/import-templates', {
    method: 'POST',
    headers: {
      ...JSON_HEADERS,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(input),
  });
}

export async function updateImportTemplate(
  id: string,
  input: Omit<CreateImportTemplateInput, 'kind'>,
): Promise<ImportTemplate> {
  return request<ImportTemplate>(`/v1/import-templates/${encodeURIComponent(id)}`, {
    method: 'PUT',
    headers: {
      ...JSON_HEADERS,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(input),
  });
}

export async function deleteImportTemplate(id: string): Promise<void> {
  let response: Response;
  try {
    response = await fetch(buildUrl(`/v1/import-templates/${encodeURIComponent(id)}`), {
      method: 'DELETE',
      headers: JSON_HEADERS,
    });
  } catch {
    throw new ApiClientError(
      0,
      'Could not reach the Reconly API. Check that the service is running and try again.',
      'network_error',
    );
  }
  if (!response.ok) {
    throw await parseErrorResponse(response);
  }
}

export async function listImports(query: {
  kind?: ImportKind;
  page?: number;
  page_size?: number;
} = {}): Promise<ImportHistoryResponse> {
  return request<ImportHistoryResponse>(
    `/v1/imports${queryString({
      kind: query.kind,
      page: query.page,
      page_size: query.page_size,
    })}`,
    { headers: JSON_HEADERS },
  );
}

export async function compareReconciliations(input: {
  base: string;
  compare: string;
  currency?: string;
}): Promise<ReconciliationComparison> {
  return request<ReconciliationComparison>(
    `/v1/reconciliations/compare${queryString({
      base: input.base,
      compare: input.compare,
      currency: input.currency,
    })}`,
    { headers: JSON_HEADERS },
  );
}
