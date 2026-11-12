import { useEffect, useRef, useState } from 'react';
import { Check, Monitor, Moon, Sun } from 'lucide-react';
import { useTheme } from '@/components/providers/ThemeProvider';
import { Button } from '@/components/ui/button';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';
import type { ThemeMode } from '@/lib/theme';

const THEME_ICONS = {
  light: Sun,
  dark: Moon,
  system: Monitor,
} as const;

const THEME_OPTIONS: Array<{ value: ThemeMode; label: string }> = [
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
  { value: 'system', label: 'System' },
];

export function LanguageToggle() {
  const { language, toggleLanguage, t } = useLanguage();
  const isMalay = language === 'ms';
  const label = isMalay
    ? 'Tukar bahasa kepada Bahasa Inggeris'
    : 'Switch language to Bahasa Melayu';

  return (
    <button
      type="button"
      role="switch"
      aria-checked={isMalay}
      aria-label={label}
      title={label}
      onClick={toggleLanguage}
      className="relative inline-flex h-7 w-[66px] shrink-0 items-center rounded-full border border-border bg-secondary p-0.5 text-[9px] font-semibold tracking-wide transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <span
        aria-hidden="true"
        className={cn(
          'absolute left-0.5 top-0.5 h-[22px] w-[30px] rounded-full bg-card shadow-sm transition-transform duration-200 ease-out',
          isMalay && 'translate-x-[31px]',
        )}
      />
      <span
        className={cn(
          'relative z-10 flex w-1/2 justify-center transition-colors',
          !isMalay ? 'text-foreground' : 'text-muted-foreground',
        )}
      >
        EN
      </span>
      <span
        className={cn(
          'relative z-10 flex w-1/2 justify-center transition-colors',
          isMalay ? 'text-foreground' : 'text-muted-foreground',
        )}
      >
        BM
      </span>
      <span className="sr-only">{t('Language')}</span>
    </button>
  );
}

export function ThemeToggle() {
  const { mode, resolvedTheme, setMode } = useTheme();
  const { t } = useLanguage();
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const Icon = THEME_ICONS[mode === 'system' ? 'system' : resolvedTheme];

  useEffect(() => {
    if (!open) {
      return;
    }
    const closeOnOutside = (event: PointerEvent) => {
      if (!containerRef.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false);
      }
    };
    document.addEventListener('pointerdown', closeOnOutside);
    document.addEventListener('keydown', closeOnEscape);
    return () => {
      document.removeEventListener('pointerdown', closeOnOutside);
      document.removeEventListener('keydown', closeOnEscape);
    };
  }, [open]);

  return (
    <div ref={containerRef} className="relative">
      <Button
        variant="outline"
        size="icon"
        aria-label={t('Choose colour theme')}
        title={t('Choose colour theme')}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((current) => !current)}
      >
        <Icon aria-hidden="true" className="h-4 w-4" />
      </Button>

      {open ? (
        <div
          role="menu"
          aria-label={t('Colour theme')}
          className="absolute right-0 top-[calc(100%+8px)] z-50 w-40 overflow-hidden rounded-lg border border-border bg-popover p-1 shadow-popover"
        >
          {THEME_OPTIONS.map((option) => {
            const OptionIcon = THEME_ICONS[option.value];
            const selected = mode === option.value;
            return (
              <button
                key={option.value}
                type="button"
                role="menuitem"
                aria-checked={selected}
                className={cn(
                  'flex w-full items-center gap-2 rounded-md px-2.5 py-2 text-left text-[12px] transition-colors',
                  selected
                    ? 'bg-accent text-accent-foreground'
                    : 'text-foreground hover:bg-secondary',
                )}
                onClick={() => {
                  setMode(option.value);
                  setOpen(false);
                }}
              >
                <OptionIcon aria-hidden="true" className="h-3.5 w-3.5" />
                <span className="flex-1">{t(option.label)}</span>
                {selected ? <Check aria-hidden="true" className="h-3.5 w-3.5" /> : null}
              </button>
            );
          })}
        </div>
      ) : null}
    </div>
  );
}
