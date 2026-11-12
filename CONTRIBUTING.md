# Contributing to Reconly

Reconly is an MVP, but the same engineering standards apply as in a production
repository.

## Before you start

- Read [AGENTS.md](AGENTS.md) for architecture, coding, testing, security and
  documentation rules.
- Read the relevant ADR before changing matching, money handling or the API
  boundary.
- Check [docs/planning/task-tracker.md](docs/planning/task-tracker.md) for known
  issues and outstanding work.

## Development workflow

1. Create a focused branch from `main`.
2. Write a failing test for the behaviour you are changing.
3. Implement the smallest change that makes the test pass.
4. Refactor with tests green.
5. Update planning documents and `CHANGELOG.md` for user-visible changes.
6. Run the full verification suite below.
7. Open a pull request with motivation, changes, verification evidence and
   known limitations.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test --workspace
npm --prefix apps/web run typecheck
npm --prefix apps/web run test:run
npm --prefix apps/web run build
```

API integration tests use `sqlx::test`, which creates a fresh database per
test. The database user must be allowed to create databases.

## Commit style

Use conventional prefixes and keep commits focused:

```text
feat: add date-window discrepancy explanation
fix: prevent cross-currency summary totals
test: cover reference-less ambiguous matches
docs: update API contract for multi-currency summary
chore: pin Docker base images
```

Do not commit secrets, `.env` files, sample bank data, `target/`,
`node_modules/` or generated screenshots without a documentation purpose.

## Architectural changes

- Add a new sequential ADR; never rewrite an accepted decision.
- Keep `reconciliation-core` free of HTTP, database, clock, environment and
  frontend dependencies.
- Do not add an LLM, authentication, multi-tenancy, bank integration or other
  out-of-scope feature without product approval.
- New dependencies need a concrete MVP justification.

## Code review checklist

- Financial arithmetic uses `Decimal`; amounts are strings in JSON and
  TypeScript.
- Matching remains deterministic and explainable.
- Every result retains criteria and an explanation.
- Reference-less payments are never auto-approved.
- Currencies are not converted or summed across currencies.
- Inputs are validated at the API boundary.
- Upload limits, SQL parameterisation and CSV injection defences are intact.
- Tests were actually executed and pass.
