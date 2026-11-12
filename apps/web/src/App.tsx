import { BrowserRouter, Route, Routes } from 'react-router-dom';
import { AppShell } from '@/components/layout/AppShell';
import { DashboardPage } from '@/pages/DashboardPage';
import { FindingsPage } from '@/pages/FindingsPage';
import { NewReconciliationPage } from '@/pages/NewReconciliationPage';
import { NotFoundPage } from '@/pages/NotFoundPage';
import { ReconciliationDetailPage } from '@/pages/ReconciliationDetailPage';

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route element={<AppShell />}>
          <Route index element={<DashboardPage />} />
          <Route path="findings" element={<FindingsPage />} />
          <Route path="reconciliations/new" element={<NewReconciliationPage />} />
          <Route path="reconciliations/:id" element={<ReconciliationDetailPage />} />
          <Route path="*" element={<NotFoundPage />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}
