import { render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { RequireAuth, RequireOrganization, RequirePermission } from '@/components/auth/RouteGuards';
import { ApiClientError } from '@/lib/api';
import { AppAuthContext, defaultAuthValue, type AppAuthValue } from '@/lib/auth/context';
import type { MeResponse } from '@/types';

function authValue(overrides: Partial<AppAuthValue>): AppAuthValue {
  return { ...defaultAuthValue, ...overrides };
}

function SignInProbe() {
  const location = useLocation();
  const redirect = new URLSearchParams(location.search).get('redirect_url');
  return <div>Sign in page {redirect}</div>;
}

const signedIn = authValue({
  clerkEnabled: true,
  isLoaded: true,
  isSignedIn: true,
  userId: 'user_1',
  orgId: 'org_1',
});

const provisionedMe: MeResponse = {
  user: {
    id: 'local-user',
    clerk_user_id: 'user_1',
    email: 'owner@example.com',
    first_name: 'Ada',
    last_name: null,
    image_url: null,
  },
  organization: {
    id: 'local-org',
    clerk_org_id: 'org_1',
    name: 'Acme',
    status: 'active',
    role: 'OWNER',
    permissions: ['members.read', 'members.invite', 'roles.manage'],
  },
};

function renderGuard(value: AppAuthValue, path: string, guard: 'auth' | 'organization') {
  return render(
    <AppAuthContext.Provider value={value}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/sign-in" element={<SignInProbe />} />
          <Route path="/onboarding/organization" element={<div>Onboarding</div>} />
          <Route path="/access-denied" element={<div>Access denied</div>} />
          <Route
            path="*"
            element={
              guard === 'auth' ? (
                <RequireAuth>
                  <div>Protected content</div>
                </RequireAuth>
              ) : (
                <RequireOrganization>
                  <div>Protected content</div>
                </RequireOrganization>
              )
            }
          />
        </Routes>
      </MemoryRouter>
    </AppAuthContext.Provider>,
  );
}
function renderPermissionGuard(value: AppAuthValue, permission = 'imports.create') {
  return render(
    <AppAuthContext.Provider value={value}>
      <MemoryRouter initialEntries={['/reconciliations/new']}>
        <Routes>
          <Route path="/access-denied" element={<div>Access denied</div>} />
          <Route
            path="*"
            element={
              <RequirePermission permission={permission}>
                <div>Protected content</div>
              </RequirePermission>
            }
          />
        </Routes>
      </MemoryRouter>
    </AppAuthContext.Provider>,
  );
}
describe('RequireAuth', () => {
  it('renders for a signed-in user', () => {
    renderGuard(signedIn, '/reconciliations/abc?tab=1', 'auth');
    expect(screen.getByText('Protected content')).toBeInTheDocument();
  });

  it('waits for Clerk to load the session', () => {
    renderGuard(
      authValue({ clerkEnabled: true, isLoaded: false, isSignedIn: false }),
      '/reconciliations',
      'auth',
    );
    expect(screen.getByRole('status')).toHaveTextContent(/loading your workspace/i);
  });

  it('redirects a signed-out user to sign-in with a return path', () => {
    renderGuard(
      authValue({ clerkEnabled: true, isLoaded: true, isSignedIn: false, userId: null }),
      '/reconciliations/abc?tab=1',
      'auth',
    );
    expect(screen.getByText('Sign in page /reconciliations/abc?tab=1')).toBeInTheDocument();
  });

  it('allows the local fallback when Clerk is not configured', () => {
    renderGuard(
      authValue({ clerkEnabled: false, isLoaded: true, isSignedIn: false }),
      '/reconciliations',
      'auth',
    );
    expect(screen.getByText('Protected content')).toBeInTheDocument();
  });
});

describe('RequireOrganization', () => {
  it('redirects to onboarding when there is no active organization', () => {
    renderGuard(authValue({ ...signedIn, orgId: null }), '/reconciliations', 'organization');
    expect(screen.getByText('Onboarding')).toBeInTheDocument();
  });

  it('waits while the local membership is verified', () => {
    renderGuard(authValue({ ...signedIn, meLoading: true, me: null }), '/', 'organization');
    expect(screen.getByRole('status')).toHaveTextContent(/checking your organization access/i);
  });

  it('redirects to access denied for a 403 organization lookup', () => {
    renderGuard(
      authValue({
        ...signedIn,
        meError: new ApiClientError(403, 'No access.', 'forbidden'),
      }),
      '/',
      'organization',
    );
    expect(screen.getByText('Access denied')).toBeInTheDocument();
  });

  it('redirects to onboarding while membership provisioning is pending', () => {
    const pendingMe: MeResponse = {
      ...provisionedMe,
      organization: {
        ...provisionedMe.organization!,
        role: null,
        permissions: [],
      },
    };
    renderGuard(
      authValue({ ...signedIn, me: pendingMe, meLoading: false, meError: null }),
      '/',
      'organization',
    );
    expect(screen.getByText('Onboarding')).toBeInTheDocument();
  });

  it('renders the protected tree for an active membership', () => {
    renderGuard(
      authValue({ ...signedIn, me: provisionedMe, meLoading: false, meError: null }),
      '/',
      'organization',
    );
    expect(screen.getByText('Protected content')).toBeInTheDocument();
  });
});

describe('RequirePermission', () => {
  it('renders when the active role has the required permission', () => {
    renderPermissionGuard(
      authValue({
        ...signedIn,
        me: {
          ...provisionedMe,
          organization: { ...provisionedMe.organization!, permissions: ['imports.create'] },
        },
        meLoading: false,
        meError: null,
      }),
    );
    expect(screen.getByText('Protected content')).toBeInTheDocument();
  });

  it('redirects to access denied when the role lacks the permission', () => {
    renderPermissionGuard(
      authValue({
        ...signedIn,
        me: {
          ...provisionedMe,
          organization: { ...provisionedMe.organization!, permissions: ['imports.read'] },
        },
        meLoading: false,
        meError: null,
      }),
    );
    expect(screen.getByText('Access denied')).toBeInTheDocument();
  });

  it('waits while the local membership is verified', () => {
    renderPermissionGuard(authValue({ ...signedIn, meLoading: true, me: null }));
    expect(screen.getByRole('status')).toHaveTextContent(/checking your permissions/i);
  });

  it('allows the local fallback when Clerk is not configured', () => {
    renderPermissionGuard(authValue({ ...defaultAuthValue, clerkEnabled: false }));
    expect(screen.getByText('Protected content')).toBeInTheDocument();
  });
});