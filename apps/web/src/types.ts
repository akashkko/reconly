export const IMPORT_KINDS = ['invoice', 'payment'] as const;
export type ImportKind = (typeof IMPORT_KINDS)[number];

export interface ImportBatch {
  id: string;
  kind: ImportKind;
  original_filename: string;
  row_count: number;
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
  summary: Summary;
}

export interface ReconciliationDetail {
  id: string;
  created_at: string;
  config: ReconciliationConfig;
  summary: Summary;
  results: ReconciliationResult[];
}

export interface ReconciliationListResponse {
  items: ReconciliationListItem[];
}

export interface CreateReconciliationInput {
  invoice_import_id: string;
  payment_import_id: string;
  date_window_days: number;
  amount_tolerance: string;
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
