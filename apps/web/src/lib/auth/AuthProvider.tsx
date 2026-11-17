import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { ClerkProvider, useAuth, useClerk, useOrganization } from '@clerk/react';
import { ApiClientError, getMe, setAuthTokenGetter, setUnauthorizedHandler } from '@/lib/api';
import {
  AppAuthContext,
  defaultAuthValue,
  type ActiveOrganization,
  type AppAuthValue,
} from '@/lib/auth/context';
import { shouldRedirectToSignIn, signInUrlFor } from '@/lib/auth/session';
import { clearRecentSearches, shouldClearSearchesForScopeChange, type SearchScope } from '@/lib/recentSearches';
import type { MeResponse } from '@/types';

export const CLERK_PUBLISHABLE_KEY = (
  import.meta.env.VITE_CLERK_PUBLISHABLE_KEY ?? ''
).trim();

export const clerkConfigured = CLERK_PUBLISHABLE_KEY.length > 0;
const authTestMode = import.meta.env.VITE_AUTH_TEST_MODE === 'true';

const CLERK_APPEARANCE = {
  variables: {
    colorPrimary: 'hsl(235, 90%, 32%)',
    borderRadius: '0.5rem',
    fontFamily: 'Inter, ui-sans-serif, system-ui, sans-serif',
  },
};

function toAuthError(reason: unknown): ApiClientError {
  if (reason instanceof ApiClientError) {
    return reason;
  }
  return new ApiClientError(
    0,
    reason instanceof Error ? reason.message : 'Organization access could not be verified.',
    'unknown_error',
  );
}

export function ClerkAuthBridge({ children }: { children: ReactNode }) {
  const { isLoaded, isSignedIn, userId, orgId, getToken } = useAuth();
  const { organization } = useOrganization();
  const activeOrganizationId = organization?.id ?? orgId ?? null;
  const clerk = useClerk();

  const [me, setMe] = useState<MeResponse | null>(null);
  const [meLoading, setMeLoading] = useState(true);
  const [meError, setMeError] = useState<ApiClientError | null>(null);
  const requestId = useRef(0);
  const scopeRef = useRef<SearchScope | null>(null);

  useEffect(() => {
    if (!isLoaded) {
      return;
    }
    setAuthTokenGetter((options) =>
      getToken({ ...options, organizationId: activeOrganizationId ?? undefined }),
    );
    return () => setAuthTokenGetter(null);
  }, [activeOrganizationId, getToken, isLoaded]);

  useEffect(() => {
    setUnauthorizedHandler(() => {
      const session = clerk.session;
      if (shouldRedirectToSignIn(session?.status, Boolean(session))) {
        const returnPath = `${window.location.pathname}${window.location.search}`;
        window.location.assign(signInUrlFor(returnPath));
      }
    });
    return () => setUnauthorizedHandler(null);
  }, [clerk]);

  const loadMe = useCallback(async () => {
    const id = requestId.current + 1;
    requestId.current = id;

    if (!isLoaded || !isSignedIn) {
      setMe(null);
      setMeLoading(false);
      setMeError(null);
      return;
    }

    setMe(null);
    setMeLoading(true);
    setMeError(null);

    try {
      if (activeOrganizationId) {
        try {
          await clerk.setActive({ organization: activeOrganizationId });
        } catch {}
      }
      const next = await getMe();
      if (requestId.current === id) {
        setMe(next);
        setMeLoading(false);
      }
    } catch (reason) {
      if (requestId.current === id) {
        setMe(null);
        setMeError(toAuthError(reason));
        setMeLoading(false);
      }
    }
  }, [activeOrganizationId, clerk, isLoaded, isSignedIn]);

  useEffect(() => {
    void loadMe();
  }, [loadMe]);

  useEffect(() => {
    if (!isLoaded) {
      return;
    }
    const nextScope: SearchScope | null =
      isSignedIn && userId ? { userId, orgId: activeOrganizationId } : null;
    if (shouldClearSearchesForScopeChange(scopeRef.current, nextScope)) {
      clearRecentSearches();
    }
    scopeRef.current = nextScope;
  }, [activeOrganizationId, isLoaded, isSignedIn, userId]);

  const refreshMe = useCallback(async () => {
    await loadMe();
  }, [loadMe]);

  const activeOrganization = useMemo<ActiveOrganization | null>(() => {
    if (organization) {
      return { id: organization.id, name: organization.name };
    }
    if (me?.organization) {
      return { id: me.organization.clerk_org_id, name: me.organization.name };
    }
    return null;
  }, [me?.organization, organization]);

  const value = useMemo<AppAuthValue>(
    () => ({
      clerkEnabled: true,
      isLoaded,
      isSignedIn: Boolean(isSignedIn),
      userId: userId ?? null,
      orgId: activeOrganizationId,
      activeOrganization,
      sessionStatus: clerk.session?.status ?? null,
      me,
      meLoading,
      meError,
      refreshMe,
    }),
    [
      activeOrganization,
      clerk.session?.status,
      isLoaded,
      isSignedIn,
      me,
      meError,
      meLoading,
      activeOrganizationId,
      refreshMe,
      userId,
    ],
  );

  return <AppAuthContext.Provider value={value}>{children}</AppAuthContext.Provider>;
}

function MissingClerkConfiguration() {
  return (
    <main className="flex min-h-screen items-center justify-center bg-background px-6">
      <div className="w-full max-w-md rounded-lg border border-border bg-card p-6">
        <h1 className="text-[22px] font-semibold tracking-tight">Authentication is not configured</h1>
        <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
          This build is missing VITE_CLERK_PUBLISHABLE_KEY. Configure the Clerk publishable key
          before deploying Reconly.
        </p>
      </div>
    </main>
  );
}

export function AuthProvider({ children }: { children: ReactNode }) {
  if (!clerkConfigured) {
    if (import.meta.env.PROD && !authTestMode) {
      return <MissingClerkConfiguration />;
    }
    return <AppAuthContext.Provider value={defaultAuthValue}>{children}</AppAuthContext.Provider>;
  }

  return (
    <ClerkProvider
      publishableKey={CLERK_PUBLISHABLE_KEY}
      afterSignOutUrl="/sign-in"
      appearance={CLERK_APPEARANCE}
    >
      <ClerkAuthBridge>{children}</ClerkAuthBridge>
    </ClerkProvider>
  );
}
