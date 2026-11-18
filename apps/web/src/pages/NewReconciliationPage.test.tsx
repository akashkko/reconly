import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { LanguageProvider } from '@/lib/i18n';
import { NewReconciliationPage } from './NewReconciliationPage';

function renderPage() {
  return render(
    <MemoryRouter>
      <LanguageProvider>
        <NewReconciliationPage />
      </LanguageProvider>
    </MemoryRouter>,
  );
}

describe('NewReconciliationPage', () => {
  it('allows each side to switch from CSV to PDF', async () => {
    const user = userEvent.setup();
    renderPage();

    expect(screen.getAllByText('Choose a CSV export')).toHaveLength(2);
    expect(screen.queryByText('Choose a PDF document')).not.toBeInTheDocument();

    await user.click(
      within(screen.getByRole('group', { name: 'Invoice source' })).getByRole('button', {
        name: 'PDF',
      }),
    );

    expect(screen.getAllByText('Choose a CSV export')).toHaveLength(1);
    expect(screen.getByText('Choose a PDF document')).toBeInTheDocument();

    await user.click(
      within(screen.getByRole('group', { name: 'Payment source' })).getByRole('button', {
        name: 'PDF',
      }),
    );

    expect(screen.queryByText('Choose a CSV export')).not.toBeInTheDocument();
    expect(screen.getAllByText('Choose a PDF document')).toHaveLength(2);
  });
});
