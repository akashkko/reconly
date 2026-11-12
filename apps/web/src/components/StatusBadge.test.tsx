import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { StatusBadge } from './StatusBadge';

describe('StatusBadge', () => {
  it('renders a readable label alongside a tone dot', () => {
    const { container } = render(<StatusBadge status="matched" />);

    expect(screen.getByText('Matched')).toBeInTheDocument();
    expect(container.querySelector('[data-status-dot]')).not.toBeNull();
  });

  it('renders discrepancy statuses with text, not colour alone', () => {
    render(<StatusBadge status="amount_discrepancy" />);
    expect(screen.getByText('Amount discrepancy')).toBeInTheDocument();
  });

  it('renders ambiguous matches distinctly', () => {
    render(<StatusBadge status="ambiguous_match" />);
    expect(screen.getByText('Ambiguous match')).toBeInTheDocument();
  });
});
