import { describe, expect, it } from 'vitest';
import { shouldRedirectToSignIn, signInUrlFor } from './session';

describe('session redirect decisions', () => {
  it('redirects only when the Clerk session is missing, expired or ended', () => {
    expect(shouldRedirectToSignIn(null, false)).toBe(true);
    expect(shouldRedirectToSignIn(undefined, false)).toBe(true);
    expect(shouldRedirectToSignIn('expired', true)).toBe(true);
    expect(shouldRedirectToSignIn('ended', true)).toBe(true);
    expect(shouldRedirectToSignIn('removed', true)).toBe(true);
    expect(shouldRedirectToSignIn('active', true)).toBe(false);
    expect(shouldRedirectToSignIn('pending', true)).toBe(false);
  });

  it('preserves the return path without redirecting to sign-in again', () => {
    expect(signInUrlFor('/reconciliations/abc?tab=1')).toBe(
      '/sign-in?redirect_url=%2Freconciliations%2Fabc%3Ftab%3D1',
    );
    expect(signInUrlFor('/')).toBe('/sign-in');
    expect(signInUrlFor('/sign-in?redirect_url=%2F')).toBe('/sign-in');
  });
});
