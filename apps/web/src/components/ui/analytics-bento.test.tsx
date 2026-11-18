import { fireEvent, render, screen } from '@testing-library/react';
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
    expect(screen.getAllByText('Matched value').length).toBeGreaterThan(0);
    expect(screen.queryByText(/selected currency/i)).not.toBeInTheDocument();
    expect(screen.queryByText('USD')).not.toBeInTheDocument();
    expect(screen.getByText('No reconciliation activity in this period.')).toBeInTheDocument();
    expect(screen.getByText('No exceptions in this period.')).toBeInTheDocument();
    expect(screen.getByText('No monthly history in this period.')).toBeInTheDocument();
    expect(screen.getByText(/At least two months/)).toBeInTheDocument();
  });

  it('renders monthly matched and unmatched value bars with grouped filters', () => {
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(private readonly callback: (entries: unknown[]) => void) {}
        observe() {
          this.callback([{ contentRect: { width: 420, height: 160 } }]);
        }
        unobserve() {}
        disconnect() {}
      },
    );
    onOpen.mockClear();

    render(
      <AnalyticsBento
        currency="MYR"
        matchedValue={{ total: 'RM 5,200.00', series: [] }}
        activity={{ total: 0, series: [] }}
        exceptions={{ total: 0, items: [] }}
        monthly={{
          items: [
            {
              label: 'Jan 2026',
              from: '2026-01-01',
              to: '2026-01-31',
              matched: 1,
              exceptions: 1,
              matchedValue: 5200,
              unmatchedValue: 1000,
              matchedDisplay: 'RM 5,200.00',
              unmatchedDisplay: 'RM 1,000.00',
            },
          ],
          sufficientHistory: true,
        }}
        onOpen={onOpen}
      />,
    );

    expect(
      screen.getByRole('img', { name: 'Monthly matched versus unmatched values' }),
    ).toBeInTheDocument();
    const matchedBar = screen.getByRole('button', {
      name: 'Open Jan 2026 matched value findings: RM 5,200.00',
    });
    fireEvent.click(matchedBar);
    expect(onOpen).toHaveBeenCalledWith({
      group: 'matched',
      from: '2026-01-01',
      to: '2026-01-31',
    });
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
