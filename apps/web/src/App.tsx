import { BrowserRouter, Route, Routes } from 'react-router-dom';
import { AppShell } from '@/components/layout/AppShell';
import { ComparePage } from '@/pages/ComparePage';
import { DashboardPage } from '@/pages/DashboardPage';
import { ExceptionDetailPage } from '@/pages/ExceptionDetailPage';
import { ExceptionsPage } from '@/pages/ExceptionsPage';
import { FindingsPage } from '@/pages/FindingsPage';
import { HistoryPage } from '@/pages/HistoryPage';
import { ImportsPage } from '@/pages/ImportsPage';
import { NewReconciliationPage } from '@/pages/NewReconciliationPage';
import { NotFoundPage } from '@/pages/NotFoundPage';
import { ReconciliationDetailPage } from '@/pages/ReconciliationDetailPage';
import { RecordDetailPage } from '@/pages/RecordDetailPage';
import { ReportsPage } from '@/pages/ReportsPage';
import { SearchPage } from '@/pages/SearchPage';

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route element={<AppShell />}>
          <Route index element={<DashboardPage />} />
          <Route path="search" element={<SearchPage />} />
          <Route path="findings" element={<FindingsPage />} />
          <Route path="exceptions" element={<ExceptionsPage />} />
          <Route path="exceptions/:id" element={<ExceptionDetailPage />} />
          <Route path="imports" element={<ImportsPage />} />
          <Route path="reports" element={<ReportsPage />} />
          <Route path="records/:recordType/:id" element={<RecordDetailPage />} />
          <Route path="reconciliations" element={<HistoryPage />} />
          <Route path="reconciliations/new" element={<NewReconciliationPage />} />
          <Route path="reconciliations/compare" element={<ComparePage />} />
          <Route path="reconciliations/:id" element={<ReconciliationDetailPage />} />
          <Route path="*" element={<NotFoundPage />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}
