export const IMPORT_KINDS = ['invoice', 'payment'] as const;
export type ImportKind = (typeof IMPORT_KINDS)[number];

export interface ImportBatch {
  id: string;
  kind: ImportKind;
  original_filename: string;
  row_count: number;
  successful_rows?: number;
  failed_rows?: number;
  status?: string;
  file_hash?: string | null;
  source_format?: 'csv' | 'pdf';
  extraction_method?: 'text' | 'ocr' | 'mixed' | null;
  source_page_count?: number | null;
  created_at: string;
}

export interface ColumnMapping {
  invoice_number?: string | null;
  supplier_name?: string | null;
  invoice_date?: string | null;
  due_date?: string | null;
  amount?: string | null;
  currency?: string | null;
  purchase_order?: string | null;
  payment_reference?: string | null;
  payment_date?: string | null;
  invoice_reference?: string | null;
}

export type ColumnField = keyof ColumnMapping;

export interface ReconciliationConfig {
  date_window_days: number;
  amount_tolerance: string;
}

export const RECONCILIATION_STATUSES = [
  'matched',
  'amount_discrepancy',
  'date_discrepancy',
  'supplier_mismatch',
  'currency_mismatch',
  'duplicate_payment',
  'duplicate_invoice',
  'missing_payment',
  'unmatched_payment',
  'ambiguous_match',
] as const;

export type ReconciliationStatus = (typeof RECONCILIATION_STATUSES)[number];

export function isReconciliationStatus(value: string): value is ReconciliationStatus {
  return (RECONCILIATION_STATUSES as readonly string[]).includes(value);
}

export interface InvoiceRecord {
  invoice_number: string;
  supplier_name: string;
  invoice_date: string;
  due_date: string | null;
  amount: string;
  currency: string;
  purchase_order: string | null;
  source_row: number;
}

export interface PaymentRecord {
  payment_reference: string | null;
  supplier_name: string;
  payment_date: string;
  amount: string;
  currency: string;
  invoice_reference: string | null;
  source_row: number;
}

export interface MatchCriteria {
  invoice_reference_matched: boolean;
  supplier_matched: boolean;
  amount_matched: boolean;
  currency_matched: boolean;
  date_within_window: boolean;
  date_difference_days: number | null;
  amount_variance: string | null;
  possible_match_count: number;
}

export interface ReconciliationResult {
  status: ReconciliationStatus;
  invoice: InvoiceRecord | null;
  payment: PaymentRecord | null;
  criteria: MatchCriteria;
  explanation: string;
  review_required: boolean;
  exception_id?: string | null;
  exception_status?: string | null;
}

export interface Summary {
  invoices_total: number;
  payments_total: number;
  matched: number;
  amount_discrepancies: number;
  date_discrepancies: number;
  supplier_mismatches: number;
  currency_mismatches: number;
  duplicate_payments: number;
  duplicate_invoices: number;
  missing_payments: number;
  unmatched_payments: number;
  ambiguous_matches: number;
  review_required: number;
  matched_by_currency: Record<string, string>;
  variance_by_currency: Record<string, string>;
}

export interface ReconciliationListItem {
  id: string;
  created_at: string;
  invoice_import_id: string;
  payment_import_id: string;
  config: ReconciliationConfig;
  period_label: string | null;
  period_start: string | null;
  period_end: string | null;
  overall_status: string;
  summary: Summary;
}

export interface ReconciliationDetail {
  id: string;
  created_at: string;
  config: ReconciliationConfig;
  period_label: string | null;
  period_start: string | null;
  period_end: string | null;
  summary: Summary;
  results: ReconciliationResult[];
}

export interface ReconciliationListResponse {
  items: ReconciliationListItem[];
  total?: number;
  page?: number;
  page_size?: number;
}

export interface CreateReconciliationInput {
  invoice_import_id: string;
  payment_import_id: string;
  date_window_days: number;
  amount_tolerance: string;
  period_label?: string;
  period_start?: string;
  period_end?: string;
}

export interface ApiErrorDetail {
  row?: number;
  field?: string;
  message: string;
}

export interface ApiErrorDetails {
  errors?: ApiErrorDetail[];
  [key: string]: unknown;
}

export interface ApiError {
  error: {
    code: string;
    message: string;
    details?: ApiErrorDetails;
  };
}

export interface AnalyticsTotals {
  runs: number;
  matched: number;
  exceptions: number;
  review_required: number;
}

export interface AnalyticsValuePoint {
  bucket: string;
  value: string;
}

export interface AnalyticsMatchedValue {
  currency: string;
  total: string;
  series: AnalyticsValuePoint[];
}

export interface AnalyticsActivityPoint {
  bucket: string;
  matched: number;
  exceptions: number;
}

