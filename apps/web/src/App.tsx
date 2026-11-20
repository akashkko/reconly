import { BrowserRouter, Route, Routes } from 'react-router-dom';
import {
  RequireAuth,
  RequireOrganization,
  RequirePermission,
} from '@/components/auth/RouteGuards';
import { LegalShell } from '@/components/legal/LegalShell';
import { AppShell } from '@/components/layout/AppShell';
import { AccessDeniedPage } from '@/pages/AccessDeniedPage';
import { SignInPage } from '@/pages/auth/SignInPage';
import { SignUpPage } from '@/pages/auth/SignUpPage';
import { ComparePage } from '@/pages/ComparePage';
import { DashboardPage } from '@/pages/DashboardPage';
import { ExceptionDetailPage } from '@/pages/ExceptionDetailPage';
import { ExceptionsPage } from '@/pages/ExceptionsPage';
import { FindingsPage } from '@/pages/FindingsPage';
import { HistoryPage } from '@/pages/HistoryPage';
import { ImportsPage } from '@/pages/ImportsPage';
import { CookiePage } from '@/pages/legal/CookiePage';
import { PrivacyPage } from '@/pages/legal/PrivacyPage';
import { SecurityPage } from '@/pages/legal/SecurityPage';
import { TermsPage } from '@/pages/legal/TermsPage';
import { NewReconciliationPage } from '@/pages/NewReconciliationPage';
import { NotFoundPage } from '@/pages/NotFoundPage';
import { OrganizationOnboardingPage } from '@/pages/onboarding/OrganizationOnboardingPage';
import { ReconciliationDetailPage } from '@/pages/ReconciliationDetailPage';
import { RecordDetailPage } from '@/pages/RecordDetailPage';
import { ReportsPage } from '@/pages/ReportsPage';
import { SearchPage } from '@/pages/SearchPage';
import { MembersPage } from '@/pages/settings/MembersPage';

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="sign-in/*" element={<SignInPage />} />
        <Route path="sign-up/*" element={<SignUpPage />} />

        <Route
          path="onboarding/organization"
          element={
            <RequireAuth>
              <OrganizationOnboardingPage />
            </RequireAuth>
          }
        />
        <Route
          path="access-denied"
          element={
            <RequireAuth>
              <AccessDeniedPage />
            </RequireAuth>
          }
        />

        <Route
          element={
            <RequireAuth>
              <RequireOrganization>
                <AppShell />
              </RequireOrganization>
            </RequireAuth>
          }
        >
          <Route index element={<DashboardPage />} />
          <Route path="search" element={<SearchPage />} />
          <Route path="findings" element={<FindingsPage />} />
          <Route path="exceptions" element={<ExceptionsPage />} />
          <Route path="exceptions/:id" element={<ExceptionDetailPage />} />
          <Route path="imports" element={<ImportsPage />} />
          <Route path="reports" element={<ReportsPage />} />
          <Route path="records/:recordType/:id" element={<RecordDetailPage />} />
          <Route path="reconciliations" element={<HistoryPage />} />
          <Route
            path="reconciliations/new"
            element={
              <RequirePermission permission="imports.create">
                <NewReconciliationPage />
              </RequirePermission>
            }
          />
          <Route path="reconciliations/compare" element={<ComparePage />} />
          <Route path="reconciliations/:id" element={<ReconciliationDetailPage />} />
          <Route path="settings/members" element={<MembersPage />} />
          <Route path="*" element={<NotFoundPage />} />
        </Route>

        <Route element={<LegalShell />}>
          <Route path="legal/privacy" element={<PrivacyPage />} />
          <Route path="legal/terms" element={<TermsPage />} />
          <Route path="legal/cookies" element={<CookiePage />} />
          <Route path="legal/security" element={<SecurityPage />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}
