import { createContext, useContext } from 'react';
import type { ApiClientError } from '@/lib/api';
import { permissionsForRole } from '@/lib/auth/roles';
import type { MeResponse } from '@/types';

export interface ActiveOrganization {
  id: string;
  name: string | null;
}

export interface AppAuthValue {
  clerkEnabled: boolean;
  isLoaded: boolean;
  isSignedIn: boolean;
  userId: string | null;
  orgId: string | null;
  activeOrganization: ActiveOrganization | null;
  sessionStatus: string | null;
  me: MeResponse | null;
  meLoading: boolean;
  meError: ApiClientError | null;
  refreshMe: () => Promise<void>;
}

const LOCAL_ORGANIZATION_ID = 'local-organization';

const localMe: MeResponse = {
  user: {
    id: 'local-user',
    clerk_user_id: 'local-user',
    email: null,
    first_name: 'Local',
    last_name: 'Developer',
    image_url: null,
  },
  organization: {
    id: LOCAL_ORGANIZATION_ID,
    clerk_org_id: LOCAL_ORGANIZATION_ID,
    name: 'Local workspace',
    status: 'active',
    role: 'OWNER',
    permissions: permissionsForRole('OWNER'),
  },
};

export const defaultAuthValue: AppAuthValue = {
  clerkEnabled: false,
  isLoaded: true,
  isSignedIn: true,
  userId: 'local-user',
  orgId: LOCAL_ORGANIZATION_ID,
  activeOrganization: { id: LOCAL_ORGANIZATION_ID, name: 'Local workspace' },
  sessionStatus: null,
  me: localMe,
  meLoading: false,
  meError: null,
  refreshMe: async () => undefined,
};

export const AppAuthContext = createContext<AppAuthValue>(defaultAuthValue);

export function useAppAuth(): AppAuthValue {
  return useContext(AppAuthContext);
}
