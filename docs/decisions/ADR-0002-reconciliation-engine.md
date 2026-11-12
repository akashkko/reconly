# ADR-0002 — Deterministic Reconciliation Engine

| Field | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-11-12 |
| Deciders | Product / Architecture |
| Supersedes | None |
| Related | [Data flow](../architecture/data-flow.md) · [Architecture](../architecture/architecture.md) · [ADR-0004](ADR-0004-ai-integration.md) |

## Context

Reconly compares supplier invoices with payments. The output is used to decide
whether money has moved correctly, so a wrong "matched" is materially worse than
an honest "needs review". The MVP serves SMB users without accounting-system
integration and must be explainable enough to defend to an auditor or a
bookkeeper.

Two broad approaches were possible:

1. **Deterministic rule-based matching** using explicit keys, thresholds and a
   fixed decision order.
2. **Probabilistic or model-based matching** using fuzzy string similarity,
   weighted scores, or a learned classifier.

The second approach can increase automation on messy data, but it makes
outcomes harder to explain, harder to reproduce, and prone to confident errors.
It also requires training data the MVP does not have.

## Decision

Use a deterministic, explainable rule engine implemented in
`crates/reconciliation-core`. The decision order is fixed and documented:

1. **Duplicate invoices** — same normalised invoice number, normalised
   supplier and currency. The earliest row remains eligible; later rows are
   `duplicate_invoice` and require review.
2. **Duplicate payments** — same normalised supplier, exact amount, exact
   currency, compatible references and dates within the window. Later rows are
   `duplicate_payment` and require review.
3. **Reference matching** — payments that quote an invoice reference are
   matched by normalised reference. Supplier disambiguates multiple candidates.
   A single supplier match is selected; a single remaining candidate with a
   different supplier is selected and classified as a supplier mismatch;
   otherwise the result is `ambiguous_match`.
4. **Discrepancy priority** — for a chosen pair, evaluate currency, supplier,
   amount and date in that order. The first failure determines
   `currency_mismatch`, `supplier_mismatch`, `amount_discrepancy` or
   `date_discrepancy`; all passing yields `matched`.
5. **No reference means no auto-match** — a payment without an invoice
   reference is never `matched`. One supplier/amount/currency/date candidate is
   `ambiguous_match`; several are ambiguous; none is `unmatched_payment`.
6. **Missing payments** — unconsumed, non-duplicate invoices become
   `missing_payment`.
7. **Evidence on every result** — status, records, criteria, explanation and
   `review_required`.

The engine never matches on amount alone. Amount is one criterion among
currency, supplier, date and an explicit invoice reference.

### Explicit non-goals

- No fuzzy string scoring, edit distance, phonetic matching or ML inference.
- No probabilistic confidence values presented as truth.
- No LLM involvement in matching (see [ADR-0004](ADR-0004-ai-integration.md)).
- No auto-resolution of discrepancies.

## Alternatives considered

| Alternative | Why rejected |
| --- | --- |
| Exact amount + date matching only | Ignores supplier and reference, producing false matches; explicitly prohibited |
| Fuzzy supplier/reference similarity with a score threshold | Tuneable but unexplainable at the margin; a 0.87 score is not defensible evidence and changes behaviour as thresholds are adjusted |
| Weighted scoring across criteria | Produces plausible rankings but obscures the deciding criterion; hard to reproduce across code changes |
| Supervised ML classifier | Requires labelled reconciliation data the MVP does not have; opaque, non-deterministic across model versions, and overkill for the data volume |
| LLM-assisted matching | Violates determinism, explainability and data-minimisation constraints; unacceptable for financial decisions |
| Manual-only reconciliation (no automation) | Provides no product value beyond a spreadsheet |
| Auto-match reference-less payments when unique | Tempting but unsafe: a unique supplier/amount/date coincidence is not proof of payment. Kept as `ambiguous_match` requiring review |

## Consequences

### Positive

- Every outcome is reproducible from the stored inputs and configuration.
- Explanations map directly to criteria a user can verify.
- Property tests can assert invariants such as "no amount-only match" and
  "date-window boundary is deterministic".
- The core has no infrastructure dependencies and is fast to test.
- Users can trust that "matched" means all criteria passed, not that a score
  crossed a threshold.

### Negative / trade-offs

- More results require manual review than a fuzzy system might produce,
  especially for reference-less payments and near-miss supplier names.
- Real-world messiness (abbreviations, misspellings outside the legal-suffix
  rules) is not automatically absorbed.
- Deterministic normalisation rules must be documented and maintained; changing
  them changes historical comparability (existing reports remain snapshots).
- Duplicate detection is conservative: same amount and supplier on the same day
  with different references is not flagged as a duplicate, which may miss some
  true duplicates but avoids false positives.

### Invariants to preserve

- `matched` requires a matched invoice reference and all criteria passing.
- A payment without a reference is never `matched`.
- The same inputs and configuration produce the same output and ordering.
- Every result carries criteria and an explanation.
- Duplicate invoices and duplicate payments require review.

### Revisit criteria

Revisit only with a new ADR if:

- users systematically cannot reconcile due to naming/format variance, and
- a deterministic normalisation or mapping solution has been exhausted, and
- the alternative remains reproducible and explainable, with human approval for
  any non-exact decision.
