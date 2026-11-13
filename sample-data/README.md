# Sample reconciliation data

**These files are synthetic and fictional. They are the only data intended for
the public Reconly demo. Do not replace them with real financial records,
confidential business information or personal data.**

These files exercise every MVP finding. The primary currency is MYR; USD, EUR,
INR and GBP records are included to prove that currencies are handled
independently. Reconly never converts currencies: an invoice and payment match
only when their currency codes are equal.

Expected result with the default configuration (7-day window, 0.00 tolerance):

| Status              | Count | Records                                                        |
| ------------------- | ----: | -------------------------------------------------------------- |
| matched             |     7 | INV-1001, 1003, 1004, 1005, 1006, 1011, 1012                   |
| amount_discrepancy  |     1 | INV-1002 (25.00 MYR overpayment)                               |
| date_discrepancy    |     1 | INV-1013 (21 days)                                             |
| supplier_mismatch   |     1 | INV-1007                                                        |
| duplicate_payment   |     1 | second PAY-2005                                                 |
| duplicate_invoice   |     1 | second INV-1004                                                 |
| missing_payment     |     1 | INV-1008                                                        |
| unmatched_payment   |     1 | PAY-2009 (invoice INV-9999 not imported)                        |
| ambiguous_match     |     1 | PAY-2008 has no invoice reference; INV-1009 is the only candidate |

Matched value by currency:

| Currency | Matched value |
| -------- | ------------: |
| MYR      |      8,490.50 |
| USD      |      1,250.00 |
| EUR      |      1,800.00 |
| INR      |     45,000.00 |
| GBP      |        760.00 |

Variance by currency: MYR 25.00. Review required: 8 findings.

To use the files, upload `invoices.csv` as the invoice import and
`payments.csv` as the payment import from the New reconciliation page.
