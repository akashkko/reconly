import { render, screen } from '@testing-library/react';
import type { ReactNode } from 'react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { LanguageProvider } from '@/lib/i18n';
import { CookiePage } from '@/pages/legal/CookiePage';
import { PrivacyPage } from '@/pages/legal/PrivacyPage';
import { SecurityPage } from '@/pages/legal/SecurityPage';
import { TermsPage } from '@/pages/legal/TermsPage';

function renderPage(page: ReactNode) {
  return render(
    <MemoryRouter>
      <LanguageProvider>{page}</LanguageProvider>
    </MemoryRouter>,
  );
}

describe('legal copy after Clerk integration', () => {
  it('states that Clerk provides authentication without claiming production security', () => {
    renderPage(<SecurityPage />);

    expect(screen.getAllByText(/Clerk/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/portfolio and demonstration project/i)).toBeInTheDocument();
    expect(screen.queryByText(/no authentication or multi-tenancy/i)).not.toBeInTheDocument();
  });

  it('mentions Clerk in the privacy, cookie and terms notices', () => {
    const { unmount } = renderPage(<PrivacyPage />);
    expect(screen.getAllByText(/Clerk/i).length).toBeGreaterThan(0);
    unmount();

    const cookies = renderPage(<CookiePage />);
    expect(screen.getAllByText(/Clerk/i).length).toBeGreaterThan(0);
    cookies.unmount();

    renderPage(<TermsPage />);
    expect(screen.getAllByText(/Clerk/i).length).toBeGreaterThan(0);
  });
});
