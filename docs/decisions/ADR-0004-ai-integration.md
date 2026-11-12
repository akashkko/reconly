# ADR-0004 — Future Optional AI Integration

| Field | Value |
| --- | --- |
| Status | Proposed (future; not implemented in the MVP) |
| Date | 2026-11-12 |
| Deciders | Product / Architecture |
| Supersedes | None |
| Related | [ADR-0002](ADR-0002-reconciliation-engine.md) · [PRD](../product/PRD.md) · [Architecture](../architecture/architecture.md) |

## Context

Reconly's MVP is deterministic, explainable and has no AI features. Users may
eventually want help interpreting a large report, summarising findings for a
colleague, or drafting review questions. Large language models can produce
useful natural-language support for those tasks, but they are unsuitable for
financial decision-making: they are non-deterministic, can hallucinate, and
cannot provide reproducible evidence.

The question is not "can an LLM be added" but "under what boundary may an
advisory feature exist without weakening the trust guarantees of the product?"
This ADR records that boundary so future work does not drift into
LLM-driven reconciliation.

## Decision

**The MVP contains no LLM or AI integration.** Any future AI capability is
optional, advisory and strictly downstream of the deterministic engine.

### Non-negotiable prohibitions

An AI component must **never**:

- perform, alter or override matching;
- create, modify, round or infer monetary amounts;
- approve a payment or mark a result as resolved;
- resolve, dismiss or reclassify a discrepancy;
- write to reconciliation results or import data;
- act without explicit human review.

The deterministic engine remains the sole authority for status, criteria,
amounts and review flags.

### Permitted future scope

Only three advisory functions are in scope for consideration:

1. **Explanation assistance** — restate an existing explanation in plainer
   language, grounded solely in the stored result.
2. **Report summarisation** — summarise counts and themes across a report
   without adding findings.
3. **Review question generation** — suggest questions a reviewer might ask
   (for example, "confirm whether the supplier reference was mistyped").

### Required architecture

```mermaid
flowchart LR
    Web["Reconly web"] -->|"request advisory text"| Api["Reconly API"]
    Api -->|"read-only report context"| Advisory["Advisory AI service<br/>separate, optional"]
    Advisory -->|"suggestion + citations"| Api
    Api -->|"suggestion, clearly labelled"| Web
    Human["Human reviewer"] -->|"accepts, edits or ignores"| Web
    Api -->|"append-only audit event"| Audit[("Audit log")]
```

- **Separate service.** The advisory component is isolated from the API and
  core; it has no database write credentials and no ability to call
  reconciliation endpoints as a decision-maker.
- **Read-only, minimised context.** Only the specific result fields needed for
  the advisory task are sent. Raw CSV files, full imports, credentials and
  unrelated results are excluded. References and supplier names are minimised
  (redacted or aggregated) where the task does not require them.
- **Grounded output.** Suggestions cite the result IDs and criteria they refer
  to. Output is labelled as AI-generated advice, not fact.
- **Human approval.** No suggestion changes persisted data. Any follow-up is a
  human action outside the advisory feature.
- **Audit logging.** Each invocation records who requested it, which result IDs
  were included, the model/provider version, and the time — never the full
  financial payload.
- **Failure isolation.** If the advisory service is unavailable, the
  reconciliation workflow continues unchanged.
- **Opt-in.** The feature is disabled by default and can be switched off per
  deployment.
- **No training on user data.** Provider terms must prohibit training on
  submitted content; this is a deployment precondition.

## Alternatives considered

| Alternative | Why rejected |
| --- | --- |
| LLM-assisted matching in the engine | Breaks determinism, explainability and reproducibility; violates ADR-0002 |
| LLM as a fallback for ambiguous matches | Would effectively make financial decisions without provable evidence |
| Embedded chatbot with write tools | Expands the attack surface and risks unauthorised mutation of records |
| Fully autonomous reconciliation | Unacceptable for financial control; no human accountability |
| No AI ever | Defensible, but unnecessarily closes off useful, low-risk advisory help |
| On-premises model in the MVP | Adds infrastructure and operational cost far beyond MVP scope |

## Consequences

### Positive

- The MVP keeps its trust properties: deterministic, explainable, auditable.
- A future advisory feature has a clear, reviewable boundary.
- Data minimisation and human approval are designed in before any vendor
  selection.
- Users can benefit from plain-language help without surrendering control.

### Negative / trade-offs

- Advisory features will be less "magical" than an autonomous agent.
- Additional service, vendor review, privacy assessment and cost are required
  before implementation.
- Output quality depends on the model; hallucinations remain possible even
  within scope, so labelling and grounding are mandatory.

### Preconditions before implementation

1. A new ADR accepting the specific provider, data flow and retention terms.
2. A privacy review covering supplier names and financial references.
3. An audit log design reviewed for data minimisation.
4. Tests proving advisory output cannot mutate results or approve payments.
5. A feature flag and documented kill switch.

### Revisit criteria

Revisit this ADR if a future product requirement needs AI support, or if
provider terms, data-protection obligations or user expectations change. Any
revision must preserve every prohibition in this document.
