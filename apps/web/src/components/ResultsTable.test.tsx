import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { ResultsTable } from './ResultsTable';
import type { ReconciliationResult } from '@/types';

const matchedResult: ReconciliationResult = {
  status: 'matched',
  invoice: {
    invoice_number: 'INV-001',
    supplier_name: 'Acme Ltd',
    invoice_date: '2026-01-01',
    due_date: '2026-01-31',
    amount: '1200.00',
    currency: 'GBP',
    purchase_order: 'PO-1',
    source_row: 2,
  },
  payment: {
    payment_reference: 'PAY-001',
    supplier_name: 'Acme Ltd',
    payment_date: '2026-01-03',
    amount: '1200.00',
    currency: 'GBP',
    invoice_reference: 'INV-001',
    source_row: 2,
  },
  criteria: {
    invoice_reference_matched: true,
    supplier_matched: true,
    amount_matched: true,
    currency_matched: true,
    date_within_window: true,
    date_difference_days: 2,
    amount_variance: '0.00',
    possible_match_count: 1,
  },
  explanation: 'Invoice INV-001 matched payment PAY-001 because all criteria passed.',
  review_required: false,
};

const discrepancyResult: ReconciliationResult = {
  status: 'amount_discrepancy',
  invoice: {
    invoice_number: 'INV-002',
    supplier_name: 'Beta Supplies',
    invoice_date: '2026-02-01',
    due_date: null,
    amount: '850.00',
    currency: 'GBP',
    purchase_order: null,
    source_row: 3,
  },
  payment: {
    payment_reference: 'PAY-002',
    supplier_name: 'Beta Supplies',
    payment_date: '2026-02-02',
    amount: '825.00',
    currency: 'GBP',
    invoice_reference: 'INV-002',
    source_row: 3,
  },
  criteria: {
    invoice_reference_matched: true,
    supplier_matched: true,
    amount_matched: false,
    currency_matched: true,
    date_within_window: true,
    date_difference_days: 1,
    amount_variance: '25.00',
    possible_match_count: 1,
  },
  explanation: 'Invoice INV-002 amount differs from payment PAY-002 by 25.00.',
  review_required: true,
};

const crossCurrencyResult: ReconciliationResult = {
  status: 'currency_mismatch',
  invoice: {
    invoice_number: 'INV-USD-1',
    supplier_name: 'Acme Ltd',
    invoice_date: '2026-02-01',
    due_date: null,
    amount: '100.00',
    currency: 'USD',
    purchase_order: null,
    source_row: 4,
  },
  payment: {
    payment_reference: 'PAY-MYR-1',
    supplier_name: 'Acme Ltd',
    payment_date: '2026-02-02',
    amount: '400.00',
    currency: 'MYR',
    invoice_reference: 'INV-USD-1',
    source_row: 4,
  },
  criteria: {
    invoice_reference_matched: true,
    supplier_matched: true,
    amount_matched: false,
    currency_matched: false,
    date_within_window: true,
    date_difference_days: 1,
    amount_variance: '300.00',
    possible_match_count: 1,
  },
  explanation: 'Invoice INV-USD-1 is in USD but payment PAY-MYR-1 is in MYR.',
  review_required: true,
};

describe('ResultsTable', () => {
  it('renders result rows with readable statuses', () => {
    render(<ResultsTable results={[matchedResult, discrepancyResult]} />);

    const table = screen.getByRole('table');

    expect(within(table).getByText('INV-001')).toBeInTheDocument();
    expect(within(table).getByText('INV-002')).toBeInTheDocument();
    expect(within(table).getByText('Matched')).toBeInTheDocument();
    expect(within(table).getByText('Amount discrepancy')).toBeInTheDocument();
    expect(within(table).getByText('Review needed')).toBeInTheDocument();
  });

  it('filters by search text', async () => {
    const user = userEvent.setup();
    render(<ResultsTable results={[matchedResult, discrepancyResult]} />);

    await user.type(screen.getByLabelText('Search results'), 'INV-002');

    expect(screen.queryByText('INV-001')).not.toBeInTheDocument();
    expect(screen.getByText('INV-002')).toBeInTheDocument();
  });

  it('filters by status', async () => {
    const user = userEvent.setup();
    render(<ResultsTable results={[matchedResult, discrepancyResult]} />);

    await user.selectOptions(screen.getByLabelText('Filter by status'), 'matched');

    expect(screen.getByText('INV-001')).toBeInTheDocument();
    expect(screen.queryByText('INV-002')).not.toBeInTheDocument();
  });

  it('shows only review-required findings when toggled', async () => {
    const user = userEvent.setup();
    render(<ResultsTable results={[matchedResult, discrepancyResult]} />);

    await user.click(screen.getByRole('button', { name: /review only/i }));

    expect(screen.queryByText('INV-001')).not.toBeInTheDocument();
    expect(screen.getByText('INV-002')).toBeInTheDocument();
  });

  it('expands a row to show explanation and criteria evidence', async () => {
    const user = userEvent.setup();
    render(<ResultsTable results={[matchedResult, discrepancyResult]} />);

    await user.click(
      screen.getByRole('button', { name: 'Show explanation for INV-002' }),
    );

    expect(
      screen.getByText('Invoice INV-002 amount differs from payment PAY-002 by 25.00.'),
    ).toBeInTheDocument();
    expect(screen.getByText('Variance 25.00')).toBeInTheDocument();
    expect(screen.getAllByText('Beta Supplies', { selector: 'dd' })).toHaveLength(2);
  });

  it('does not present cross-currency variance as a single-currency delta', async () => {
    const user = userEvent.setup();
    render(<ResultsTable results={[crossCurrencyResult]} />);

    expect(screen.queryByText(/Δ/)).not.toBeInTheDocument();
    await user.click(
      screen.getByRole('button', { name: 'Show explanation for INV-USD-1' }),
    );
    expect(screen.getByText('Not comparable across currencies')).toBeInTheDocument();
    expect(screen.queryByText('Variance 300.00')).not.toBeInTheDocument();
  });
});
