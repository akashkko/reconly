# Reconly — System Context

| Field | Value |
| --- | --- |
| Status | Active — MVP v0.1.0 |
| Last updated | 2026-11-18 |
| Related | [Architecture](architecture.md) · [Data flow](data-flow.md) · [PRD](../product/PRD.md) |

> **Phase 4 implemented:** Clerk provides authentication and organization
> membership, the API enforces organization-scoped fixed roles, and the
> production migration has been applied and validated. See
> [ADR-0005](../decisions/ADR-0005-authentication-and-tenancy.md).

## 1. Purpose

This document defines Reconly's system boundary in C4 style: who uses it, which
external systems it depends on, what crosses each trust boundary, and what is
deliberately outside the system. It is the reference for scope and security
discussions.

## 2. Context diagram

```mermaid
flowchart LR
    User["Finance / AP user<br/>[Person]<br/>uploads CSV, reviews results"]
    Operator["Operator / developer<br/>[Person]<br/>deploys, migrates, monitors"]

    subgraph Reconly["Reconly system"]
        Web["Web dashboard<br/>[Container: React SPA]"]
        Api["Reconly API<br/>[Container: Axum service]"]
        Core["reconciliation-core<br/>[Component: Rust library]"]
        Db[("Reconly database<br/>[Container: PostgreSQL 16]")]
        Web -->|"HTTPS JSON / multipart"| Api
        Api -->|"function calls"| Core
        Api -->|"SQLx"| Db
    end

    Vercel["Vercel<br/>[External: static hosting]"]
    Render["Render<br/>[External: API hosting]"]
    Neon["Neon<br/>[External: PostgreSQL hosting]"]
    Clerk["Clerk<br/>[External: identity + organizations]"]
    GitHub["GitHub + Actions<br/>[External: source and CI]"]

    User -->|"uses in browser"| Web
    Operator -->|"operates"| Render
    Web -->|"served from"| Vercel
    Web -->|"signs in via"| Clerk
    Api -->|"verifies JWTs; webhooks"| Clerk
    Api -->|"runs on"| Render
    Db -->|"managed by"| Neon
    GitHub -->|"deploys web"| Vercel
    GitHub -->|"deploys API"| Render
```

## 3. Actors

| Actor | Type | Goals | Trust level |
| --- | --- | --- | --- |
| Finance / AP user | Human, primary | Sign in, select organization, upload exports, run reconciliation, review findings, export evidence | Authenticated by Clerk; authorized by local organization membership and fixed role |
| Reviewer | Human, may be the same person | Focus on results requiring manual review | Authenticated by Clerk; authorized by local organization membership and fixed role |
| Operator / developer | Human | Configure, deploy, migrate, monitor, roll back | Trusted; holds platform credentials outside the application |
| Automated CI | System actor | Build, test and deploy artefacts | Trusted via repository-scoped credentials |

Users may belong to multiple organizations. Each request carries one active
organization context, enforced through local membership and one of five fixed
application roles.

## 4. External systems

| System | Relationship | Data exchanged | Notes |
| --- | --- | --- | --- |
| Browser | Runtime client | Clerk sessions, CSV/PDF files, JSON API payloads, CSV downloads | Untrusted input; bearer token required |
| Vercel | Hosting | Static SPA assets | No financial data stored; build-time `VITE_API_URL` |
| Render | Hosting | API container traffic | Environment-provided secrets |
| Neon | Hosting | PostgreSQL connection and backups | Managed database; TLS required |
| Clerk | Identity provider | Sessions, JWTs, organization membership, webhook events | Identity data; no financial rows |
| GitHub / Actions | Source and delivery | Source code, build artefacts, deploy credentials | No production financial data in repository or CI logs |
| PostgreSQL 16 | Data store | Imports, invoices, payments, reconciliations, results | Managed instance; parameterised access only |

### Explicitly not integrated

