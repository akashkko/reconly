import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '@/App';
import { SiteFooter } from '@/components/layout/SiteFooter';
import { ThemeProvider } from '@/components/providers/ThemeProvider';
import { LanguageProvider } from '@/lib/i18n';

function renderAt(path: string) {
  window.history.pushState({}, '', path);
  return render(
    <ThemeProvider>
      <LanguageProvider>
        <App />
      </LanguageProvider>
    </ThemeProvider>,
  );
}

describe('legal pages', () => {
  beforeEach(() => {
    window.localStorage.clear();
    vi.spyOn(window, 'scrollTo').mockImplementation(() => undefined);
  });

  it('renders the privacy notice in English with page metadata', () => {
    renderAt('/legal/privacy');

    expect(screen.getByRole('heading', { level: 1, name: 'Privacy Notice' })).toBeInTheDocument();
    expect(screen.getAllByText(/Do not upload real financial records/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/Version 1.3/i)).toBeInTheDocument();
    expect(screen.getAllByText(/18 November 2026/i).length).toBeGreaterThan(0);
    expect(document.title).toBe('Privacy Notice | Reconly');
    expect(document.querySelector('meta[name="description"]')?.getAttribute('content')).toContain(
      'Privacy notice for the Reconly portfolio demo',
    );
  });

  it('switches the privacy notice to Bahasa Malaysia', async () => {
    const user = userEvent.setup();
    renderAt('/legal/privacy');

    await user.click(
      screen.getByRole('switch', { name: /Switch language to Bahasa Melayu/i }),
    );

    expect(screen.getByRole('heading', { level: 1, name: 'Notis Privasi' })).toBeInTheDocument();
    expect(screen.getAllByText(/Jangan muat naik rekod kewangan sebenar/i).length).toBeGreaterThan(0);
    expect(document.title).toBe('Notis Privasi | Reconly');
  });

  it.each([
    ['/legal/terms', 'Terms of Use'],
    ['/legal/cookies', 'Cookie Notice'],
    ['/legal/security', 'Security & Data Handling'],
  ])('renders %s', (path, title) => {
    renderAt(path);
    expect(screen.getByRole('heading', { level: 1, name: title })).toBeInTheDocument();
    expect(document.title).toBe(`${title} | Reconly`);
  });

  it('links to every legal document from the site footer', () => {
    render(
      <MemoryRouter>
        <LanguageProvider>
          <SiteFooter />
        </LanguageProvider>
      </MemoryRouter>,
    );

    for (const [label, href] of [
      ['Privacy Notice', '/legal/privacy'],
      ['Terms of Use', '/legal/terms'],
      ['Cookie Notice', '/legal/cookies'],
      ['Security & Data Handling', '/legal/security'],
    ]) {
      expect(screen.getByRole('link', { name: label })).toHaveAttribute('href', href);
    }
  });
});
