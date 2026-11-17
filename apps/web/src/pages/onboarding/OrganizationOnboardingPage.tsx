import { useEffect, useState } from 'react';
import { Building2, Loader2, ShieldAlert } from 'lucide-react';
import { Link, useNavigate } from 'react-router-dom';
import { CreateOrganization } from '@clerk/react';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button, buttonVariants } from '@/components/ui/button';
import { ApiClientError, getMe, provisionOwner } from '@/lib/api';
import { useAppAuth } from '@/lib/auth/context';
import { useLanguage } from '@/lib/i18n';

type OnboardingStatus = 'idle' | 'provisioning' | 'pending' | 'forbidden' | 'error';

export function OrganizationOnboardingPage() {
  const { t } = useLanguage();
  const auth = useAppAuth();
  const navigate = useNavigate();
  const [status, setStatus] = useState<OnboardingStatus>('idle');
  const [message, setMessage] = useState('');
  const [attempt, setAttempt] = useState(0);
  const orgId = auth.orgId;

  useEffect(() => {
    if (!auth.clerkEnabled) {
      return;
    }
    if (!orgId || auth.meLoading) {
      return;
    }
    if (
      auth.me?.organization?.role &&
      auth.me.organization.status === 'active' &&
      auth.me.organization.clerk_org_id === orgId
    ) {
      navigate('/', { replace: true });
      return;
    }

    let active = true;

    const enterWorkspace = async () => {
      await auth.refreshMe();
      if (active) {
        navigate('/', { replace: true });
      }
    };

    const provision = async () => {
      setStatus('provisioning');
      setMessage('');
      try {
        await provisionOwner(orgId);
        const me = await getMe();
        if (!active) {
          return;
        }
        if (me.organization?.role && me.organization.status === 'active') {
          await enterWorkspace();
        } else {
          setStatus('pending');
        }
      } catch (error) {
        if (!active) {
          return;
        }
        if (error instanceof ApiClientError && error.status === 409) {
          try {
            const me = await getMe();
            if (!active) {
              return;
            }
            if (me.organization?.role && me.organization.status === 'active') {
              await enterWorkspace();
            } else {
              setStatus('pending');
            }
          } catch {
            if (active) {
              setStatus('pending');
            }
          }
          return;
        }
        if (error instanceof ApiClientError && error.status === 403) {
          setStatus('forbidden');
          setMessage(error.message);
          return;
        }
        setStatus('error');
        setMessage(
          error instanceof Error
            ? error.message
            : t('Owner access could not be provisioned right now.'),
        );
      }
    };

    void provision();

    return () => {
      active = false;
    };
  }, [attempt, auth.clerkEnabled, auth.me, auth.meLoading, auth.refreshMe, navigate, orgId, t]);

  if (!auth.clerkEnabled) {
    return (
      <div className="mx-auto max-w-lg py-10">
        <div className="rounded-lg border border-border bg-card p-6">
          <div className="flex items-center gap-2 text-[12px] font-medium text-muted-foreground">
            <Building2 aria-hidden="true" className="h-4 w-4" />
            {t('Local mode')}
          </div>
          <h1 className="mt-3 text-[24px] font-semibold leading-tight tracking-tight">
            {t('Authentication is not configured')}
          </h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
            {t(
              'Set VITE_CLERK_PUBLISHABLE_KEY to use Clerk authentication and organization onboarding.',
            )}
          </p>
          <Link to="/" className={`${buttonVariants()} mt-5`}>
            {t('Back to Home')}
          </Link>
        </div>
      </div>
    );
  }

  if (!orgId) {
    return (
      <div className="mx-auto max-w-lg py-10">
        <div className="rounded-lg border border-border bg-card p-6">
          <div className="flex items-center gap-2 text-[12px] font-medium text-muted-foreground">
            <Building2 aria-hidden="true" className="h-4 w-4" />
            {t('Organization onboarding')}
          </div>
          <h1 className="mt-3 text-[24px] font-semibold leading-tight tracking-tight">
            {t('Create your organization')}
          </h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
            {t(
              'Reconly keeps imports, reconciliations and reports inside an organization. Create one to continue.',
            )}
          </p>
          <div className="mt-5">
            <CreateOrganization
              afterCreateOrganizationUrl="/onboarding/organization"
              skipInvitationScreen={true}
            />
          </div>
        </div>
      </div>
    );
  }

  if (status === 'pending') {
    return (
      <div className="mx-auto max-w-lg py-10">
        <div className="rounded-lg border border-border bg-card p-6">
          <div className="flex items-center gap-2 text-[12px] font-medium text-muted-foreground">
            <Loader2 aria-hidden="true" className="h-4 w-4 animate-spin" />
            {t('Owner provisioning')}
          </div>
          <h1 className="mt-3 text-[24px] font-semibold leading-tight tracking-tight">
            {t('Membership is being set up')}
          </h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
            {t(
              'Your organization exists, but the owner membership has not propagated yet. This can take a moment after creation.',
            )}
          </p>
          <div className="mt-5 flex flex-wrap gap-2">
            <Button onClick={() => setAttempt((value) => value + 1)}>
              {t('Check again')}
            </Button>
            <Link to="/access-denied" className={buttonVariants({ variant: 'outline' })}>
              {t('Access denied')}
            </Link>
          </div>
        </div>
      </div>
    );
  }

  if (status === 'forbidden') {
    return (
      <div className="mx-auto max-w-lg py-10">
        <div className="rounded-lg border border-border bg-card p-6">
          <div className="flex items-center gap-2 text-[12px] font-medium text-destructive">
            <ShieldAlert aria-hidden="true" className="h-4 w-4" />
            {t('Owner provisioning failed')}
          </div>
          <h1 className="mt-3 text-[24px] font-semibold leading-tight tracking-tight">
            {t('Owner provisioning is not available')}
          </h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
            {message || t('Only the organization creator can provision the owner.')}
          </p>
          <Link to="/access-denied" className={`${buttonVariants()} mt-5`}>
            {t('Access denied')}
          </Link>
        </div>
      </div>
    );
  }

  if (status === 'error') {
    return (
      <div className="mx-auto max-w-lg py-10">
        <Alert variant="destructive">
          <AlertTitle>{t('Could not finish organization setup')}</AlertTitle>
          <AlertDescription>
            <p>{message}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-3 border-destructive/30 text-destructive hover:bg-destructive/10"
              onClick={() => setAttempt((value) => value + 1)}
            >
              {t('Try again')}
            </Button>
          </AlertDescription>
        </Alert>
      </div>
    );
  }

  return (
    <div
      role="status"
      aria-live="polite"
      className="mx-auto flex min-h-[50vh] max-w-lg items-center justify-center py-10"
    >
      <div className="flex items-center gap-3 text-[13px] text-muted-foreground">
        <Loader2 aria-hidden="true" className="h-4 w-4 animate-spin" />
        {t('Setting up owner access…')}
      </div>
    </div>
  );
}
