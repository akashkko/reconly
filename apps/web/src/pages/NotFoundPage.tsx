import { Compass } from 'lucide-react';
import { Link } from 'react-router-dom';
import { buttonVariants } from '@/components/ui/button';
import { useLanguage } from '@/lib/i18n';

export function NotFoundPage() {
  const { t } = useLanguage();
  return (
    <div className="flex min-h-[60vh] items-center justify-center py-12">
      <div className="max-w-md text-center">
        <span className="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-muted text-muted-foreground">
          <Compass aria-hidden="true" className="h-5 w-5" />
        </span>
        <p className="mt-5 text-xs font-semibold uppercase tracking-wide text-primary">404</p>
        <h1 className="mt-1 text-2xl font-semibold tracking-tight">{t('Page not found')}</h1>
        <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
          {t(
            'The page you are looking for does not exist. Return to the dashboard to review your reconciliation runs.',
          )}
        </p>
        <Link to="/" className={`${buttonVariants()} mt-6`}>
          {t('Back to dashboard')}
        </Link>
      </div>
    </div>
  );
}
