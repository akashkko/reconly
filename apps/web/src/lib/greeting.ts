import type { Language } from '@/lib/i18n';

export function getGreeting(date: Date = new Date(), language: Language = 'en'): string {
  const hour = date.getHours();
  if (language === 'ms') {
    if (hour < 12) {
      return 'Selamat pagi';
    }
    if (hour < 18) {
      return 'Selamat tengah hari';
    }
    return 'Selamat petang';
  }
  if (hour < 12) {
    return 'Good morning';
  }
  if (hour < 18) {
    return 'Good afternoon';
  }
  return 'Good evening';
}
