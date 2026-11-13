import type { AppRole } from '@/types';

export const ALL_PERMISSIONS = [
  'organization.read',
  'organization.update',
  'members.read',
  'members.invite',
  'members.remove',
  'roles.manage',
  'audit.read',
  'imports.read',
  'imports.create',
  'templates.manage',
  'reconciliations.read',
  'reconciliations.create',
  'exceptions.read',
  'exceptions.investigate',
  'exceptions.resolve',
  'exceptions.escalate',
  'reports.read',
  'analytics.read',
  'reports.export',
] as const;

export type Permission = (typeof ALL_PERMISSIONS)[number];

const FINANCE_PERMISSIONS: Permission[] = [
  'organization.read',
  'members.read',
  'imports.read',
  'reconciliations.read',
  'exceptions.read',
  'exceptions.investigate',
  'exceptions.resolve',
  'exceptions.escalate',
  'reports.read',
  'analytics.read',
  'reports.export',
];

const EXECUTIVE_PERMISSIONS: Permission[] = [
  'organization.read',
  'imports.read',
  'imports.create',
  'templates.manage',
  'reconciliations.read',
  'reconciliations.create',
  'exceptions.read',
  'exceptions.investigate',
  'reports.read',
  'analytics.read',
];

const VIEWER_PERMISSIONS: Permission[] = [
  'organization.read',
  'imports.read',
  'reconciliations.read',
  'exceptions.read',
  'reports.read',
  'analytics.read',
];

export const ROLE_PERMISSIONS: Record<AppRole, Permission[]> = {
  OWNER: [...ALL_PERMISSIONS],
  ADMIN: ALL_PERMISSIONS.filter((permission) => permission !== 'roles.manage'),
  FINANCE_MANAGER: FINANCE_PERMISSIONS,
  FINANCE_EXECUTIVE: EXECUTIVE_PERMISSIONS,
  VIEWER: VIEWER_PERMISSIONS,
};

export function permissionsForRole(role: AppRole): string[] {
  return [...ROLE_PERMISSIONS[role]];
}

export function hasPermission(permissions: string[], permission: string): boolean {
  return permissions.includes(permission);
}

export const ASSIGNABLE_ROLES: AppRole[] = [
  'ADMIN',
  'FINANCE_MANAGER',
  'FINANCE_EXECUTIVE',
  'VIEWER',
];

export const ROLE_LABELS: Record<AppRole, string> = {
  OWNER: 'Owner',
  ADMIN: 'Admin',
  FINANCE_MANAGER: 'Finance manager',
  FINANCE_EXECUTIVE: 'Finance executive',
  VIEWER: 'Viewer',
};
