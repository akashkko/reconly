import type { ColumnField, ColumnMapping, ImportKind } from '@/types';

export type ColumnMappingState = Partial<Record<ColumnField, string>>;

export interface ColumnDefinition {
  field: ColumnField;
  label: string;
  required: boolean;
  hint: string;
  synonyms: readonly string[];
}

const SUPPLIER_SYNONYMS = [
  'supplier name',
  'supplier',
  'vendor name',
  'vendor',
  'company name',
  'company',
  'payee',
  'merchant',
  'creditor',
];

const AMOUNT_SYNONYMS = [
  'amount',
  'total',
  'total amount',
  'invoice amount',
  'invoice total',
  'gross amount',
  'gross total',
  'value',
  'paid amount',
  'amount due',
  'gross',
];

const CURRENCY_SYNONYMS = ['currency', 'currency code', 'ccy', 'curr', 'iso currency'];

export const INVOICE_COLUMNS: readonly ColumnDefinition[] = [
  {
    field: 'invoice_number',
    label: 'Invoice number',
    required: true,
    hint: 'Unique supplier invoice reference.',
    synonyms: [
      'invoice number',
      'invoice no',
      'invoice #',
      'invoice num',
      'invoice id',
      'inv no',
      'inv #',
      'document number',
      'bill number',
      'invoice',
    ],
  },
  {
    field: 'supplier_name',
    label: 'Supplier name',
    required: true,
    hint: 'Vendor or payee named on the invoice.',
    synonyms: SUPPLIER_SYNONYMS,
  },
  {
    field: 'invoice_date',
    label: 'Invoice date',
    required: true,
    hint: 'Date the invoice was issued.',
    synonyms: ['invoice date', 'inv date', 'date', 'document date', 'bill date'],
  },
  {
    field: 'amount',
    label: 'Amount',
    required: true,
    hint: 'Gross invoice total. Decimal string in transport.',
    synonyms: AMOUNT_SYNONYMS,
  },
  {
    field: 'currency',
    label: 'Currency',
    required: true,
    hint: 'Three-letter ISO code, for example GBP.',
    synonyms: CURRENCY_SYNONYMS,
  },
  {
    field: 'due_date',
    label: 'Due date',
    required: false,
    hint: 'Optional payment due date.',
    synonyms: ['due date', 'payment due date', 'date due', 'due'],
  },
  {
    field: 'purchase_order',
    label: 'Purchase order',
    required: false,
    hint: 'Optional purchase order reference.',
    synonyms: ['purchase order', 'purchase order number', 'po number', 'po no', 'po', 'purchase ref'],
  },
];

export const PAYMENT_COLUMNS: readonly ColumnDefinition[] = [
  {
    field: 'supplier_name',
    label: 'Supplier name',
    required: true,
    hint: 'Vendor or payee named on the payment.',
    synonyms: SUPPLIER_SYNONYMS,
  },
  {
    field: 'payment_date',
    label: 'Payment date',
    required: true,
    hint: 'Date the payment was made.',
    synonyms: ['payment date', 'paid date', 'date paid', 'paid on', 'date', 'payment day'],
  },
  {
    field: 'amount',
    label: 'Amount',
    required: true,
    hint: 'Payment value. Decimal string in transport.',
    synonyms: AMOUNT_SYNONYMS,
  },
  {
    field: 'currency',
    label: 'Currency',
    required: true,
    hint: 'Three-letter ISO code, for example GBP.',
    synonyms: CURRENCY_SYNONYMS,
  },
  {
    field: 'payment_reference',
    label: 'Payment reference',
    required: false,
    hint: 'Optional bank or internal payment reference.',
    synonyms: [
      'payment reference',
      'payment ref',
      'reference',
      'ref',
      'payment id',
      'transaction reference',
      'transaction id',
      'bank reference',
    ],
  },
  {
    field: 'invoice_reference',
    label: 'Invoice reference',
    required: false,
    hint: 'Invoice number quoted on the payment. Strongest matching key.',
    synonyms: [
      'invoice reference',
      'invoice ref',
      'invoice number',
      'invoice no',
      'invoice #',
      'inv no',
      'inv #',
      'invoice',
      'related invoice',
    ],
  },
];

