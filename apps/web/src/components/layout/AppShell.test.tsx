import { render, screen } from '@testing-library/react';
import { useEffect } from 'react';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { AppShell } from '@/components/layout/AppShell';
import { ThemeProvider } from '@/components/providers/ThemeProvider';
import { AppAuthContext, defaultAuthValue, type AppAuthValue } from '@/lib/auth/context';

function authFor(orgId: string): AppAuthValue {
  return {
    ...defaultAuthValue,
    clerkEnabled: false,
    orgId,
  };
}

function Probe({ onMount }: { onMount: () => void }) {
  useEffect(() => {
    onMount();
  }, [onMount]);
  return <div>Scoped page</div>;
}

describe('AppShell organization scope', () => {
  it('remounts the protected content subtree when the active organization changes', () => {
    let mounts = 0;
    const onMount = () => {
      mounts += 1;
    };

    const { rerender } = render(
      <ThemeProvider>
        <AppAuthContext.Provider value={authFor('org_1')}>
          <MemoryRouter initialEntries={['/']}>
            <Routes>
              <Route element={<AppShell />}>
                <Route index element={<Probe onMount={onMount} />} />
              </Route>
            </Routes>
          </MemoryRouter>
        </AppAuthContext.Provider>
      </ThemeProvider>,
    );

    expect(screen.getByText('Scoped page')).toBeInTheDocument();
    expect(mounts).toBe(1);

    rerender(
      <ThemeProvider>
        <AppAuthContext.Provider value={authFor('org_2')}>
          <MemoryRouter initialEntries={['/']}>
            <Routes>
              <Route element={<AppShell />}>
                <Route index element={<Probe onMount={onMount} />} />
              </Route>
            </Routes>
          </MemoryRouter>
        </AppAuthContext.Provider>
      </ThemeProvider>,
    );

    expect(mounts).toBe(2);
  });
});
