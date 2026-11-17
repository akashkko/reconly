import { Link } from 'react-router-dom';
import { SignUp } from '@clerk/react';
import { buttonVariants } from '@/components/ui/button';
import { clerkConfigured } from '@/lib/auth/AuthProvider';

const APPEARANCE = {
  variables: {
    colorPrimary: 'hsl(235, 90%, 32%)',
    borderRadius: '0.5rem',
    fontFamily: 'Inter, ui-sans-serif, system-ui, sans-serif',
  },
};

export function SignUpPage() {
  if (!clerkConfigured) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-background px-6">
        <div className="w-full max-w-md rounded-lg border border-border bg-card p-6">
          <h1 className="text-[22px] font-semibold tracking-tight">Authentication is not configured</h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted-foreground">
            Set VITE_CLERK_PUBLISHABLE_KEY to enable Clerk sign-up. Local development without Clerk
            uses the built-in fallback workspace.
          </p>
          <Link to="/" className={`${buttonVariants()} mt-5`}>
            Back to Home
          </Link>
        </div>
      </div>
    );
  }

  return (
    <div className="flex min-h-screen items-center justify-center bg-background px-4 py-10">
      <SignUp
        routing="path"
        path="/sign-up"
        signInUrl="/sign-in"
        fallbackRedirectUrl="/onboarding/organization"
        appearance={APPEARANCE}
      />
    </div>
  );
}
