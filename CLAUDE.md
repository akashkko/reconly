# CLAUDE.md

Read and follow [`AGENTS.md`](AGENTS.md). It is the single source of truth for
architecture, coding standards, testing, security, documentation and Git
workflow.

Claude-specific notes:

- Use TDD for every behaviour change. Write the failing test first and show the
  real failure before implementing.
- Keep `reconciliation-core` free of HTTP, database and filesystem concerns.
- Never introduce floating-point arithmetic for money.
- Update the planning documents and `CHANGELOG.md` at the end of each phase.
- Do not create workflow, session, notebook or prompt-log documents in this
  repository.
- Before claiming completion, run the verification commands in `AGENTS.md` and
  report the actual output.
