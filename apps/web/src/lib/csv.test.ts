import { describe, expect, it } from 'vitest';
import {
  autoMapColumns,
  buildColumnMapping,
  getMissingRequiredColumns,
  parseCsvHeaders,
} from './csv';

describe('parseCsvHeaders', () => {
  it('reads a simple header row', () => {
    expect(parseCsvHeaders('Invoice No,Vendor,Total\n1,Acme,10.00')).toEqual([
      'Invoice No',
      'Vendor',
      'Total',
    ]);
  });

  it('supports quoted fields containing commas', () => {
    expect(parseCsvHeaders('Invoice No,"Vendor, Ltd",Total\n1,Acme,10.00')).toEqual([
      'Invoice No',
      'Vendor, Ltd',
      'Total',
    ]);
  });

  it('supports escaped quotes and CRLF line endings', () => {
    expect(parseCsvHeaders('"Invoice ""No""",Total\r\n1,10.00\r\n')).toEqual([
      'Invoice "No"',
      'Total',
    ]);
  });

  it('strips a UTF-8 BOM', () => {
    expect(parseCsvHeaders('\uFEFFInvoice No,Vendor\n1,Acme')).toEqual(['Invoice No', 'Vendor']);
  });

  it('returns an empty array for empty input', () => {
    expect(parseCsvHeaders('')).toEqual([]);
  });
});

describe('autoMapColumns', () => {
  it('maps common invoice header synonyms', () => {
    const mapping = autoMapColumns(
      ['Invoice No', 'Vendor', 'Date', 'Total', 'CCY'],
      'invoice',
    );

    expect(mapping).toEqual({
      invoice_number: 'Invoice No',
      supplier_name: 'Vendor',
      invoice_date: 'Date',
      amount: 'Total',
      currency: 'CCY',
    });
  });

  it('maps payment headers without stealing exact matches', () => {
    const mapping = autoMapColumns(
      ['Vendor', 'Paid Date', 'Total', 'Ccy', 'Reference', 'Invoice No'],
      'payment',
    );

    expect(mapping).toEqual({
      supplier_name: 'Vendor',
      payment_date: 'Paid Date',
      amount: 'Total',
      currency: 'Ccy',
      payment_reference: 'Reference',
      invoice_reference: 'Invoice No',
    });
  });

  it('leaves unrecognised columns unmapped', () => {
    const mapping = autoMapColumns(['Mystery', 'Vendor'], 'payment');
    expect(mapping.supplier_name).toBe('Vendor');
    expect(mapping.amount).toBeUndefined();
  });
});

describe('required fields', () => {
  it('reports missing invoice fields', () => {
    const mapping = autoMapColumns(['Vendor', 'Total'], 'invoice');
    const missing = getMissingRequiredColumns(mapping, 'invoice').map((column) => column.field);

    expect(missing).toEqual(['invoice_number', 'invoice_date', 'currency']);
  });

  it('reports nothing when all required payment fields are mapped', () => {
    const mapping = autoMapColumns(['Vendor', 'Date', 'Amount', 'CCY'], 'payment');
    expect(getMissingRequiredColumns(mapping, 'payment')).toEqual([]);
  });
});

describe('buildColumnMapping', () => {
  it('keeps mapped headers and omits empty values', () => {
    expect(
      buildColumnMapping({
        invoice_number: 'Invoice No',
        amount: '',
        supplier_name: 'Vendor',
      }),
    ).toEqual({
      invoice_number: 'Invoice No',
      supplier_name: 'Vendor',
    });
  });
});
