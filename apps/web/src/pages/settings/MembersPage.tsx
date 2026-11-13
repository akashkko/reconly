import { useCallback, useEffect, useMemo, useState } from 'react';
import { Loader2, ShieldCheck, UserPlus, Users } from 'lucide-react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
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
import { useAppAuth } from '@/lib/auth/context';
import {
  ASSIGNABLE_ROLES,
  ROLE_LABELS,
  ROLE_PERMISSIONS,
  hasPermission,
} from '@/lib/auth/roles';
import { formatDateTime } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import type {
  AppRole,
  OrganizationAuditEntry,
  OrganizationInvitation,
  OrganizationMember,
} from '@/types';

function displayName(member: {
  first_name: string | null;
  last_name: string | null;
  email: string | null;
}): string {
  const name = [member.first_name, member.last_name].filter(Boolean).join(' ').trim();
  return name || member.email || 'Unknown member';
}

function roleVariant(role: AppRole) {
  return role === 'OWNER' ? 'default' : role === 'ADMIN' ? 'info' : 'secondary';
}

export function MembersPage() {
  const { t } = useLanguage();
  const auth = useAppAuth();
  const organization = auth.me?.organization ?? null;
  const currentUserId = auth.me?.user.id ?? null;
  const currentRole: AppRole = organization?.role ?? 'VIEWER';
  const permissions = useMemo(() => organization?.permissions ?? [], [organization]);

  const canInvite = hasPermission(permissions, 'members.invite');
  const canRemove = hasPermission(permissions, 'members.remove');
  const canReadAudit = hasPermission(permissions, 'audit.read');
  const isOwner = currentRole === 'OWNER';

  const [members, setMembers] = useState<OrganizationMember[]>([]);
  const [invitations, setInvitations] = useState<OrganizationInvitation[]>([]);
  const [audit, setAudit] = useState<OrganizationAuditEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState('');
  const [actionError, setActionError] = useState('');
  const [notice, setNotice] = useState('');
  const [email, setEmail] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const [nextMembers, nextInvitations, nextAudit] = await Promise.all([
        listOrganizationMembers(),
        listOrganizationInvitations(),
        canReadAudit ? listOrganizationAudit() : Promise.resolve([]),
      ]);
      setMembers(Array.isArray(nextMembers) ? nextMembers : []);
      setInvitations(Array.isArray(nextInvitations) ? nextInvitations : []);
      setAudit(Array.isArray(nextAudit) ? nextAudit : []);
    } catch (reason) {
      setError(
        reason instanceof Error ? reason.message : t('The member directory could not be loaded.'),
      );
    } finally {
      setLoading(false);
    }
  }, [canReadAudit, t]);

  useEffect(() => {
    void load();
  }, [load]);

  const runAction = async (key: string, action: () => Promise<void>) => {
    setActionError('');
    setNotice('');
    setBusy(key);
    try {
      await action();
      await load();
    } catch (reason) {
      setActionError(
        reason instanceof Error ? reason.message : t('The action could not be completed.'),
      );
    } finally {
      setBusy(null);
    }
  };

  const sendInvitation = async () => {
    const address = email.trim();
    if (!address || !address.includes('@')) {
      setActionError(t('Enter a valid email address.'));
      return;
    }
    await runAction('invite', async () => {
      await inviteOrganizationMember(address);
      setEmail('');
      setNotice(t('Invitation sent.'));
    });
  };

  const handleRoleChange = async (membershipId: string, role: string) => {
    await runAction(`role-${membershipId}`, async () => {
      await updateOrganizationMemberRole(membershipId, role);
      setNotice(t('Role updated.'));
    });
  };

  const handleRemove = async (member: OrganizationMember) => {
    await runAction(`remove-${member.membership_id}`, async () => {
      await removeOrganizationMember(member.membership_id);
      setNotice(t('Member removed.'));
    });
  };

  const handleTransfer = async (member: OrganizationMember) => {
    const name = displayName(member);
    const confirmed = window.confirm(
      t(
        'Transfer ownership to {name}? You will become an admin and cannot undo this from here.',
        { name },
      ),
    );
    if (!confirmed) {
      return;
    }
    await runAction(`transfer-${member.membership_id}`, async () => {
      await transferOrganizationOwnership(member.membership_id);
      setNotice(t('Ownership transferred.'));
    });
  };

  const handleRevoke = async (invitation: OrganizationInvitation) => {
    await runAction(`revoke-${invitation.id}`, async () => {
      await revokeOrganizationInvitation(invitation.id);
      setNotice(t('Invitation revoked.'));
    });
  };

  return (
    <div className="space-y-7">
      <div>
        <h1 className="text-[26px] font-semibold leading-tight tracking-tight">{t('Members')}</h1>
        <p className="mt-1.5 max-w-2xl text-[13px] leading-relaxed text-muted-foreground">
          {t(
            'Manage who can access this organization. Identity and sign-in are provided by Clerk; Reconly roles control financial permissions.',
          )}
        </p>
      </div>

      {error ? (
        <Alert variant="destructive">
          <AlertTitle>{t('Could not load members')}</AlertTitle>
          <AlertDescription>
            <p>{error}</p>
            <Button variant="outline" size="sm" className="mt-3" onClick={() => void load()}>
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {actionError ? (
        <Alert variant="destructive">
          <AlertTitle>{t('Action failed')}</AlertTitle>
          <AlertDescription>{actionError}</AlertDescription>
        </Alert>
      ) : null}

      {notice ? (
        <Alert>
          <AlertTitle>{notice}</AlertTitle>
        </Alert>
      ) : null}

      {canInvite ? (
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-[14px]">
              <UserPlus aria-hidden="true" className="h-4 w-4 text-muted-foreground" />
              {t('Invite a member')}
            </CardTitle>
            <CardDescription>
              {t('Clerk sends the invitation. The member joins with the Viewer app role by default.')}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form
              className="flex flex-col gap-2 sm:flex-row sm:items-end"
              onSubmit={(event) => {
                event.preventDefault();
                void sendInvitation();
              }}
            >
              <div className="flex-1 space-y-1.5">
                <Label htmlFor="invite-email" className="text-[11px] text-muted-foreground">
                  {t('Invite by email')}
                </Label>
                <Input
                  id="invite-email"
                  type="email"
                  value={email}
                  onChange={(event) => setEmail(event.target.value)}
                  placeholder="name@company.com"
                  autoComplete="email"
                />
              </div>
              <Button type="submit" disabled={busy === 'invite'}>
                {busy === 'invite' ? <Loader2 aria-hidden="true" className="h-3.5 w-3.5 animate-spin" /> : null}
                {t('Send invitation')}
              </Button>
            </form>
          </CardContent>
        </Card>
      ) : null}

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-[14px]">
            <Users aria-hidden="true" className="h-4 w-4 text-muted-foreground" />
            {t('Organization members')}
          </CardTitle>
          <CardDescription>
            {t('Fixed app roles. Financial permissions follow the backend role defaults.')}
          </CardDescription>
        </CardHeader>
        <CardContent>
          {loading ? (
            <div className="space-y-2">
              <Skeleton className="h-10 w-full" />
              <Skeleton className="h-10 w-full" />
              <Skeleton className="h-10 w-full" />
            </div>
          ) : members.length === 0 ? (
            <p className="text-[12px] text-muted-foreground">{t('No members yet.')}</p>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>{t('Member')}</TableHead>
                  <TableHead>{t('Role')}</TableHead>
                  <TableHead>{t('Status')}</TableHead>
                  <TableHead className="text-right">{t('Actions')}</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {members.map((member) => {
                  const name = displayName(member);
                  const isSelf = currentUserId !== null && member.user_id === currentUserId;
                  const canEditRole =
                    isOwner && member.role !== 'OWNER' && member.user_id !== currentUserId;
                  const canRemoveMember =
                    canRemove && member.role !== 'OWNER' && member.user_id !== currentUserId;
                  return (
                    <TableRow key={member.membership_id}>
                      <TableCell>
                        <div className="flex items-center gap-2.5">
                          {member.image_url ? (
                            <img
                              src={member.image_url}
                              alt=""
                              className="h-7 w-7 rounded-full object-cover"
                            />
                          ) : (
                            <span className="flex h-7 w-7 items-center justify-center rounded-full bg-secondary text-[11px] font-medium text-muted-foreground">
                              {name.slice(0, 1).toUpperCase()}
                            </span>
                          )}
                          <div className="min-w-0">
                            <p className="truncate text-[12px] font-medium">
                              {name}
                              {isSelf ? ` (${t('you')})` : ''}
                            </p>
                            {member.email && member.email !== name ? (
                              <p className="truncate text-[11px] text-muted-foreground">
                                {member.email}
                              </p>
                            ) : null}
                          </div>
                        </div>
                      </TableCell>
                      <TableCell>
                        {canEditRole ? (
                          <Select
                            aria-label={t('Role for {name}', { name })}
                            value={member.role}
                            disabled={busy === `role-${member.membership_id}`}
                            onChange={(event) => {
                              void handleRoleChange(member.membership_id, event.target.value);
                            }}
                          >
                            {ASSIGNABLE_ROLES.map((role) => (
                              <option key={role} value={role}>
                                {t(ROLE_LABELS[role])}
                              </option>
                            ))}
                          </Select>
                        ) : (
                          <Badge variant={roleVariant(member.role)}>{t(ROLE_LABELS[member.role])}</Badge>
                        )}
                      </TableCell>
                      <TableCell>
                        <span className="text-[11px] capitalize text-muted-foreground">
                          {member.status}
                        </span>
                      </TableCell>
                      <TableCell className="text-right">
                        <div className="flex flex-wrap justify-end gap-1.5">
                          {isOwner && canEditRole ? (
                            <Button
                              variant="outline"
                              size="sm"
                              disabled={busy === `transfer-${member.membership_id}`}
                              aria-label={t('Transfer ownership to {name}', { name })}
                              onClick={() => void handleTransfer(member)}
                            >
                              {t('Make owner')}
                            </Button>
                          ) : null}
                          {canRemoveMember ? (
                            <Button
                              variant="ghost"
                              size="sm"
                              className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                              disabled={busy === `remove-${member.membership_id}`}
                              aria-label={t('Remove {name}', { name })}
                              onClick={() => void handleRemove(member)}
                            >
                              {t('Remove')}
                            </Button>
                          ) : null}
                        </div>
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-[14px]">{t('Pending invitations')}</CardTitle>
          <CardDescription>
            {t('Invitations are managed by Clerk and expire according to your Clerk settings.')}
          </CardDescription>
        </CardHeader>
        <CardContent>
          {loading ? (
            <Skeleton className="h-9 w-full" />
          ) : invitations.length === 0 ? (
            <p className="text-[12px] text-muted-foreground">{t('No pending invitations.')}</p>
          ) : (
            <ul className="divide-y divide-border/70">
              {invitations.map((invitation) => {
                const address = invitation.email_address ?? invitation.id;
                return (
                  <li
                    key={invitation.id}
                    className="flex flex-wrap items-center justify-between gap-2 py-2.5"
                  >
                    <div>
                      <p className="text-[12px] font-medium">{address}</p>
                      <p className="text-[11px] text-muted-foreground">
                        {invitation.status ?? t('pending')}
                        {invitation.created_at ? ` · ${formatDateTime(invitation.created_at)}` : ''}
                      </p>
                    </div>
                    {canInvite ? (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={busy === `revoke-${invitation.id}`}
                        aria-label={t('Revoke invitation for {email}', { email: address })}
                        onClick={() => void handleRevoke(invitation)}
                      >
                        {t('Revoke')}
                      </Button>
                    ) : null}
                  </li>
                );
              })}
            </ul>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-[14px]">
            <ShieldCheck aria-hidden="true" className="h-4 w-4 text-muted-foreground" />
            {t('Fixed role defaults')}
          </CardTitle>
          <CardDescription>
            {t('Role permissions are fixed in this release. There is no custom permission editor.')}
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
            {(Object.keys(ROLE_LABELS) as AppRole[]).map((role) => (
              <div key={role} className="rounded-md border border-border bg-secondary/20 px-3 py-2.5">
                <p className="text-[12px] font-medium">{t(ROLE_LABELS[role])}</p>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  {t('{count} permissions', { count: ROLE_PERMISSIONS[role].length })}
                </p>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

      {canReadAudit ? (
        <Card>
          <CardHeader>
            <CardTitle className="text-[14px]">{t('Audit log')}</CardTitle>
            <CardDescription>
              {t('Recent organization administration events. Audit records are read-only.')}
            </CardDescription>
          </CardHeader>
          <CardContent>
            {loading ? (
              <Skeleton className="h-9 w-full" />
            ) : audit.length === 0 ? (
              <p className="text-[12px] text-muted-foreground">{t('No audit events yet.')}</p>
            ) : (
              <ul className="divide-y divide-border/70">
                {audit.slice(0, 20).map((entry) => (
                  <li key={entry.id} className="flex flex-wrap items-baseline justify-between gap-2 py-2">
                    <div>
                      <p className="font-mono text-[12px]">{entry.action}</p>
                      <p className="text-[11px] text-muted-foreground">
                        {[entry.actor_role, entry.target_type, entry.target_id]
                          .filter(Boolean)
                          .join(' · ')}
                      </p>
                    </div>
                    <span className="text-[11px] text-muted-foreground">
                      {formatDateTime(entry.created_at)}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </CardContent>
        </Card>
      ) : null}
    </div>
  );
}
