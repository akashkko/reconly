import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { AnalyticsBento } from './analytics-bento';

const onOpen = vi.fn();

describe('AnalyticsBento', () => {
  it('shows selected-currency values and explicit empty states without inventing data', () => {
    render(
      <AnalyticsBento
        currency="MYR"
        matchedValue={{
          total: 'RM 8,490.50',
          series: [{ label: '2026-11-12', value: 8490.5, display: 'RM 8,490.50' }],
        }}
        activity={{ total: 0, series: [] }}
        exceptions={{ total: 0, items: [] }}
        monthly={{ items: [], sufficientHistory: false }}
        onOpen={onOpen}
      />,
    );

    expect(screen.getByText('RM 8,490.50')).toBeInTheDocument();
    expect(screen.getByText('Matched value')).toBeInTheDocument();
    expect(screen.queryByText(/selected currency/i)).not.toBeInTheDocument();
    expect(screen.queryByText('USD')).not.toBeInTheDocument();
    expect(screen.getByText('No reconciliation activity in this period.')).toBeInTheDocument();
    expect(screen.getByText('No exceptions in this period.')).toBeInTheDocument();
    expect(screen.getByText('No monthly history in this period.')).toBeInTheDocument();
    expect(screen.getByText(/At least two months/)).toBeInTheDocument();
  });

  it('shows a clear no-matched-value state for the selected currency', () => {
    render(
      <AnalyticsBento
        currency="USD"
        matchedValue={{ total: 'US$0.00', series: [] }}
        activity={{ total: 0, series: [] }}
        exceptions={{ total: 0, items: [] }}
        monthly={{ items: [], sufficientHistory: false }}
        onOpen={onOpen}
      />,
    );

    expect(screen.getByText('No matched value in USD for this period.')).toBeInTheDocument();
    expect(screen.queryByText(/MYR/)).not.toBeInTheDocument();
  });
});
