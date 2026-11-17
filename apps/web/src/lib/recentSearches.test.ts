import { beforeEach, describe, expect, it } from 'vitest';
import {
  clearRecentSearches,
  readRecentSearches,
  rememberRecentSearch,
  searchScopeKey,
  shouldClearSearchesForScopeChange,
} from './recentSearches';

const scopeA = { userId: 'user-a', orgId: 'org-1' };
const otherOrg = { userId: 'user-a', orgId: 'org-2' };
const otherUser = { userId: 'user-b', orgId: 'org-1' };

beforeEach(() => {
  window.localStorage.clear();
});

describe('recent searches tenancy scope', () => {
  it('keeps recent searches separate for each user and organization', () => {
    rememberRecentSearch(scopeA, 'INV-100');

    expect(readRecentSearches(scopeA)).toEqual(['INV-100']);
    expect(readRecentSearches(otherOrg)).toEqual([]);
    expect(readRecentSearches(otherUser)).toEqual([]);
  });

  it('uses distinct storage keys for each scope', () => {
    expect(searchScopeKey(scopeA)).not.toBe(searchScopeKey(otherOrg));
    expect(searchScopeKey(scopeA)).not.toBe(searchScopeKey(otherUser));
  });

  it('clears every scoped recent-search key', () => {
    rememberRecentSearch(scopeA, 'one');
    rememberRecentSearch(otherUser, 'two');

    clearRecentSearches();

    expect(readRecentSearches(scopeA)).toEqual([]);
    expect(readRecentSearches(otherUser)).toEqual([]);
  });

  it('detects sign-out and organization switches', () => {
    expect(shouldClearSearchesForScopeChange(scopeA, null)).toBe(true);
    expect(shouldClearSearchesForScopeChange(scopeA, otherOrg)).toBe(true);
    expect(shouldClearSearchesForScopeChange(scopeA, { ...scopeA })).toBe(false);
    expect(shouldClearSearchesForScopeChange(null, scopeA)).toBe(false);
  });
});
