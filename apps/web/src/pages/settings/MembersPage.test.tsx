import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MembersPage } from '@/pages/settings/MembersPage';
import {
  inviteOrganizationMember,
  listOrganizationAudit,
  listOrganizationInvitations,
  listOrganizationMembers,
  removeOrganizationMember,
  revokeOrganizationInvitation,
  transferOrganizationOwnership,
  updateOrganizationMemberRole,
} from '@/lib/api';
import { AppAuthContext, defaultAuthValue, type AppAuthValue } from '@/lib/auth/context';
import { permissionsForRole } from '@/lib/auth/roles';
import type { AppRole, MeResponse, OrganizationMember } from '@/types';

vi.mock('@/lib/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/api')>();
  return {
    ...actual,
    listOrganizationMembers: vi.fn(),
    listOrganizationInvitations: vi.fn(),
    listOrganizationAudit: vi.fn(),
    inviteOrganizationMember: vi.fn(),
    revokeOrganizationInvitation: vi.fn(),
    removeOrganizationMember: vi.fn(),
    updateOrganizationMemberRole: vi.fn(),
    transferOrganizationOwnership: vi.fn(),
  };
});

const members: OrganizationMember[] = [
  {
    membership_id: 'm1',
    user_id: 'u1',
    clerk_user_id: 'user_owner',
    email: 'owner@example.com',
    first_name: 'Ada',
    last_name: 'Lovelace',
    image_url: null,
    role: 'OWNER',
    status: 'active',
    created_at: '2026-11-01T10:00:00Z',
  },
  {
    membership_id: 'm2',
    user_id: 'u2',
    clerk_user_id: 'user_admin',
    email: 'admin@example.com',
    first_name: 'Grace',
    last_name: 'Hopper',
    image_url: null,
    role: 'ADMIN',
    status: 'active',
    created_at: '2026-11-02T10:00:00Z',
  },
  {
    membership_id: 'm3',
    user_id: 'u3',
    clerk_user_id: 'user_viewer',
    email: 'viewer@example.com',
    first_name: 'Katherine',
    last_name: 'Johnson',
    image_url: null,
    role: 'VIEWER',
    status: 'active',
    created_at: '2026-11-03T10:00:00Z',
  },
];

const invitations = [
  {
    id: 'inv_1',
    email_address: 'pending@example.com',
    status: 'pending',
    created_at: '2026-11-10T10:00:00Z',
  },
];

const auditEntries = [
  {
    id: 'audit-1',
    actor_clerk_user_id: 'user_owner',
    actor_role: 'OWNER',
    action: 'member.invited',
    target_type: 'invitation',
    target_id: 'inv_1',
    metadata: {},
    created_at: '2026-11-10T10:00:00Z',
  },
];

function meFor(role: AppRole): MeResponse {
  return {
    user: {
      id: 'u1',
      clerk_user_id: 'user_owner',
      email: 'owner@example.com',
      first_name: 'Ada',
      last_name: 'Lovelace',
      image_url: null,
    },
    organization: {
      id: 'org-local',
      clerk_org_id: 'org_1',
      name: 'Acme',
      status: 'active',
      role,
      permissions: permissionsForRole(role),
    },
  };
}

function authValue(role: AppRole): AppAuthValue {
  return {
    ...defaultAuthValue,
    clerkEnabled: true,
    userId: 'u1',
    orgId: 'org_1',
    me: meFor(role),
    meLoading: false,
    meError: null,
  };
}

function renderMembers(role: AppRole) {
  return render(
    <AppAuthContext.Provider value={authValue(role)}>
      <MemoryRouter>
        <MembersPage />
      </MemoryRouter>
    </AppAuthContext.Provider>,
  );
}

beforeEach(() => {
  vi.mocked(listOrganizationMembers).mockReset().mockResolvedValue(members);
  vi.mocked(listOrganizationInvitations).mockReset().mockResolvedValue(invitations);
  vi.mocked(listOrganizationAudit).mockReset().mockResolvedValue(auditEntries);
  vi.mocked(inviteOrganizationMember).mockReset().mockResolvedValue({
    id: 'inv_2',
    email_address: 'new@example.com',
    status: 'pending',
  });
  vi.mocked(revokeOrganizationInvitation).mockReset().mockResolvedValue(undefined);
  vi.mocked(removeOrganizationMember).mockReset().mockResolvedValue(undefined);
  vi.mocked(updateOrganizationMemberRole).mockReset().mockResolvedValue({
    id: 'm2',
    role: 'FINANCE_MANAGER',
  });
  vi.mocked(transferOrganizationOwnership).mockReset().mockResolvedValue({
    owner_membership_id: 'm2',
  });
  vi.spyOn(window, 'confirm').mockReturnValue(true);
});

