# Reconly Web

React + TypeScript dashboard for the Reconly CSV reconciliation MVP. It uploads
supplier invoice and payment CSVs, maps their columns through the API, runs a
deterministic reconciliation and presents explainable findings with CSV export.

## Requirements

- Node.js 20+ (developed on Node 24)
- npm 10+
- A running Reconly API at `http://localhost:8080` for real data. The UI can be
  developed and tested without the API using mocks.

## Local development

```powershell
npm install
npm run dev
```

The Vite dev server listens on `http://localhost:5173` and proxies `/api` to
`http://localhost:8080`, matching the contract base path `/api/v1`.

## Environment variables

| Variable       | Default | Purpose                                                        |
| -------------- | ------- | -------------------------------------------------------------- |
| `VITE_API_URL` | `/api`  | API base URL. Endpoints are appended as `/v1/...` under it.    |

Set it in a local `.env` (never commit) or in the deployment environment. When
unset, requests go to `/api/v1/...` and rely on the dev proxy or same-origin
reverse proxy.

## Scripts

| Script              | Description                                            |
| ------------------- | ------------------------------------------------------ |
| `npm run dev`       | Start the Vite dev server.                             |
| `npm run build`     | Typecheck, then build production assets into `dist/`.  |
| `npm run preview`   | Serve the production build locally.                    |
| `npm run typecheck` | Strict TypeScript check for app and Vite config.       |
| `npm test`          | Run Vitest in watch mode.                              |
| `npm run test:run` | Run Vitest once (CI mode).                              |

## Architecture

```text
src/
  components/
    ui/            shadcn-style primitives (button, card, input, badge, table…)
    layout/        responsive AppShell (sidebar, header, mobile drawer)
    StatusBadge    status label plus tone icon (never colour alone)
    SummaryCards   reconciliation KPI cards
    ResultsTable   filter/search/expand findings table
    FileMappingCard  per-file upload, header mapping and row-count feedback
    CriteriaChips  evidence chips for reference/supplier/amount/currency/date
  hooks/
    useCsvImport   file parsing, auto-mapping, upload state per import kind
    useMediaQuery  viewport-aware table/card layouts for small screens
  lib/
    api.ts         typed fetch client, error envelope parsing, export URL
    csv.ts         header parser, synonym mapping, required-field checks
    format.ts      money/date/status formatting and exact decimal string sums
    utils.ts       cn() class merging
  pages/
    DashboardPage            history KPIs and recent runs
    NewReconciliationPage    two-step upload and configuration workflow
    ReconciliationDetailPage KPI summary, filters and export
    NotFoundPage
  types.ts         DTOs matching docs/architecture/api-contract.md
```

- Amounts are treated as opaque decimal **strings** in transport and state.
  `formatMoney` only formats for display via `Intl.NumberFormat`; dashboard
  aggregates use `sumDecimalStrings` (BigInt scaling), not floating point.
- Components never call `fetch` directly. All HTTP goes through `lib/api.ts`.
- A failed request throws `ApiClientError` with `status`, `code`, `message` and
  `details`; validation failures expose `details.errors[]` (`row`, `field`,
  `message`) through `getValidationErrors`.
- No mock data is used in production pages. Loading, empty and error states are
  rendered from real API state.
- The API is the source of truth for CSV validation, matching rules and export.
  The frontend does not reimplement reconciliation logic.

## Tests

Vitest + jsdom + Testing Library cover:

- money/date/status formatting and exact decimal string sums
- CSV header parsing (quoted fields, escaped quotes, BOM, CRLF) and auto-mapping
- API client success, validation envelopes, 404s, network failures and export URL
- status badge rendering and results-table search/status/review filtering and
  row expansion

```powershell
npm run test:run
```

## Known limitations

- Clerk authentication and organization membership are required when
  `VITE_CLERK_PUBLISHABLE_KEY` is configured. Without it, the UI runs in a local
  test mode that still depends on the API's auth mode.
- Optional Clerk code adds a large client bundle; route-level code splitting is a
  possible follow-up.
- The dashboard matched-amount KPI is displayed as GBP because the summary DTO
  does not carry a currency. Multi-currency runs should not be summed for
  accounting purposes.
- CSV parsing in the browser reads only the header row for mapping. Full row
  validation happens in the API; row counts come from the API response.
- Drag-and-drop upload is a convenience; the file input remains the accessible
  primary control.
- The API must allow the configured origin (CORS) or be reached through the Vite
  proxy / a same-origin reverse proxy.
