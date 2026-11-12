import { describe, expect, it } from 'vitest';
import { translate } from './i18n';

describe('translate', () => {
  it('returns English copy unchanged', () => {
    expect(translate('en', 'Home')).toBe('Home');
  });

  it('translates known English copy to Bahasa Melayu', () => {
    expect(translate('ms', 'Home')).toBe('Utama');
    expect(translate('ms', 'New reconciliation')).toBe('Rekonsiliasi baharu');
    expect(translate('ms', 'Recent runs')).toBe('Larian terkini');
  });

  it('interpolates named values', () => {
    expect(translate('ms', '{count} need review', { count: 3 })).toBe('3 perlu disemak');
  });

  it('falls back to the English source when a Malay entry is missing', () => {
    expect(translate('ms', 'Untranslated backend text')).toBe('Untranslated backend text');
  });
});
