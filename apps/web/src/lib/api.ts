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
  MeResponse,
  OrganizationAuditEntry,
  OrganizationInvitation,
  OrganizationInvitationList,
  OrganizationMember,
  PdfPreviewResponse,
  PdfReviewRow,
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

export type AuthTokenGetter = (options?: { skipCache?: boolean }) => Promise<string | null>;
export type UnauthorizedHandler = (error: ApiClientError) => void;

let authTokenGetter: AuthTokenGetter | null = null;
let unauthorizedHandler: UnauthorizedHandler | null = null;

export function setAuthTokenGetter(getter: AuthTokenGetter | null): void {
  authTokenGetter = getter;
}

export function setUnauthorizedHandler(handler: UnauthorizedHandler | null): void {
  unauthorizedHandler = handler;
}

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

function headersToRecord(headers?: HeadersInit): Record<string, string> {
  if (!headers) {
    return {};
  }
  if (headers instanceof Headers) {
    const record: Record<string, string> = {};
    headers.forEach((value, key) => {
      record[key] = value;
    });
    return record;
  }
  if (Array.isArray(headers)) {
    const record: Record<string, string> = {};
    for (const [key, value] of headers) {
      record[key] = value;
    }
    return record;
  }
  return { ...headers };
}

function withToken(init: RequestInit | undefined, token: string | null): RequestInit {
  const headers = headersToRecord(init?.headers);
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  const next: RequestInit = { ...init };
  if (Object.keys(headers).length > 0) {
    next.headers = headers;
  }
  return next;
}

function networkError(): ApiClientError {
  return new ApiClientError(
    0,
    'Could not reach the Reconly API. Check that the service is running and try again.',
    'network_error',
  );
}

async function sendRequest(
  path: string,
  init?: RequestInit,
  forceTokenRefresh = false,
): Promise<Response> {
  let token: string | null = null;
  if (authTokenGetter) {
    try {
      token = await authTokenGetter(forceTokenRefresh ? { skipCache: true } : undefined);
    } catch {
      token = null;
    }
  }

  let response: Response;
  try {
    response = await fetch(buildUrl(path), withToken(init, token));
  } catch {
    throw networkError();
  }

  if (response.status === 401 && authTokenGetter) {
    let refreshedToken: string | null = null;
    try {
      refreshedToken = await authTokenGetter({ skipCache: true });
    } catch {
      refreshedToken = null;
    }

    try {
      response = await fetch(buildUrl(path), withToken(init, refreshedToken));
    } catch {
      throw networkError();
    }

    if (response.status === 401) {
      const error = await parseErrorResponse(response);
      unauthorizedHandler?.(error);
      throw error;
    }
  }

  if (!response.ok) {
    throw await parseErrorResponse(response);
  }

  return response;
}

type ResponseMode = 'json' | 'void' | 'blob';

