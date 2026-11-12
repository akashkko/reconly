import type {
  AnalyticsQuery,
  AnalyticsResponse,
  ApiError,
  ApiErrorDetail,
  ColumnMapping,
  CreateReconciliationInput,
  FindingsQuery,
  FindingsResponse,
  ImportBatch,
  ImportKind,
  ReconciliationDetail,
  ReconciliationListItem,
  ReconciliationListResponse,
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

export async function listReconciliations(): Promise<ReconciliationListItem[]> {
  const response = await request<ReconciliationListResponse>('/v1/reconciliations', {
    headers: JSON_HEADERS,
  });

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
