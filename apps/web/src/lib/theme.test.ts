import { beforeEach, describe, expect, it } from 'vitest';
import { readStoredTheme, resolveTheme, writeStoredTheme } from './theme';

describe('theme utilities', () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it('resolves system mode from the OS preference', () => {
    expect(resolveTheme('system', true)).toBe('dark');
    expect(resolveTheme('system', false)).toBe('light');
  });

  it('keeps explicit light and dark modes', () => {
    expect(resolveTheme('light', true)).toBe('light');
    expect(resolveTheme('dark', false)).toBe('dark');
  });

  it('defaults to light when nothing has been stored', () => {
    expect(readStoredTheme()).toBe('light');
  });

  it('persists the selected mode', () => {
    writeStoredTheme('dark');
    expect(readStoredTheme()).toBe('dark');
    writeStoredTheme('system');
    expect(readStoredTheme()).toBe('system');
  });
});
