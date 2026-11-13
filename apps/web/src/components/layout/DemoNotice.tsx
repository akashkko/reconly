import { ShieldAlert } from 'lucide-react';
import { Link } from 'react-router-dom';
import { useLanguage } from '@/lib/i18n';
import { cn } from '@/lib/utils';

export function DemoNotice({ className }: { className?: string }) {
  const { language } = useLanguage();
  const isMalay = language === 'ms';

  return (
    <div
      role="note"
      className={cn(
        'border-b border-warning/20 bg-warning/5 text-warning',
        className,
      )}
    >
      <div className="mx-auto flex max-w-[1240px] items-start gap-2 px-4 py-2 text-[11px] leading-relaxed sm:items-center sm:px-6 lg:px-8">
        <ShieldAlert aria-hidden="true" className="mt-0.5 h-3.5 w-3.5 shrink-0 sm:mt-0" />
        <p>
          <span className="font-semibold">
            {isMalay ? 'Demo portfolio.' : 'Portfolio demo.'}
          </span>{' '}
          {isMalay
            ? 'Gunakan data sintetik sahaja. Jangan muat naik rekod kewangan sebenar, maklumat perniagaan sulit atau data peribadi.'
            : 'Use synthetic data only. Do not upload real financial records, confidential business information or personal data.'}{' '}
          <Link
            to="/legal/security"
            className="font-medium underline underline-offset-4 hover:text-warning/80"
          >
            {isMalay ? 'Ketahui lebih lanjut' : 'Learn more'}
          </Link>
          .
        </p>
      </div>
    </div>
  );
}