async function requestWithMode<T>(
  path: string,
  init: RequestInit | undefined,
  mode: ResponseMode,
  forceTokenRefresh = false,
): Promise<T> {
  const response = await sendRequest(path, init, forceTokenRefresh);

  if (mode === 'void') {
    return undefined as T;
  }

  if (mode === 'blob') {
    return (await response.blob()) as T;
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

async function request<T>(
  path: string,
  init?: RequestInit,
  forceTokenRefresh = false,
): Promise<T> {
  return requestWithMode<T>(path, init, 'json', forceTokenRefresh);
}

async function requestVoid(path: string, init?: RequestInit): Promise<void> {
  return requestWithMode<void>(path, init, 'void');
}

async function requestBlob(path: string, init?: RequestInit): Promise<Blob> {
  return requestWithMode<Blob>(path, init, 'blob');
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

export async function previewPdfImport(
  kind: ImportKind,
  file: File,
): Promise<PdfPreviewResponse> {
  const form = new FormData();
  form.append('kind', kind);
  form.append('file', file);
  return request<PdfPreviewResponse>('/v1/imports/pdf/preview', {
    method: 'POST',
    body: form,
  });
}

export async function confirmPdfImport(
  kind: ImportKind,
  file: File,
  rows: PdfReviewRow[],
  extractionMethod: 'text' | 'ocr' | 'mixed',
  forceDuplicate = false,
): Promise<ImportBatch> {
  const form = new FormData();
  form.append('kind', kind);
  form.append('file', file);
  form.append(
    'rows',
    JSON.stringify(
      rows.map((row) => ({
        row_index: row.row_index,
        source_page: row.source_page,
        invoice_number: row.invoice_number,
        supplier_name: row.supplier_name,
        invoice_date: row.invoice_date,
        due_date: row.due_date,
        amount: row.amount,
        currency: row.currency,
        purchase_order: row.purchase_order,
        payment_reference: row.payment_reference,
        payment_date: row.payment_date,
        invoice_reference: row.invoice_reference,
      })),
    ),
  );
  form.append('extraction_method', extractionMethod);
  if (forceDuplicate) {
    form.append('force_duplicate', 'true');
  }
  return request<ImportBatch>('/v1/imports/pdf', {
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

function exportPath(id: string): string {
  return `/v1/reconciliations/${encodeURIComponent(id)}/export.csv`;
}

export function exportUrl(id: string): string {
  return buildUrl(exportPath(id));
}

export async function downloadReconciliationExport(id: string): Promise<Blob> {
  return requestBlob(exportPath(id), { headers: JSON_HEADERS });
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

function reportPath(id: string, query: ReportQuery): string {
  return `/v1/reconciliations/${encodeURIComponent(id)}/report${queryString({
    format: query.format,
    type: query.type,
    currency: query.currency,
    supplier: query.supplier,
    status: query.status,
    date_from: query.date_from,
    date_to: query.date_to,
  })}`;
}

export function reportUrl(id: string, query: ReportQuery): string {
  return buildUrl(reportPath(id, query));
}

export async function downloadReport(id: string, query: ReportQuery): Promise<Blob> {
  return requestBlob(reportPath(id, query), { headers: JSON_HEADERS });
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
  return requestVoid(`/v1/import-templates/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    headers: JSON_HEADERS,
  });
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

export async function getMe(): Promise<MeResponse> {
  return request<MeResponse>('/v1/me', { headers: JSON_HEADERS }, true);
}

export async function provisionOwner(clerkOrgId: string): Promise<MeResponse> {
  return request<MeResponse>(
    `/v1/organizations/${encodeURIComponent(clerkOrgId)}/provision-owner`,
    { method: 'POST', headers: JSON_HEADERS },
  );
}

export async function listOrganizationMembers(): Promise<OrganizationMember[]> {
  return request<OrganizationMember[]>('/v1/organization/members', {
    headers: JSON_HEADERS,
  });
}

export async function listOrganizationInvitations(): Promise<OrganizationInvitation[]> {
  const result = await request<OrganizationInvitation[] | OrganizationInvitationList>(
    '/v1/organization/invitations',
    { headers: JSON_HEADERS },
  );
  if (Array.isArray(result)) {
    return result;
  }
  return Array.isArray(result.data) ? result.data : [];
}

export async function inviteOrganizationMember(
  emailAddress: string,
): Promise<OrganizationInvitation> {
  return request<OrganizationInvitation>('/v1/organization/invitations', {
    method: 'POST',
    headers: {
      ...JSON_HEADERS,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({ email_address: emailAddress }),
  });
}

export async function revokeOrganizationInvitation(id: string): Promise<void> {
  return requestVoid(`/v1/organization/invitations/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    headers: JSON_HEADERS,
  });
}

export async function removeOrganizationMember(membershipId: string): Promise<void> {
  return requestVoid(`/v1/organization/members/${encodeURIComponent(membershipId)}`, {
    method: 'DELETE',
    headers: JSON_HEADERS,
  });
}

export async function updateOrganizationMemberRole(
  membershipId: string,
  role: string,
): Promise<{ id: string; role: string }> {
  return request<{ id: string; role: string }>(
    `/v1/organization/members/${encodeURIComponent(membershipId)}/role`,
    {
      method: 'PATCH',
      headers: {
        ...JSON_HEADERS,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({ role }),
    },
  );
}

export async function transferOrganizationOwnership(
  membershipId: string,
): Promise<{ owner_membership_id: string }> {
  return request<{ owner_membership_id: string }>(
    '/v1/organization/ownership/transfer',
    {
      method: 'POST',
      headers: {
        ...JSON_HEADERS,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({ membership_id: membershipId }),
    },
  );
}

export async function listOrganizationAudit(): Promise<OrganizationAuditEntry[]> {
  return request<OrganizationAuditEntry[]>('/v1/organization/audit', {
    headers: JSON_HEADERS,
  });
}
