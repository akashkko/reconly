import { Link } from 'react-router-dom';
import { ShieldAlert } from 'lucide-react';
import { buttonVariants } from '@/components/ui/button';

export function AccessDeniedPage() {
  return (
    <div className="flex min-h-[60vh] items-center justify-center px-6">
      <div className="max-w-md rounded-lg border border-border bg-card p-6 text-center">
        <span className="inline-flex h-10 w-10 items-center justify-center rounded-full bg-destructive/10 text-destructive">
          <ShieldAlert aria-hidden="true" className="h-5 w-5" />
        </span>
        <h1 className="mt-4 text-[22px] font-semibold tracking-tight">Access denied</h1>
        <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
          This organization exists, but your account does not have an active Reconly membership for
          it. Ask an owner to invite you, or switch to another organization.
        </p>
        <div className="mt-5 flex flex-wrap justify-center gap-2">
          <Link to="/" className={buttonVariants()}>
            Back to Home
          </Link>
          <Link to="/onboarding/organization" className={buttonVariants({ variant: 'outline' })}>
            Organization onboarding
          </Link>
        </div>
      </div>
    </div>
  );
}
