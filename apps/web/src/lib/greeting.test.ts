import { describe, expect, it } from 'vitest';
import { getGreeting } from './greeting';

function at(hour: number): Date {
  return new Date(2026, 10, 12, hour, 0, 0);
}

describe('getGreeting', () => {
  it('uses morning, afternoon and evening boundaries', () => {
    expect(getGreeting(at(0))).toBe('Good morning');
    expect(getGreeting(at(11))).toBe('Good morning');
    expect(getGreeting(at(12))).toBe('Good afternoon');
    expect(getGreeting(at(17))).toBe('Good afternoon');
    expect(getGreeting(at(18))).toBe('Good evening');
    expect(getGreeting(at(23))).toBe('Good evening');
  });

  it('returns the greeting in Bahasa Melayu when requested', () => {
    expect(getGreeting(at(0), 'ms')).toBe('Selamat pagi');
    expect(getGreeting(at(12), 'ms')).toBe('Selamat tengah hari');
    expect(getGreeting(at(18), 'ms')).toBe('Selamat petang');
  });
});
