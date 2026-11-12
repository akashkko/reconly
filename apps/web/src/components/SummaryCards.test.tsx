import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { SummaryCards } from './SummaryCards';
import type { Summary } from '@/types';

const summary: Summary = {
  invoices_total: 13,
  payments_total: 13,
  matched: 7,
  amount_discrepancies: 1,
  date_discrepancies: 1,
  supplier_mismatches: 1,
  currency_mismatches: 0,
  duplicate_payments: 1,
  duplicate_invoices: 1,
  missing_payments: 1,
  unmatched_payments: 1,
  ambiguous_matches: 1,
  review_required: 8,
  matched_by_currency: { MYR: '8490.50', USD: '1250.00' },
  variance_by_currency: { MYR: '25.00' },
};

describe('SummaryCards currency selector', () => {
  it('shows MYR first and replaces it with the selected currency only', async () => {
    const user = userEvent.setup();
    render(<SummaryCards summary={summary} />);

    expect(screen.getByText('8,490.50')).toBeInTheDocument();
    expect(screen.queryByText('1,250.00')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /change display currency/i }));
    await user.click(screen.getByRole('option', { name: /USD/ }));

    expect(screen.getByText('1,250.00')).toBeInTheDocument();
    expect(screen.queryByText('8,490.50')).not.toBeInTheDocument();
  });

  it('shows a clear empty state when the selected currency has no matched value', async () => {
    const user = userEvent.setup();
    render(<SummaryCards summary={summary} />);

    await user.click(screen.getByRole('button', { name: /change display currency/i }));
    await user.click(screen.getByRole('option', { name: /EUR/ }));

    expect(screen.getByText('No matched value in EUR')).toBeInTheDocument();
  });
});
