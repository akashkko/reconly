# ADR-0003 — Financial Precision

| Field | Value |
| --- | --- |
| Status | Accepted |
| Date | 2026-11-12 |
| Deciders | Product / Architecture |
| Supersedes | None |
| Related | [Database design](../architecture/database-design.md) · [ADR-0002](ADR-0002-reconciliation-engine.md) · [API contract](../architecture/api-contract.md) |

## Context

Reconly compares monetary values and reports variances. Binary floating point
cannot represent most decimal fractions exactly: `0.1 + 0.2` is not `0.3`, and
comparisons against a tolerance can flip on representation error. In a
reconciliation product, a one-cent discrepancy is a real finding and must not
be created or hidden by the arithmetic layer.

Money appears in five places:

1. CSV input (`amount`),
2. the Rust domain model and matching comparisons,
3. JSON transport,
4. PostgreSQL storage,
5. browser formatting.

The system must use one consistent, exact representation and a clear rule for
rounding and scale.

## Decision

### Rust: `rust_decimal::Decimal`

- All monetary values in `reconciliation-core` and `apps/api` use
  `rust_decimal::Decimal`.
- Binary floating point (`f32`, `f64`) is forbidden for money anywhere in the
  repository, including tests, fixtures and TypeScript.
- Decimal values are compared and summed exactly. Variance is computed as
  `payment - invoice`; absolute variance is compared to tolerance.
- `rust_decimal` is configured with the `serde-with-str` feature so JSON
  serialisation and deserialisation use strings.

### PostgreSQL: `NUMERIC(18,2)`

- Monetary columns (`invoices.amount`, `payments.amount`,
  `reconciliations.amount_tolerance`, and the result amount columns) are
  `NUMERIC(18,2)`.
- `NUMERIC` is exact base-10 storage, unlike `REAL`/`DOUBLE PRECISION`.
- The precision supports up to 16 integer digits and exactly two decimal
  places. Because accepted inputs have at most two decimal places, persistence
  is lossless. A value with more integer digits than the column allows is
  rejected by PostgreSQL rather than rounded.
- SQLx maps `NUMERIC` to `rust_decimal::Decimal` without a float round trip.

### API: decimal strings

- Every monetary field in requests and responses is a JSON string:
  `"amount_tolerance": "0.00"`, `"amount": "1200.00"`,
  `"matched_by_currency": { "MYR": "8490.50", "USD": "1250.00" }`.
- JSON numbers are not used because JavaScript parses them as IEEE-754 doubles.
- TypeScript treats amounts as opaque strings. It may format them for display
  but must not perform arithmetic on them.

### Rounding and scale policy

- **No implicit rounding of imported amounts.** A value with more than two
  decimal places is a validation error (`amount '1.001' has more than two
  decimal places`), not silently rounded.
- **No rounding in matching.** Tolerance and variance comparisons use the exact
  decimal values supplied.
- **Tolerance input** must be non-negative and have at most two decimal places;
  it is also stored as `NUMERIC(18,2)`.
- **Display and export** format to exactly two decimal places
  (`{:.2}` on a normalised decimal), which is presentation only and does not
  alter stored values.
- **Currency symbols and separators** may be stripped during parsing
  (`£1,200.50` → `1200.50`), but the numeric value must remain exact and
  positive.
- **No FX conversion.** Currencies are compared as exact codes; no rate is
  applied. Summary values are grouped per currency (`matched_by_currency`,
  `variance_by_currency`) so amounts in MYR, USD, EUR, INR, GBP or any other
  ISO code are never summed across currencies.

## Alternatives considered

| Alternative | Why rejected |
| --- | --- |
| `f64` / `f32` for money | Representation error causes incorrect equality and variance results; unacceptable for reconciliation |
| Integer minor units (`i64` cents) | Exact, but requires currency-specific exponent handling, complicates variable-scale tolerance input, and pushes conversion logic into every layer |
| `bigdecimal` crate | Exact, but heavier and unnecessary at 2-decimal scale; `rust_decimal` is sufficient and integrates with SQLx and Serde |
| Store as `TEXT` in PostgreSQL | Avoids precision loss but loses numeric comparison, constraints and indexing for amounts |
| Float in DB (`DOUBLE PRECISION`) | Same representation problem as `f64`; also breaks exact `NUMERIC` comparisons |
| JavaScript `number` in transport | Silent precision loss on large values and decimal fractions |
| Round silently at import | Hides data-quality problems and can fabricate a match or discrepancy |

## Consequences

### Positive

- Arithmetic, matching and variance reporting are exact and reproducible.
- The same value is represented consistently across CSV, Rust, JSON and SQL.
- Validation surfaces precision problems to the user instead of hiding them.
- TypeScript cannot accidentally coerce amounts to binary floats.

### Negative / trade-offs

- Decimal strings require explicit formatting in the UI and extra care in
  TypeScript types (`string`, not `number`).
- `NUMERIC(18,2)` caps magnitude; very large values are rejected at
  persistence. MVP inputs are expected to be well within this range.
- `rust_decimal` has a finite precision (28–29 significant digits); operations
  far outside SMB amounts would need review, but are not expected.
- Two decimal places assumes the currencies used have two minor-unit digits.
  Zero- and three-decimal currencies would need a future ADR.

### Enforcement

- Code review rejects floating-point use for money.
- Property tests assert decimal exactness and that amount comparisons respect
  tolerance boundaries exactly.
- The API OpenAPI schema documents monetary fields as strings.
- Database columns use `NUMERIC`, verified by migration review.
