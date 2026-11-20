import type { ReactNode } from 'react';
import { Navigate, useLocation } from 'react-router-dom';
import { useAppAuth } from '@/lib/auth/context';
import { hasPermission } from '@/lib/auth/roles';

function AuthLoading({ label }: { label: string }) {
  return (
    <div
      role="status"
      aria-live="polite"
      className="flex min-h-[60vh] items-center justify-center px-6"
    >
      <div className="flex items-center gap-3 text-[13px] text-muted-foreground">
        <span
          aria-hidden="true"
          className="h-4 w-4 animate-spin rounded-full border-2 border-border border-t-primary"
        />
        {label}
      </div>
    </div>
  );
}

export function RequireAuth({ children }: { children: ReactNode }) {
  const auth = useAppAuth();
  const location = useLocation();

  if (!auth.clerkEnabled) {
    return <>{children}</>;
  }

  if (!auth.isLoaded) {
    return <AuthLoading label="Loading your workspace…" />;
  }

  if (!auth.isSignedIn) {
    const returnPath = `${location.pathname}${location.search}${location.hash}`;
    const target = returnPath && returnPath !== '/' ? `?redirect_url=${encodeURIComponent(returnPath)}` : '';
    return <Navigate to={`/sign-in${target}`} replace />;
  }

  return <>{children}</>;
}

export function RequireOrganization({ children }: { children: ReactNode }) {
  const auth = useAppAuth();

  if (!auth.clerkEnabled) {
    return <>{children}</>;
  }

  if (!auth.orgId) {
    return <Navigate to="/onboarding/organization" replace />;
  }

  if (auth.meLoading || (!auth.me && !auth.meError)) {
    return <AuthLoading label="Checking your organization access…" />;
  }

  if (auth.meError) {
    if (auth.meError.status === 403) {
      return <Navigate to="/access-denied" replace />;
    }
    return (
      <div className="flex min-h-[60vh] items-center justify-center px-6">
        <div className="max-w-md rounded-lg border border-border bg-card p-6 text-center">
          <h1 className="text-[18px] font-semibold tracking-tight">
            Could not verify organization access
          </h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
            {auth.meError.message}
          </p>
          <button
            type="button"
            className="mt-5 inline-flex h-9 items-center justify-center rounded-md bg-primary px-4 text-[13px] font-medium text-primary-foreground transition-colors hover:bg-primary/90"
            onClick={() => {
              void auth.refreshMe();
            }}
          >
            Try again
          </button>
        </div>
      </div>
    );
  }

  if (
    !auth.me?.organization ||
    auth.me.organization.status !== 'active' ||
    !auth.me.organization.role
  ) {
    return <Navigate to="/onboarding/organization" replace />;
  }

  return <>{children}</>;
}

export function RequirePermission({
  permission,
  children,
}: {
  permission: string;
  children: ReactNode;
}) {
  const auth = useAppAuth();

  if (!auth.clerkEnabled) {
    return <>{children}</>;
  }

  if (auth.meLoading || (!auth.me && !auth.meError)) {
    return <AuthLoading label="Checking your permissions..." />;
  }

  if (!hasPermission(auth.me?.organization?.permissions ?? [], permission)) {
    return <Navigate to="/access-denied" replace />;
  }

  return <>{children}</>;
}
