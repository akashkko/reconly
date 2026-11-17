import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { OrganizationOnboardingPage } from '@/pages/onboarding/OrganizationOnboardingPage';
import { ApiClientError, getMe, provisionOwner } from '@/lib/api';
import { AppAuthContext, defaultAuthValue, type AppAuthValue } from '@/lib/auth/context';
import type { MeResponse } from '@/types';

vi.mock('@clerk/react', () => ({
  CreateOrganization: (props: { afterCreateOrganizationUrl?: string }) => (
    <div data-testid="create-organization" data-after={props.afterCreateOrganizationUrl} />
  ),
}));

vi.mock('@/lib/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/api')>();
  return {
    ...actual,
    getMe: vi.fn(),
    provisionOwner: vi.fn(),
  };
});

const provisionedMe: MeResponse = {
  user: {
    id: 'user-1',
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
    permissions: ['roles.manage'],
  },
};

function authValue(overrides: Partial<AppAuthValue>): AppAuthValue {
  return {
    ...defaultAuthValue,
    clerkEnabled: true,
    isLoaded: true,
    isSignedIn: true,
    userId: 'user_1',
    orgId: 'org_1',
    activeOrganization: { id: 'org_1', name: 'Acme' },
    me: null,
    meLoading: false,
    meError: null,
    refreshMe: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  };
}

function renderOnboarding(value: AppAuthValue) {
  return render(
    <AppAuthContext.Provider value={value}>
      <MemoryRouter initialEntries={['/onboarding/organization']}>
        <Routes>
          <Route path="/onboarding/organization" element={<OrganizationOnboardingPage />} />
          <Route path="/" element={<div>Workspace home</div>} />
          <Route path="/access-denied" element={<div>Access denied page</div>} />
        </Routes>
      </MemoryRouter>
    </AppAuthContext.Provider>,
  );
}

beforeEach(() => {
  vi.mocked(getMe).mockReset();
  vi.mocked(provisionOwner).mockReset();
});

describe('organization onboarding', () => {
  it('offers Clerk organization creation when no organization is active', () => {
    renderOnboarding(authValue({ orgId: null, activeOrganization: null }));

    expect(screen.getByTestId('create-organization')).toHaveAttribute(
      'data-after',
      '/onboarding/organization',
    );
    expect(screen.getByRole('heading', { name: /create your organization/i })).toBeInTheDocument();
  });

  it('provisions the creator, reloads /me and enters the workspace', async () => {
    vi.mocked(provisionOwner).mockResolvedValue(provisionedMe);
    vi.mocked(getMe).mockResolvedValue(provisionedMe);
    const value = authValue({});

    renderOnboarding(value);

    await waitFor(() => {
      expect(vi.mocked(provisionOwner)).toHaveBeenCalledWith('org_1');
    });
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
    await waitFor(() => {
      expect(screen.getByText('Workspace home')).toBeInTheDocument();
    });
    expect(value.refreshMe).toHaveBeenCalled();
  });

  it('shows the pending-owner state when provisioning has not produced a role yet', async () => {
    vi.mocked(provisionOwner).mockResolvedValue({
      ...provisionedMe,
      organization: { ...provisionedMe.organization!, role: null, permissions: [] },
    });
    vi.mocked(getMe).mockResolvedValue({
      ...provisionedMe,
      organization: { ...provisionedMe.organization!, role: null, permissions: [] },
    });

    renderOnboarding(authValue({}));

    expect(
      await screen.findByRole('heading', { name: /membership is being set up/i }),
    ).toBeInTheDocument();
    expect(screen.queryByText('Workspace home')).not.toBeInTheDocument();
  });

  it('shows access denied guidance when the caller is not the organization creator', async () => {
    vi.mocked(provisionOwner).mockRejectedValue(
      new ApiClientError(
        403,
        'Only the organization creator can provision the owner.',
        'owner_provisioning_forbidden',
      ),
    );

    renderOnboarding(authValue({}));

    expect(
      await screen.findByRole('heading', { name: /owner provisioning is not available/i }),
    ).toBeInTheDocument();
    const link = screen.getByRole('link', { name: /access denied/i });
    expect(link).toHaveAttribute('href', '/access-denied');
  });

  it('recovers from an already-provisioned organization by loading the existing role', async () => {
    const user = userEvent.setup();
    vi.mocked(provisionOwner).mockRejectedValue(
      new ApiClientError(
        409,
        'This organization already has an owner.',
        'organization_already_provisioned',
      ),
    );
    vi.mocked(getMe).mockResolvedValueOnce({
      ...provisionedMe,
      organization: { ...provisionedMe.organization!, role: null, permissions: [] },
    });
    vi.mocked(getMe).mockResolvedValue(provisionedMe);

    renderOnboarding(authValue({}));

    await screen.findByRole('button', { name: /check again/i });
    await user.click(screen.getByRole('button', { name: /check again/i }));

    await waitFor(() => {
      expect(screen.getByText('Workspace home')).toBeInTheDocument();
    });
  });
});