- Banks, open-banking providers or statement APIs.
- Accounting systems, ERPs or bookkeeping platforms.
- Payment providers or payment execution rails.
- Email, messaging or notification services.
- LLM or AI providers (see [ADR-0004](../decisions/ADR-0004-ai-integration.md)).

## 5. Trust boundaries

```mermaid
flowchart TB
    subgraph TB1["TB1 — Untrusted client zone"]
        Browser["Browser / user input<br/>CSV/PDF content, form values"]
    end
    subgraph TB2["TB2 — Application zone"]
        Api["Axum API<br/>validation, orchestration"]
        Core["reconciliation-core<br/>pure logic"]
    end
    subgraph TB3["TB3 — Data zone"]
        Db[("PostgreSQL 16")]
    end
    subgraph TB4["TB4 — Delivery zone"]
        CI["GitHub Actions"]
        Hosts["Vercel / Render / Neon"]
    end

    Browser -->|"HTTPS; all input untrusted"| Api
    Api -->|"typed in-process calls"| Core
    Api -->|"parameterised SQL"| Db
    CI -->|"artefacts and env secrets"| Hosts
```

| Boundary | What crosses | Controls |
| --- | --- | --- |
| TB1 → TB2 | File bytes, multipart fields, JSON bodies | Extension/media-type checks, 10 MB limit, 10,000-row limit, header/mapping validation, row validation, config validation, CORS allow-list |
| TB2 internal | Validated records and config | Core accepts typed values; row errors are returned as data; no I/O in core |
| TB2 → TB3 | Inserts/selects of financial records | Parameterised queries, transactional writes, least-privilege credentials, no SQL in errors |
| TB2 → logs | Operational metadata | No supplier names, references, amounts or file contents |
| TB3 → TB2 | Persisted records and JSONB snapshots | Treated as trusted storage; still decoded into typed models |
| TB4 → runtime | Images, build output, environment variables | Secrets injected by platform; no credentials in repository |
| Runtime → user | Reports and CSV exports | Formula-injection escaping; no internal paths or stack traces |

### Data classification

| Data | Sensitivity | Handling |
| --- | --- | --- |
| Supplier names, invoice/payment references | Business confidential | Not logged; stored in PostgreSQL; returned only to the caller |
| Amounts, currencies, dates | Financial | Exact decimal handling; not logged; string transport |
| Uploaded CSV/PDF files | Confidential | CSV parsed in memory; PDF text/OCR processed in temporary files; raw files are not stored |
| Reconciliation reports | Confidential evidence | Persisted immutably; exported on request |
| Configuration/secrets | Secret | Environment variables only; never committed or returned |

## 6. Scope

### In scope

- CSV and reviewed PDF ingestion of supplier invoices and payments.
- Deterministic matching, duplicate detection, discrepancy classification,
  ambiguous/missing/unmatched reporting.
- Persisted reconciliation history and CSV export.
- Clerk-authenticated, organization-scoped web dashboard and REST API.
- Local Docker development and free-tier demonstration deployment.

### Out of scope

- Accounting, ERP, banking, payment or OCR integration.
- Multi-user accounts, roles, authentication, multi-tenancy.
- FX conversion or market data.
- Automated or scheduled reconciliation.
- Editing source records or persisted reports.
- AI/LLM features in the MVP.

## 7. Assumptions and constraints

- The deployment is operated by one trusted user or a small trusted team.
- The API is not exposed as a public multi-tenant service.
- Source CSVs are generated by the user's own systems and are not adversarial
  beyond ordinary malformed input.
- Platform TLS terminates public traffic.
- Free-tier hosting may sleep; persisted data remains intact.
- The database is reachable only through the platform's private networking or
  a protected connection string.

## 8. Evolution

Any new external integration, actor type or trust boundary requires:

1. an ADR describing the change and its security impact,
2. updates to this context diagram and the
   [architecture](architecture.md),
3. scope updates in the [PRD](../product/PRD.md) and
   [roadmap](../planning/roadmap.md).
