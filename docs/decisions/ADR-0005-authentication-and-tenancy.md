# ADR-0005 — Managed Authentication and Organization Multi-Tenancy

| Field | Value |
| --- | --- |
| Status | Accepted (Phase 4 implemented and merged; production migration applied and validated) |
| Date | 2026-11-13 |
| Deciders | Product / Architecture |
| Supersedes | None |
| Related | Phase 4 planning specification (local, intentionally gitignored) — [Architecture](../architecture/architecture.md) — [Security policy](../../SECURITY.md) |

## Context

Before Phase 4, Reconly was a single-tenant, single-user deployment with no
authentication. Every business API route and database query was global. Phase 4
introduced user accounts, Clerk-managed organizations, five application roles
and verified tenant isolation without discarding existing financial records.

The constraints are:

- Clerk is the managed identity provider; custom password storage is prohibited.
- The Rust API must remain authoritative for application permissions.
- Existing production data must be preserved and assigned to a legacy
  organization.
- Production migrations require an explicit controlled process and maintenance window.
- Clerk webhooks are asynchronous and may arrive out of order, be delayed,
  duplicated or fail.
- Swagger/OpenAPI must not expose business operations publicly in production.

## Decision

Adopt Clerk for identity, sessions, email verification, password recovery,
profiles, organization creation/switching and identity membership. Reconly will:

1. Verify Clerk session JWTs locally using cached JWKS and an explicit issuer,
   authorized-party, algorithm and time validation policy.
2. Keep the five application roles (`OWNER`, `ADMIN`, `FINANCE_MANAGER`,
   `FINANCE_EXECUTIVE`, `VIEWER`) and a fixed permission matrix in Rust. Runtime
   role-permission editing is deferred to a future phase.
3. Put `organization_id` on every business table and enforce composite foreign
   keys so cross-organization parent references are impossible.
4. Establish the initial `OWNER` only through an explicit, transactional
   creator-provisioning request verified against Clerk's organization
   `created_by`. Webhook order never determines ownership.
5. Enforce at most one active Owner with a partial unique index and at least one
   for an active organization through a deferred check and transactional
   provisioning; include transactional ownership transfer and last-owner
   protection.
6. Process Clerk webhooks through a durable `PENDING`/`AWAITING_DEPENDENCY`/
   `PROCESSING`/`PROCESSED`/`FAILED` state machine with atomic claims,
   current-state recovery, idempotent side effects, stale recovery and operator
   retry. Never store full webhook payloads; use the narrow encrypted fallback
   only for audit-only invitation metadata.
7. Run production migrations only during a maintenance window that blocks all
   business API access, reads included, through an explicitly triggered migration
   job, not API startup, with Neon snapshot/`pg_dump`, row-count verification and
   rollback by restore.
8. Keep membership revocation effective at request time, reconcile missed
   webhook revocations through a paginated Clerk Backend API job with safe
   backoff, and never auto-reactivate revoked memberships through JIT
   provisioning.
9. Disable Swagger/OpenAPI entirely in production; local development may enable
   them.
10. On frontend `401`, force one token refresh and retry once; redirect to
    sign-in only for genuinely invalid or expired sessions and keep `403`
    permission errors separate.
11. Manage invitations and member removal through Reconly backend endpoints that
    call Clerk's Backend API; Clerk's default organization role is not the
    authorization source.
12. Reconcile Clerk and local memberships every 15 minutes with complete
    paginated listings, rate-limit/backoff handling and last-complete tracking;
    revoke nothing from an incomplete listing.
13. Expose failed webhook inspection/retry only through a disabled-by-default
    endpoint protected by a shared `OPS_ADMIN_TOKEN` with constant-time digest
    comparison, rate limiting, rotation and audited shared-token attribution.
14. Recover failed webhook events by re-fetching current Clerk state using stored
    object IDs; use a 30-day minimal encrypted fallback only for audit-only
    invitation data Clerk can no longer supply.
15. Hold membership events in `AWAITING_DEPENDENCY` until their user and
    organization exist, fetch missing parents from Clerk, and never persist an
    invalid parent reference or grant `OWNER` through recovery.
16. Return `503` with `Retry-After` for fresh concurrent webhook processing
    conflicts and test the provider retry path.
17. Document Clerk Hobby limits (100 production / 50 development MROs, 20 members
    per organization without the B2B add-on) as deployment constraints.
18. Use deterministic unique audit `event_key` values so webhook, reconciliation
    and provisioning retries cannot duplicate audit rows.

## Consequences

Positive:

- Tenant isolation is enforced by SQL predicates and database relationships,
  not frontend filtering.
- Application roles remain independent of Clerk's default organization roles.
- Existing records can be preserved without a destructive reset.
- Asynchronous Clerk delivery cannot assign ownership or permanently skip a
  failed event; failed events are recoverable from current Clerk state without
  retaining full payloads.
- Out-of-order memberships wait safely and eventually synchronize without
  invalid parent rows.
- Production migration, maintenance exposure and documentation exposure are
  explicit operational gates.
- The shared operator surface has constant-time authentication, rate limiting,
  rotation and an audit trail.

Trade-offs:

- Additional database tables, composite keys and indexes are required.
- Clerk webhooks and a reconciliation job add operational state.
- Fixed permissions cannot be customized until a future phase.
- The old unauthenticated API cannot safely coexist with the final schema after
  `organization_id` becomes `NOT NULL`; rollout requires a controlled
  maintenance window that blocks all business API access, not only writes.
- Clerk's Backend API is required for provisioning, invitations, member removal
  and reconciliation jobs.

## Rejected alternatives

| Alternative | Why rejected |
| --- | --- |
| Custom password/session implementation | Explicitly out of scope; creates avoidable credential and session risk |
| Trust Clerk `org_role` for financial permissions | Clerk's default roles do not model the five Reconly roles |
| Assign Owner from the first membership webhook | Webhook order is not trustworthy; an invite or retry could create the wrong owner |
| Run migrations automatically at API startup | Prevents independent backup/verification and mixes schema changes with serving traffic |
| Global uniqueness for templates, imports and exception references | Leaks cross-tenant existence and blocks valid same-name resources |
| Application filtering only, no composite FKs | Allows accidental cross-org parent links and weakens defense in depth |
| Editable permission matrix in Phase 4 | Expands the security surface and delays the critical tenancy rollout |
| Store full webhook payloads for retries | Retains unnecessary personal data and creates a high-value breach target; current Clerk state plus IDs is sufficient |
| Replay only the stored event body on retry | Stale events can overwrite newer authoritative state; Clerk current state must win |
| Revoke memberships from an incomplete paginated listing | Missing pages or rate limits would revoke valid members |
| Use a Clerk user role for operator webhook access | Blurs tenant permissions with platform operations and weakens attribution boundaries |
| Maintenance mode that blocks only writes | Reads, search, analytics and exports would remain exposed during migration |
| Activate an organization without an Owner | Leaves an ownerless tenant and undefined recovery responsibility |

## Implementation status

Phase 4 is implemented on `main`. The production schema is at migration version
4, the legacy workspace is active, all existing financial rows are assigned to
it, and the API enforces Clerk authentication, local organization membership,
fixed roles, tenant-scoped queries and the webhook/reconciliation recovery
paths. Vercel uses the Clerk development instance for the portfolio demo;
production should switch all environments to a Clerk production instance before
handling real financial data.