const ALL_FIELDS: readonly ColumnField[] = [
  'invoice_number',
  'supplier_name',
  'invoice_date',
  'due_date',
  'amount',
  'currency',
  'purchase_order',
  'payment_reference',
  'payment_date',
  'invoice_reference',
];

export function columnsForKind(kind: ImportKind): readonly ColumnDefinition[] {
  return kind === 'invoice' ? INVOICE_COLUMNS : PAYMENT_COLUMNS;
}

function normalize(value: string): string {
  return value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

function scoreSynonym(header: string, synonym: string): number {
  const normalizedSynonym = normalize(synonym);
  if (!normalizedSynonym || !header) {
    return 0;
  }
  if (header === normalizedSynonym) {
    return 100;
  }
  if (header.startsWith(`${normalizedSynonym} `) || header.endsWith(` ${normalizedSynonym}`)) {
    return 70;
  }
  if (header.includes(normalizedSynonym)) {
    return 50;
  }
  if (header.length >= 3 && normalizedSynonym.includes(header)) {
    return 50;
  }
  return 0;
}

/**
 * Reads the header row of a CSV, supporting quoted fields, escaped quotes
 * (""), CRLF line endings and a UTF-8 BOM. Only the first record is read.
 */
export function parseCsvHeaders(text: string): string[] {
  const input = text.replace(/^\uFEFF/, '');
  const headers: string[] = [];
  let field = '';
  let inQuotes = false;
  let finished = false;
  let index = 0;

  while (index < input.length) {
    const char = input[index];
    if (char === undefined) {
      break;
    }

    if (inQuotes) {
      if (char === '"') {
        if (input[index + 1] === '"') {
          field += '"';
          index += 2;
          continue;
        }
        inQuotes = false;
        index += 1;
        continue;
      }
      field += char;
      index += 1;
      continue;
    }

    if (char === '"' && field.trim().length === 0) {
      inQuotes = true;
      field = '';
      index += 1;
      continue;
    }

    if (char === ',') {
      headers.push(field.trim());
      field = '';
      index += 1;
      continue;
    }

    if (char === '\r' || char === '\n') {
      if (char === '\r' && input[index + 1] === '\n') {
        index += 1;
      }
      headers.push(field.trim());
      finished = true;
      break;
    }

    field += char;
    index += 1;
  }

  if (!finished) {
    headers.push(field.trim());
  }

  return headers.filter((header) => header.length > 0);
}

/**
 * Maps CSV headers to canonical fields using exact synonym matches first, then
 * conservative fuzzy matches. Unrecognised columns are left unmapped.
 */
export function autoMapColumns(headers: readonly string[], kind: ImportKind): ColumnMappingState {
  const columns = columnsForKind(kind);
  const normalizedHeaders = headers.map(normalize);
  const used = new Set<number>();
  const mapping: ColumnMappingState = {};

  for (const column of columns) {
    const matchIndex = normalizedHeaders.findIndex(
      (header, index) =>
        !used.has(index) &&
        header.length > 0 &&
        column.synonyms.some((synonym) => normalize(synonym) === header),
    );

    if (matchIndex >= 0) {
      const header = headers[matchIndex];
      if (header) {
        mapping[column.field] = header;
        used.add(matchIndex);
      }
    }
  }

  for (const column of columns) {
    if (mapping[column.field]) {
      continue;
    }

    let bestIndex = -1;
    let bestScore = 0;

    normalizedHeaders.forEach((header, index) => {
      if (used.has(index) || header.length === 0) {
        return;
      }
      const score = Math.max(...column.synonyms.map((synonym) => scoreSynonym(header, synonym)));
      if (score > bestScore) {
        bestScore = score;
        bestIndex = index;
      }
    });

    if (bestIndex >= 0 && bestScore >= 50) {
      const header = headers[bestIndex];
      if (header) {
        mapping[column.field] = header;
        used.add(bestIndex);
      }
    }
  }

  return mapping;
}

export function getMissingRequiredColumns(
  mapping: ColumnMappingState,
  kind: ImportKind,
): ColumnDefinition[] {
  return columnsForKind(kind).filter((column) => column.required && !mapping[column.field]);
}

export function buildColumnMapping(mapping: ColumnMappingState): ColumnMapping {
  const payload: ColumnMapping = {};

  for (const field of ALL_FIELDS) {
    const header = mapping[field];
    if (header) {
      payload[field] = header;
    }
  }

  return payload;
}