export interface AnalyticsStatusCount {
  status: string;
  count: number;
}

export interface AnalyticsExposurePoint {
  status: string;
  amount: string;
}

export interface AnalyticsMonthlyPoint {
  month: string;
  matched: number;
  exceptions: number;
  matched_value: string;
  unmatched_value: string;
}

export interface AnalyticsResponse {
  from: string;
  to: string;
  currency: string;
  currencies: string[];
  totals: AnalyticsTotals;
  matched_value: AnalyticsMatchedValue;
  activity: AnalyticsActivityPoint[];
  status_breakdown: AnalyticsStatusCount[];
  discrepancy_breakdown: AnalyticsStatusCount[];
  outstanding_exposure: AnalyticsExposurePoint[];
  monthly_performance: AnalyticsMonthlyPoint[];
  sufficient_history: boolean;
}

export interface FindingItem {
  reconciliation_id: string;
  created_at: string;
  status: ReconciliationStatus;
  currency: string;
  invoice_number: string | null;
  payment_reference: string | null;
  supplier_name: string | null;
  invoice_amount: string | null;
  payment_amount: string | null;
  variance: string | null;
  explanation: string;
  review_required: boolean;
}

export interface FindingsResponse {
  items: FindingItem[];
  total: number;
  limit: number;
  offset: number;
  from: string;
  to: string;
  currency: string;
}

export interface AnalyticsQuery {
  from: string;
  to: string;
  currency: string;
}

export interface FindingsQuery {
  status?: string;
  group?: 'matched' | 'exception';
  currency?: string;
  from?: string;
  to?: string;
  limit?: number;
  offset?: number;
}

export const EXCEPTION_STATUSES = [
  'open',
  'under_investigation',
  'resolved',
  'escalated',
] as const;

export type ExceptionStatus = (typeof EXCEPTION_STATUSES)[number];

export interface ExceptionListItem {
  id: string;
  reference: string;
  exception_type: ReconciliationStatus;
  status: ExceptionStatus;
  supplier_name: string | null;
  invoice_number: string | null;
  payment_reference: string | null;
  amount: string | null;
  currency: string;
  transaction_date: string | null;
  reconciliation_id: string;
  period_label: string | null;
  updated_at: string;
  created_at: string;
}

export interface ExceptionListResponse {
  items: ExceptionListItem[];
  total: number;
  page: number;
  page_size: number;
}

export interface ExceptionNote {
  id: string;
  body: string;
  author: string | null;
  created_at: string;
}

export interface ExceptionHistory {
  id: string;
  from_status: string | null;
  to_status: string;
  note: string | null;
  changed_by: string | null;
  changed_at: string;
}

export interface ExceptionDetail {
  id: string;
  reference: string;
  status: ExceptionStatus;
  resolution: string | null;
  exception_type: ReconciliationStatus;
  explanation: string;
  review_required: boolean;
  criteria: MatchCriteria;
  invoice: InvoiceRecord | null;
  payment: PaymentRecord | null;
  currency: string;
  reconciliation_id: string;
  period_label: string | null;
  source_files: string[];
  notes: ExceptionNote[];
  history: ExceptionHistory[];
  created_at: string;
  updated_at: string;
}

export interface ExceptionListQuery {
  status?: string;
  exception_type?: string;
  supplier?: string;
  currency?: string;
  q?: string;
  period?: string;
  date_from?: string;
  date_to?: string;
  sort?: 'updated' | 'created' | 'amount';
  page?: number;
  page_size?: number;
}

export interface SearchResultItem {
  record_type: 'invoice' | 'payment' | 'reconciliation' | 'exception' | 'supplier';
  id: string;
  reference: string;
  supplier_name: string | null;
  amount: string | null;
  currency: string | null;
  status: string | null;
  status_detail: string | null;
  occurred_at: string | null;
  source: string | null;
  description: string | null;
  period_label: string | null;
}

export interface SearchResponse {
  items: SearchResultItem[];
  total: number;
  page: number;
  page_size: number;
  query: string;
  sort: string;
}

export interface SearchQuery {
  q?: string;
  types?: string;
  status?: string;
  discrepancy_type?: string;
  supplier?: string;
  currency?: string;
  date_from?: string;
  date_to?: string;
  min_amount?: string;
  max_amount?: string;
  invoice_number?: string;
  payment_reference?: string;
  period?: string;
  sort?: 'relevance' | 'date' | 'amount';
  page?: number;
  page_size?: number;
}

export interface RecordResultItem {
  reconciliation_id: string;
  created_at: string;
  status: ReconciliationStatus;
  explanation: string;
  review_required: boolean;
  result: ReconciliationResult;
}

export interface RecordDetailResponse {
  record_type: 'invoice' | 'payment';
  invoice: InvoiceRecord | null;
  payment: PaymentRecord | null;
  related_results: RecordResultItem[];
}

