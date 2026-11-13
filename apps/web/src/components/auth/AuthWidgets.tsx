import { OrganizationSwitcher, UserButton } from '@clerk/react';
import { useAppAuth } from '@/lib/auth/context';

const CLERK_COMPONENT_APPEARANCE = {
  variables: {
    colorPrimary: 'hsl(235, 90%, 32%)',
    borderRadius: '0.5rem',
    fontFamily: 'Inter, ui-sans-serif, system-ui, sans-serif',
  },
};

export function AuthControls() {
  const auth = useAppAuth();

  if (!auth.clerkEnabled) {
    return null;
  }

  return (
    <div className="flex shrink-0 items-center gap-2">
      <div className="hidden sm:block">
        <OrganizationSwitcher
          hidePersonal={true}
          afterSelectOrganizationUrl="/"
          afterCreateOrganizationUrl="/onboarding/organization"
          appearance={CLERK_COMPONENT_APPEARANCE}
        />
      </div>
      <UserButton appearance={CLERK_COMPONENT_APPEARANCE} />
    </div>
  );
}