describe('members page permission gating', () => {
  it('shows members and role defaults to a viewer without administrative controls', async () => {
    renderMembers('VIEWER');

    expect(await screen.findByText(/Ada Lovelace/)).toBeInTheDocument();
    expect(screen.getByText(/Grace Hopper/)).toBeInTheDocument();
    expect(screen.getByText(/fixed role defaults/i)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /send invitation/i })).not.toBeInTheDocument();
    expect(screen.queryByLabelText(/role for/i)).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /remove/i })).not.toBeInTheDocument();
    expect(
      screen.queryByRole('button', { name: /transfer ownership/i }),
    ).not.toBeInTheDocument();
  });

  it('lets an admin invite and remove members but not change roles or transfer ownership', async () => {
    renderMembers('ADMIN');

    expect(await screen.findByLabelText(/invite by email/i)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /send invitation/i })).toBeInTheDocument();
    expect(
      screen.getByRole('button', { name: /remove katherine johnson/i }),
    ).toBeInTheDocument();
    expect(screen.queryByLabelText(/role for/i)).not.toBeInTheDocument();
    expect(
      screen.queryByRole('button', { name: /transfer ownership/i }),
    ).not.toBeInTheDocument();
  });

  it('lets the owner assign app roles and transfer ownership', async () => {
    renderMembers('OWNER');

    expect(await screen.findByLabelText(/role for grace hopper/i)).toBeInTheDocument();
    expect(
      screen.getByRole('button', { name: /transfer ownership to grace hopper/i }),
    ).toBeInTheDocument();
    expect(
      screen.queryByLabelText(/role for ada lovelace/i),
    ).not.toBeInTheDocument();
  });

  it('loads the audit log for an owner', async () => {
    renderMembers('OWNER');

    expect(await screen.findByText('member.invited')).toBeInTheDocument();
    expect(vi.mocked(listOrganizationAudit)).toHaveBeenCalled();
  });
});

describe('members page actions', () => {
  it('invites a member by email', async () => {
    const user = userEvent.setup();
    renderMembers('OWNER');

    const input = await screen.findByLabelText(/invite by email/i);
    await user.type(input, 'new@example.com');
    await user.click(screen.getByRole('button', { name: /send invitation/i }));

    await waitFor(() => {
      expect(vi.mocked(inviteOrganizationMember)).toHaveBeenCalledWith('new@example.com');
    });
  });

  it('changes a member role', async () => {
    const user = userEvent.setup();
    renderMembers('OWNER');

    const select = await screen.findByLabelText(/role for grace hopper/i);
    await user.selectOptions(select, 'FINANCE_MANAGER');

    await waitFor(() => {
      expect(vi.mocked(updateOrganizationMemberRole)).toHaveBeenCalledWith(
        'm2',
        'FINANCE_MANAGER',
      );
    });
  });

  it('removes a non-owner member', async () => {
    const user = userEvent.setup();
    renderMembers('OWNER');

    await user.click(
      await screen.findByRole('button', { name: /remove katherine johnson/i }),
    );

    await waitFor(() => {
      expect(vi.mocked(removeOrganizationMember)).toHaveBeenCalledWith('m3');
    });
  });

  it('transfers ownership after confirmation', async () => {
    const user = userEvent.setup();
    renderMembers('OWNER');

    await user.click(
      await screen.findByRole('button', { name: /transfer ownership to grace hopper/i }),
    );

    expect(window.confirm).toHaveBeenCalled();
    await waitFor(() => {
      expect(vi.mocked(transferOrganizationOwnership)).toHaveBeenCalledWith('m2');
    });
  });

  it('revokes a pending invitation', async () => {
    const user = userEvent.setup();
    renderMembers('OWNER');

    await user.click(
      await screen.findByRole('button', { name: /revoke invitation for pending@example.com/i }),
    );

    await waitFor(() => {
      expect(vi.mocked(revokeOrganizationInvitation)).toHaveBeenCalledWith('inv_1');
    });
  });
});