export interface ImportHistoryItem {
  id: string;
  kind: ImportKind;
  original_filename: string;
  row_count: number;
  successful_rows: number;
  failed_rows: number;
  status: string;
  source_format?: 'csv' | 'pdf';
  extraction_method?: 'text' | 'ocr' | 'mixed' | null;
  source_page_count?: number | null;
  created_at: string;
}

export interface ImportHistoryResponse {
  items: ImportHistoryItem[];
  total: number;
  page: number;
  page_size: number;
}

export interface ImportTemplate {
  id: string;
  name: string;
  kind: ImportKind;
  column_mapping: ColumnMapping;
  date_format: string | null;
  created_at: string;
  updated_at: string;
}

export type PdfExtractionMethod = 'text' | 'ocr' | 'mixed';
export type PdfConfidence = 'high' | 'medium' | 'low';

export interface PdfPreviewRow {
  row_index: number;
  source_page: number;
  confidence: PdfConfidence;
  field_confidence: Record<string, PdfConfidence>;
  invoice_number: string | null;
  supplier_name: string | null;
  invoice_date: string | null;
  due_date: string | null;
  amount: string | null;
  currency: string | null;
  purchase_order: string | null;
  payment_reference: string | null;
  payment_date: string | null;
  invoice_reference: string | null;
  warnings: string[];
}

export interface PdfPreviewResponse {
  kind: ImportKind;
  original_filename: string;
  file_hash: string;
  page_count: number;
  extraction_method: PdfExtractionMethod;
  duplicate: boolean;
  warnings: string[];
  rows: PdfPreviewRow[];
}

export interface PdfReviewRow {
  row_index: number;
  source_page: number;
  confidence: PdfConfidence;
  field_confidence: Record<string, PdfConfidence>;
  warnings: string[];
  invoice_number: string;
  supplier_name: string;
  invoice_date: string;
  due_date: string;
  amount: string;
  currency: string;
  purchase_order: string;
  payment_reference: string;
  payment_date: string;
  invoice_reference: string;
}

export type PdfEditableField =
  | 'invoice_number'
  | 'supplier_name'
  | 'invoice_date'
  | 'due_date'
  | 'amount'
  | 'currency'
  | 'purchase_order'
  | 'payment_reference'
  | 'payment_date'
  | 'invoice_reference';

export interface CreateImportTemplateInput {
  name: string;
  kind: ImportKind;
  column_mapping: ColumnMapping;
  date_format?: string | null;
}

export interface ComparisonSide {
  id: string;
  period_label: string | null;
  created_at: string;
  matched_amount: string;
  matched_count: number;
  exception_count: number;
  unmatched_invoice_count: number;
  unmatched_invoice_amount: string;
  unmatched_payment_count: number;
  unmatched_payment_amount: string;
  discrepancy_count: number;
}

export interface ComparisonDeltas {
  matched_amount: string;
  matched_count: number;
  exception_count: number;
  unmatched_invoice_count: number;
  unmatched_invoice_amount: string;
  unmatched_payment_count: number;
  unmatched_payment_amount: string;
  discrepancy_count: number;
}

export interface ReconciliationComparison {
  currency: string;
  base: ComparisonSide;
  compare: ComparisonSide;
  deltas: ComparisonDeltas;
}

export const APP_ROLES = [
  'OWNER',
  'ADMIN',
  'FINANCE_MANAGER',
  'FINANCE_EXECUTIVE',
  'VIEWER',
] as const;

export type AppRole = (typeof APP_ROLES)[number];

export interface MeUser {
  id: string;
  clerk_user_id: string;
  email: string | null;
  first_name: string | null;
  last_name: string | null;
  image_url: string | null;
}

export interface MeOrganization {
  id: string;
  clerk_org_id: string;
  name: string;
  status: string;
  role: AppRole | null;
  permissions: string[];
}

export interface MeResponse {
  user: MeUser;
  organization: MeOrganization | null;
}

export interface OrganizationMember {
  membership_id: string;
  user_id: string;
  clerk_user_id: string;
  email: string | null;
  first_name: string | null;
  last_name: string | null;
  image_url: string | null;
  role: AppRole;
  status: string;
  created_at: string;
}

export interface OrganizationInvitation {
  id: string;
  email_address?: string | null;
  status?: string | null;
  created_at?: string | null;
  [key: string]: unknown;
}

export interface OrganizationInvitationList {
  data?: OrganizationInvitation[];
  total_count?: number;
}

export interface OrganizationAuditEntry {
  id: string;
  actor_clerk_user_id: string | null;
  actor_role: string | null;
  action: string;
  target_type: string | null;
  target_id: string | null;
  metadata: Record<string, unknown> | null;
  created_at: string;
}
