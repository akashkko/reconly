export type SessionStatus = 'active' | 'pending' | 'expired' | 'ended' | 'removed' | string;

export function shouldRedirectToSignIn(
  status: SessionStatus | null | undefined,
  hasSession: boolean,
): boolean {
  if (!hasSession) {
    return true;
  }
  return status === 'expired' || status === 'ended' || status === 'removed';
}

export function signInUrlFor(returnPath: string): string {
  const path = returnPath.trim();
  if (!path || path === '/' || path.startsWith('/sign-in')) {
    return '/sign-in';
  }
  return `/sign-in?redirect_url=${encodeURIComponent(path)}`;
}
