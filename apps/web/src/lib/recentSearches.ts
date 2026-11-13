export interface SearchScope {
  userId: string | null;
  orgId: string | null;
}

const RECENT_PREFIX = 'reconly.recent-searches';
const RECENT_LIMIT = 5;

export function searchScopeKey(scope: SearchScope): string {
  return `${RECENT_PREFIX}:${scope.userId ?? 'anonymous'}:${scope.orgId ?? 'no-org'}`;
}

export function shouldClearSearchesForScopeChange(
  previous: SearchScope | null,
  next: SearchScope | null,
): boolean {
  if (!previous) {
    return false;
  }
  if (!next) {
    return true;
  }
  return previous.userId !== next.userId || previous.orgId !== next.orgId;
}

export function readRecentSearches(scope: SearchScope, limit = RECENT_LIMIT): string[] {
  try {
    const raw = window.localStorage.getItem(searchScopeKey(scope));
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed
      .filter((value): value is string => typeof value === 'string')
      .slice(0, limit);
  } catch {
    return [];
  }
}

export function rememberRecentSearch(
  scope: SearchScope,
  value: string,
  limit = RECENT_LIMIT,
): void {
  const normalized = value.trim();
  if (!normalized) {
    return;
  }
  const next = [
    normalized,
    ...readRecentSearches(scope, limit).filter((entry) => entry !== normalized),
  ].slice(0, limit);
  try {
    window.localStorage.setItem(searchScopeKey(scope), JSON.stringify(next));
  } catch {
    // Storage may be unavailable in private browsing; search still works.
  }
}

export function clearRecentSearches(): void {
  try {
    const keys: string[] = [];
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      if (key && (key === RECENT_PREFIX || key.startsWith(`${RECENT_PREFIX}:`))) {
        keys.push(key);
      }
    }
    for (const key of keys) {
      window.localStorage.removeItem(key);
    }
  } catch {
    // Storage may be unavailable; nothing to clear.
  }
}
