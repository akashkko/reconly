import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown } from 'lucide-react';
import { CurrencyFlag } from '@/components/CurrencyFlag';
import { SUPPORTED_CURRENCIES, currencyName } from '@/lib/format';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';

interface CurrencySelectProps {
  value: string;
  onChange: (currency: string) => void;
}

const MENU_WIDTH = 208;

export function CurrencySelect({ value, onChange }: CurrencySelectProps) {
  const { t } = useLanguage();
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState({ top: 0, left: 0 });
  const buttonRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) {
      return;
    }

    function handlePointerDown(event: MouseEvent) {
      if (
        !buttonRef.current?.contains(event.target as Node) &&
        !menuRef.current?.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === 'Escape') {
        setOpen(false);
        buttonRef.current?.focus();
      }
    }

    function handleScroll() {
      setOpen(false);
    }

    document.addEventListener('mousedown', handlePointerDown);
    document.addEventListener('keydown', handleKeyDown);
    window.addEventListener('scroll', handleScroll, true);
    window.addEventListener('resize', handleScroll);

    const firstOption = menuRef.current?.querySelector<HTMLButtonElement>('[role="option"]');
    firstOption?.focus();

    return () => {
      document.removeEventListener('mousedown', handlePointerDown);
      document.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('scroll', handleScroll, true);
      window.removeEventListener('resize', handleScroll);
    };
  }, [open]);

  function toggleMenu() {
    if (open) {
      setOpen(false);
      return;
    }
    const rect = buttonRef.current?.getBoundingClientRect();
    if (!rect) {
      setOpen(true);
      return;
    }
    const left = Math.max(8, Math.min(rect.right - MENU_WIDTH, window.innerWidth - MENU_WIDTH - 8));
    setPosition({ top: rect.bottom + 4, left });
    setOpen(true);
  }

  function handleMenuKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') {
      return;
    }
    const options = Array.from(
      menuRef.current?.querySelectorAll<HTMLButtonElement>('[role="option"]') ?? [],
    );
    if (options.length === 0) {
      return;
    }
    event.preventDefault();
    const currentIndex = options.indexOf(document.activeElement as HTMLButtonElement);
    const direction = event.key === 'ArrowDown' ? 1 : -1;
    const nextIndex = (currentIndex + direction + options.length) % options.length;
    options[nextIndex]?.focus();
  }

  return (
    <>
      <button
        ref={buttonRef}
        type="button"
        aria-label={t('Change display currency')}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={toggleMenu}
        className="inline-flex h-7 items-center gap-1.5 rounded-md border border-border bg-card px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
      >
        <CurrencyFlag currency={value} />
        <span>{value}</span>
        <ChevronDown
          aria-hidden="true"
          className={cn(
            'h-3 w-3 text-muted-foreground transition-transform',
            open && 'rotate-180',
          )}
        />
      </button>

      {open
        ? createPortal(
            <div
              ref={menuRef}
              role="listbox"
              aria-label={t('Display currency')}
              onKeyDown={handleMenuKeyDown}
              style={{ position: 'fixed', top: position.top, left: position.left, width: MENU_WIDTH }}
              className="z-50 animate-fade-in rounded-md border border-border bg-card p-1 shadow-popover"
            >
              {SUPPORTED_CURRENCIES.map((currency) => {
                const selected = currency === value;
                return (
                  <button
                    key={currency}
                    type="button"
                    role="option"
                    aria-selected={selected}
                    onClick={() => {
                      onChange(currency);
                      setOpen(false);
                      buttonRef.current?.focus();
                    }}
                    className={cn(
                      'flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[12px] transition-colors hover:bg-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                      selected && 'bg-accent/70',
                    )}
                  >
                    <CurrencyFlag currency={currency} />
                    <span className="font-medium">{currency}</span>
                    <span className="ml-auto truncate text-[10px] text-muted-foreground">
                      {currencyName(currency)}
                    </span>
                    {selected ? (
                      <Check aria-hidden="true" className="h-3 w-3 shrink-0 text-primary" />
                    ) : (
                      <span className="w-3 shrink-0" />
                    )}
                  </button>
                );
              })}
            </div>,
            document.body,
          )
        : null}
    </>
  );
}
