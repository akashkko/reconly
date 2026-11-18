use std::collections::{BTreeMap, HashMap};

use rust_decimal::Decimal;

use crate::error::CoreError;
use crate::model::{
    is_supported_currency, max_amount, InvoiceRecord, MatchCriteria, PaymentRecord,
    ReconciliationConfig, ReconciliationReport, ReconciliationResult, ReconciliationStatus,
    ReconciliationSummary,
};
use crate::normalize::{is_empty_reference, normalize_reference, normalize_supplier};

const MAX_DATE_WINDOW_DAYS: u32 = 365;

/// Runs a deterministic reconciliation.
///
/// The rules are deliberately simple and explainable:
/// 1. Duplicate invoices and payments are detected first.
/// 2. Exact-reference/exact-supplier matches are prioritized so a later
///    definitive payment cannot be blocked by an earlier ambiguous or
///    mismatched one.
/// 3. Amount, currency and date criteria are then evaluated and the most
///    specific discrepancy is reported.
/// 4. Ambiguous, supplier-mismatched and currency-mismatched outcomes do not
///    consume the invoice; it remains available for a definitive payment.
/// 5. Payments without an invoice reference are never auto-approved. A unique
///    supplier/amount/date candidate is reported as ambiguous and requires
///    manual review.
/// 6. Invoices still unmatched at the end are reported as missing payments.
pub fn reconcile(
    invoices: &[InvoiceRecord],
    payments: &[PaymentRecord],
    config: &ReconciliationConfig,
) -> Result<ReconciliationReport, CoreError> {
    validate_config(config)?;
    validate_inputs(invoices, payments)?;

    let invoice_suppliers: Vec<String> = invoices
        .iter()
        .map(|invoice| normalize_supplier(&invoice.supplier_name))
        .collect();
    let payment_suppliers: Vec<String> = payments
        .iter()
        .map(|payment| normalize_supplier(&payment.supplier_name))
        .collect();

    let mut summary = ReconciliationSummary {
        invoices_total: invoices.len(),
        payments_total: payments.len(),
        ..ReconciliationSummary::default()
    };
    let mut results = Vec::new();
    let mut consumed = vec![false; invoices.len()];

    let duplicate_invoices =
        mark_duplicate_invoices(invoices, &invoice_suppliers, &mut results, &mut summary)?;
    let duplicate_payments =
        mark_duplicate_payments(payments, &payment_suppliers, config.date_window_days);
    let invoice_index = index_invoices(invoices);
    let supplier_index = index_invoices_by_supplier_currency(invoices, &invoice_suppliers);
    let mut payment_results: Vec<Option<ReconciliationResult>> = vec![None; payments.len()];

    for (position, payment) in payments.iter().enumerate() {
        if duplicate_payments[position] {
            continue;
        }
        if let Some(result) = match_exact_reference(
            invoices,
            payment,
            &payment_suppliers[position],
            &invoice_suppliers,
            &invoice_index,
            &mut consumed,
            &duplicate_invoices,
            config,
        ) {
            payment_results[position] = Some(result);
        }
    }

    for (position, payment) in payments.iter().enumerate() {
        let result = if let Some(result) = payment_results[position].take() {
            result
        } else if duplicate_payments[position] {
            duplicate_payment_result(payment)
        } else if has_usable_reference(payment) {
            match_payment(
                invoices,
                payment,
                &payment_suppliers[position],
                &invoice_suppliers,
                &invoice_index,
                &mut consumed,
                &duplicate_invoices,
                config,
            )
        } else {
            match_without_reference(
                invoices,
                payment,
                &payment_suppliers[position],
                &supplier_index,
                &mut consumed,
                &duplicate_invoices,
                config,
            )
        };
        push_result(&mut results, &mut summary, result)?;
    }

    for (position, invoice) in invoices.iter().enumerate() {
        if consumed[position] || duplicate_invoices[position] {
            continue;
        }
        let result = ReconciliationResult {
            status: ReconciliationStatus::MissingPayment,
            invoice: Some(invoice.clone()),
            payment: None,
            criteria: MatchCriteria {
                invoice_reference_matched: true,
                supplier_matched: true,
                amount_matched: true,
                currency_matched: true,
                possible_match_count: 0,
                ..MatchCriteria::default()
            },
            explanation: format!(
                "No matching payment was found for invoice '{}' from supplier '{}' ({} {}).",
                invoice.invoice_number,
                invoice.supplier_name,
                money(invoice.amount),
                invoice.currency
            ),
            review_required: true,
        };
        push_result(&mut results, &mut summary, result)?;
    }

    Ok(ReconciliationReport { results, summary })
}

fn validate_config(config: &ReconciliationConfig) -> Result<(), CoreError> {
    if config.date_window_days > MAX_DATE_WINDOW_DAYS {
        return Err(CoreError::InvalidConfig(format!(
            "date_window_days must be between 0 and {MAX_DATE_WINDOW_DAYS}"
        )));
    }
    if config.amount_tolerance < Decimal::ZERO {
        return Err(CoreError::InvalidConfig(
            "amount_tolerance must not be negative".to_string(),
        ));
    }
    if config.amount_tolerance.normalize().scale() > 2 {
        return Err(CoreError::InvalidConfig(
            "amount_tolerance must have at most two decimal places".to_string(),
        ));
    }
    if config.amount_tolerance > max_amount() {
        return Err(CoreError::InvalidConfig(
            "amount_tolerance exceeds the maximum supported amount".to_string(),
        ));
    }
    Ok(())
}

fn validate_inputs(
    invoices: &[InvoiceRecord],
    payments: &[PaymentRecord],
) -> Result<(), CoreError> {
    for invoice in invoices {
        validate_amount(
            invoice.amount,
            "invoice",
            invoice.source_row,
            &invoice.invoice_number,
        )?;
        if normalize_reference(&invoice.invoice_number).is_empty() {
            return Err(CoreError::InvalidInput(format!(
                "invoice at source row {} has an empty normalised reference",
                invoice.source_row
            )));
        }
        if !is_supported_currency(&invoice.currency) {
            return Err(CoreError::InvalidInput(format!(
                "invoice '{}' has unsupported currency '{}'",
                invoice.invoice_number, invoice.currency
            )));
        }
    }
    for payment in payments {
        validate_amount(
            payment.amount,
            "payment",
            payment.source_row,
            payment
                .payment_reference
                .as_deref()
                .unwrap_or("without reference"),
        )?;
        if !is_supported_currency(&payment.currency) {
            return Err(CoreError::InvalidInput(format!(
                "payment at source row {} has unsupported currency '{}'",
                payment.source_row, payment.currency
            )));
        }
    }
    Ok(())
}

fn validate_amount(
    amount: Decimal,
    kind: &str,
    source_row: usize,
    label: &str,
) -> Result<(), CoreError> {
    if amount <= Decimal::ZERO {
        return Err(CoreError::InvalidInput(format!(
            "{kind} '{label}' at source row {source_row} must have a positive amount"
        )));
    }
    if amount.normalize().scale() > 2 {
        return Err(CoreError::InvalidInput(format!(
            "{kind} '{label}' at source row {source_row} has more than two decimal places"
        )));
    }
    if amount > max_amount() {
        return Err(CoreError::InvalidInput(format!(
            "{kind} '{label}' at source row {source_row} exceeds the maximum supported amount"
        )));
    }
    Ok(())
}

fn mark_duplicate_invoices(
    invoices: &[InvoiceRecord],
    invoice_suppliers: &[String],
    results: &mut Vec<ReconciliationResult>,
    summary: &mut ReconciliationSummary,
) -> Result<Vec<bool>, CoreError> {
    let mut duplicate = vec![false; invoices.len()];
    let mut groups: HashMap<(String, String, String), Vec<usize>> = HashMap::new();

    for (position, invoice) in invoices.iter().enumerate() {
        let key = (
            normalize_reference(&invoice.invoice_number),
            invoice_suppliers[position].clone(),
            invoice.currency.clone(),
        );
        groups.entry(key).or_default().push(position);
    }

    let mut groups: Vec<Vec<usize>> = groups.into_values().collect();
    groups.sort_by_key(|indices| indices.first().copied().unwrap_or(usize::MAX));

    for indices in groups {
        if indices.len() < 2 {
            continue;
        }
        for &position in indices.iter().skip(1) {
            duplicate[position] = true;
            let invoice = &invoices[position];
            let result = ReconciliationResult {
                status: ReconciliationStatus::DuplicateInvoice,
                invoice: Some(invoice.clone()),
                payment: None,
                criteria: MatchCriteria {
                    invoice_reference_matched: true,
                    supplier_matched: true,
                    amount_matched: true,
                    currency_matched: true,
                    possible_match_count: 0,
                    ..MatchCriteria::default()
                },
                explanation: format!(
                    "Invoice number '{}' appears more than once for supplier '{}'. This row duplicates an earlier invoice (CSV row {}) and requires manual review.",
                    invoice.invoice_number,
                    invoice.supplier_name,
                    invoices[indices[0]].source_row
                ),
                review_required: true,
            };
            push_result(results, summary, result)?;
        }
    }

    Ok(duplicate)
}

fn mark_duplicate_payments(
    payments: &[PaymentRecord],
    payment_suppliers: &[String],
    date_window_days: u32,
) -> Vec<bool> {
    let mut duplicate = vec![false; payments.len()];
    let mut buckets: HashMap<(String, Decimal, String), Vec<usize>> = HashMap::new();

    for (position, payment) in payments.iter().enumerate() {
        let key = (
            payment_suppliers[position].clone(),
            payment.amount,
            payment.currency.clone(),
        );

        if let Some(candidates) = buckets.get(&key) {
            for &earlier in candidates {
                let earlier_payment = &payments[earlier];
                let day_difference = (payment.payment_date - earlier_payment.payment_date)
                    .num_days()
                    .abs();
                if day_difference <= i64::from(date_window_days)
                    && references_compatible(
                        payment.invoice_reference.as_deref(),
                        earlier_payment.invoice_reference.as_deref(),
                    )
                {
                    duplicate[position] = true;
                    break;
                }
            }
        }

        buckets.entry(key).or_default().push(position);
    }

    duplicate
}

fn usable_reference(reference: Option<&str>) -> Option<&str> {
    reference.filter(|value| !is_empty_reference(value))
}

fn has_usable_reference(payment: &PaymentRecord) -> bool {
    usable_reference(payment.invoice_reference.as_deref()).is_some()
}

fn references_compatible(left: Option<&str>, right: Option<&str>) -> bool {
    match (usable_reference(left), usable_reference(right)) {
        (Some(left), Some(right)) => normalize_reference(left) == normalize_reference(right),
        (None, None) => true,
        _ => false,
    }
}

fn index_invoices(invoices: &[InvoiceRecord]) -> HashMap<String, Vec<usize>> {
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for (position, invoice) in invoices.iter().enumerate() {
        index
            .entry(normalize_reference(&invoice.invoice_number))
            .or_default()
            .push(position);
    }
    index
}

fn index_invoices_by_supplier_currency(
    invoices: &[InvoiceRecord],
    invoice_suppliers: &[String],
) -> HashMap<(String, String), Vec<usize>> {
    let mut index: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for (position, invoice) in invoices.iter().enumerate() {
        index
            .entry((
                invoice_suppliers[position].clone(),
                invoice.currency.clone(),
            ))
            .or_default()
            .push(position);
    }
    index
}

#[allow(clippy::too_many_arguments)]
fn match_exact_reference(
    invoices: &[InvoiceRecord],
    payment: &PaymentRecord,
    payment_supplier: &str,
    invoice_suppliers: &[String],
    invoice_index: &HashMap<String, Vec<usize>>,
    consumed: &mut [bool],
    duplicate_invoices: &[bool],
    config: &ReconciliationConfig,
) -> Option<ReconciliationResult> {
    let reference = usable_reference(payment.invoice_reference.as_deref())?;
    let candidates = invoice_index.get(&normalize_reference(reference))?;
    let available: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|&position| !consumed[position] && !duplicate_invoices[position])
        .collect();
    let exact: Vec<usize> = available
        .into_iter()
        .filter(|&position| invoice_suppliers[position] == payment_supplier)
        .collect();

    if exact.len() != 1 {
        return None;
    }

    let position = exact[0];
    let result = evaluate_pair(&invoices[position], payment, config);
    if !matches!(
        result.status,
        ReconciliationStatus::SupplierMismatch | ReconciliationStatus::CurrencyMismatch
    ) {
        consumed[position] = true;
    }
    Some(result)
}

#[allow(clippy::too_many_arguments)]
fn match_payment(
    invoices: &[InvoiceRecord],
    payment: &PaymentRecord,
    payment_supplier: &str,
    invoice_suppliers: &[String],
    invoice_index: &HashMap<String, Vec<usize>>,
    consumed: &mut [bool],
    duplicate_invoices: &[bool],
    config: &ReconciliationConfig,
) -> ReconciliationResult {
    match usable_reference(payment.invoice_reference.as_deref()) {
        Some(reference) => {
            let key = normalize_reference(reference);
            let candidates = invoice_index.get(&key);
            let available: Vec<usize> = candidates
                .map(|positions| {
                    positions
                        .iter()
                        .copied()
                        .filter(|&position| !consumed[position] && !duplicate_invoices[position])
                        .collect()
                })
                .unwrap_or_default();

            if available.is_empty() {
                let reason = match candidates {
                    None => "no invoice with that number was imported",
                    Some(positions) if positions.iter().any(|&position| consumed[position]) => {
                        "the referenced invoice has already been matched"
                    }
                    Some(positions)
                        if positions
                            .iter()
                            .any(|&position| duplicate_invoices[position]) =>
                    {
                        "the referenced invoice is a duplicate"
                    }
                    Some(_) => "no available invoice matches that reference",
                };
                return ReconciliationResult {
                    status: ReconciliationStatus::UnmatchedPayment,
                    invoice: None,
                    payment: Some(payment.clone()),
                    criteria: MatchCriteria {
                        invoice_reference_matched: false,
                        possible_match_count: 0,
                        ..MatchCriteria::default()
                    },
                    explanation: format!(
                        "Payment {} references invoice '{}', but {reason}.",
                        payment_reference_label(payment),
                        reference
                    ),
                    review_required: true,
                };
            }

            let supplier_matches: Vec<usize> = available
                .iter()
                .copied()
                .filter(|&position| invoice_suppliers[position] == payment_supplier)
                .collect();

            let chosen = if supplier_matches.len() == 1 {
                Some(supplier_matches[0])
            } else if supplier_matches.is_empty() && available.len() == 1 {
                Some(available[0])
            } else {
                None
            };

            match chosen {
                Some(position) => {
                    let result = evaluate_pair(&invoices[position], payment, config);
                    if !matches!(
                        result.status,
                        ReconciliationStatus::SupplierMismatch
                            | ReconciliationStatus::CurrencyMismatch
                    ) {
                        consumed[position] = true;
                    }
                    result
                }
                None => {
                    let count = available.len();
                    let explanation = if supplier_matches.len() > 1 {
                        format!(
                            "Payment {} references invoice '{}', which matches {count} imported invoices with the same supplier. The reference is ambiguous and requires manual review.",
                            payment_reference_label(payment),
                            reference
                        )
                    } else {
                        format!(
                            "Payment {} references invoice '{}', which matches {count} imported invoices with different suppliers. The reference is ambiguous and requires manual review.",
                            payment_reference_label(payment),
                            reference
                        )
                    };
                    ReconciliationResult {
                        status: ReconciliationStatus::AmbiguousMatch,
                        invoice: None,
                        payment: Some(payment.clone()),
                        criteria: MatchCriteria {
                            invoice_reference_matched: true,
                            possible_match_count: count,
                            ..MatchCriteria::default()
                        },
                        explanation,
                        review_required: true,
                    }
                }
            }
        }
        None => match_without_reference(
            invoices,
            payment,
            payment_supplier,
            &HashMap::new(),
            consumed,
            duplicate_invoices,
            config,
        ),
    }
}

fn match_without_reference(
    invoices: &[InvoiceRecord],
    payment: &PaymentRecord,
    payment_supplier: &str,
    supplier_index: &HashMap<(String, String), Vec<usize>>,
    consumed: &mut [bool],
    duplicate_invoices: &[bool],
    config: &ReconciliationConfig,
) -> ReconciliationResult {
    let key = (payment_supplier.to_string(), payment.currency.clone());
    let probable: Vec<usize> = supplier_index
        .get(&key)
        .map(|positions| {
            positions
                .iter()
                .copied()
                .filter(|&position| {
                    !consumed[position]
                        && !duplicate_invoices[position]
                        && (payment.amount - invoices[position].amount).abs()
                            <= config.amount_tolerance
                        && (payment.payment_date - invoices[position].invoice_date)
                            .num_days()
                            .abs()
                            <= i64::from(config.date_window_days)
                })
                .collect()
        })
        .unwrap_or_default();

    if probable.len() == 1 {
        let position = probable[0];
        let invoice = &invoices[position];
        let day_difference = (payment.payment_date - invoice.invoice_date).num_days();
        return ReconciliationResult {
            status: ReconciliationStatus::AmbiguousMatch,
            invoice: Some(invoice.clone()),
            payment: Some(payment.clone()),
            criteria: MatchCriteria {
                invoice_reference_matched: false,
                supplier_matched: true,
                amount_matched: true,
                currency_matched: true,
                date_within_window: true,
                date_difference_days: Some(day_difference),
                amount_variance: Some(payment.amount - invoice.amount),
                possible_match_count: 1,
            },
            explanation: format!(
                "Payment {} has no invoice reference. It is a probable unique match for invoice '{}' based on supplier, amount and date, but must be confirmed manually.",
                payment_reference_label(payment),
                invoice.invoice_number
            ),
            review_required: true,
        };
    }

    if probable.len() > 1 {
        return ReconciliationResult {
            status: ReconciliationStatus::AmbiguousMatch,
            invoice: None,
            payment: Some(payment.clone()),
            criteria: MatchCriteria {
                invoice_reference_matched: false,
                supplier_matched: true,
                amount_matched: true,
                currency_matched: true,
                date_within_window: true,
                possible_match_count: probable.len(),
                ..MatchCriteria::default()
            },
            explanation: format!(
                "Payment {} has no invoice reference and matches {} possible invoices on supplier, amount and date. It requires manual review.",
                payment_reference_label(payment),
                probable.len()
            ),
            review_required: true,
        };
    }

    ReconciliationResult {
        status: ReconciliationStatus::UnmatchedPayment,
        invoice: None,
        payment: Some(payment.clone()),
        criteria: MatchCriteria::default(),
        explanation: format!(
            "Payment {} has no invoice reference and no supplier/amount/date candidate was found.",
            payment_reference_label(payment)
        ),
        review_required: true,
    }
}

fn duplicate_payment_result(payment: &PaymentRecord) -> ReconciliationResult {
    ReconciliationResult {
        status: ReconciliationStatus::DuplicatePayment,
        invoice: None,
        payment: Some(payment.clone()),
        criteria: MatchCriteria {
            invoice_reference_matched: has_usable_reference(payment),
            supplier_matched: true,
            amount_matched: true,
            currency_matched: true,
            possible_match_count: 0,
            ..MatchCriteria::default()
        },
        explanation: format!(
            "Payment {} duplicates an earlier payment with the same supplier, amount, currency and invoice reference within the date window. It requires manual review.",
            payment_reference_label(payment)
        ),
        review_required: true,
    }
}

fn evaluate_pair(
    invoice: &InvoiceRecord,
    payment: &PaymentRecord,
    config: &ReconciliationConfig,
) -> ReconciliationResult {
    let supplier_matched =
        normalize_supplier(&invoice.supplier_name) == normalize_supplier(&payment.supplier_name);
    let currency_matched = invoice.currency == payment.currency;
    let variance = payment.amount - invoice.amount;
    let amount_matched = variance.abs() <= config.amount_tolerance;
    let day_difference = (payment.payment_date - invoice.invoice_date).num_days();
    let date_within_window = day_difference.abs() <= i64::from(config.date_window_days);

    let criteria = MatchCriteria {
        invoice_reference_matched: true,
        supplier_matched,
        amount_matched,
        currency_matched,
        date_within_window,
        date_difference_days: Some(day_difference),
        amount_variance: Some(variance),
        possible_match_count: 1,
    };

    let (status, explanation) = if !currency_matched {
        (
            ReconciliationStatus::CurrencyMismatch,
            format!(
                "Invoice '{}' is in {} but payment {} is in {}. Currency mismatch requires manual review.",
                invoice.invoice_number,
                invoice.currency,
                payment_reference_label(payment),
                payment.currency
            ),
        )
    } else if !supplier_matched {
        (
            ReconciliationStatus::SupplierMismatch,
            format!(
                "Payment {} is from supplier '{}', which does not match invoice '{}' from '{}'. Requires manual review.",
                payment_reference_label(payment),
                payment.supplier_name,
                invoice.invoice_number,
                invoice.supplier_name
            ),
        )
    } else if !amount_matched {
        (
            ReconciliationStatus::AmountDiscrepancy,
            format!(
                "Amount variance of {} exceeds the tolerance of {} (invoice '{}' {}, payment {} {}). Requires manual review.",
                money(variance.abs()),
                money(config.amount_tolerance),
                invoice.invoice_number,
                money(invoice.amount),
                payment_reference_label(payment),
                money(payment.amount)
            ),
        )
    } else if !date_within_window {
        (
            ReconciliationStatus::DateDiscrepancy,
            format!(
                "Payment {} dated {} is {} days from invoice '{}' dated {}, outside the {}-day window. Requires manual review.",
                payment_reference_label(payment),
                payment.payment_date,
                day_difference.abs(),
                invoice.invoice_number,
                invoice.invoice_date,
                config.date_window_days
            ),
        )
    } else {
        (
            ReconciliationStatus::Matched,
            format!(
                "Invoice '{}' matched payment {}: reference, supplier, currency, amount ({}) and date ({} days) are within criteria.",
                invoice.invoice_number,
                payment_reference_label(payment),
                money(invoice.amount),
                day_difference.abs()
            ),
        )
    };

    ReconciliationResult {
        status,
        invoice: Some(invoice.clone()),
        payment: Some(payment.clone()),
        criteria,
        explanation,
        review_required: status != ReconciliationStatus::Matched,
    }
}

fn payment_reference_label(payment: &PaymentRecord) -> String {
    payment
        .payment_reference
        .clone()
        .filter(|reference| !reference.trim().is_empty())
        .unwrap_or_else(|| format!("at CSV row {}", payment.source_row))
}

fn push_result(
    results: &mut Vec<ReconciliationResult>,
    summary: &mut ReconciliationSummary,
    result: ReconciliationResult,
) -> Result<(), CoreError> {
    match result.status {
        ReconciliationStatus::Matched => {
            summary.matched += 1;
            if let Some(invoice) = &result.invoice {
                add_currency_total(
                    &mut summary.matched_by_currency,
                    &invoice.currency,
                    invoice.amount,
                )?;
            }
        }
        ReconciliationStatus::AmountDiscrepancy => summary.amount_discrepancies += 1,
        ReconciliationStatus::DateDiscrepancy => summary.date_discrepancies += 1,
        ReconciliationStatus::SupplierMismatch => summary.supplier_mismatches += 1,
        ReconciliationStatus::CurrencyMismatch => summary.currency_mismatches += 1,
        ReconciliationStatus::DuplicatePayment => summary.duplicate_payments += 1,
        ReconciliationStatus::DuplicateInvoice => summary.duplicate_invoices += 1,
        ReconciliationStatus::MissingPayment => summary.missing_payments += 1,
        ReconciliationStatus::UnmatchedPayment => summary.unmatched_payments += 1,
        ReconciliationStatus::AmbiguousMatch => summary.ambiguous_matches += 1,
    }

    if result.review_required {
        summary.review_required += 1;
    }
    if let Some(variance) = result.criteria.amount_variance {
        if variance != Decimal::ZERO {
            if let Some(invoice) = &result.invoice {
                if result
                    .payment
                    .as_ref()
                    .is_some_and(|payment| payment.currency == invoice.currency)
                {
                    add_currency_total(
                        &mut summary.variance_by_currency,
                        &invoice.currency,
                        variance.abs(),
                    )?;
                }
            }
        }
    }
    results.push(result);
    Ok(())
}

fn add_currency_total(
    totals: &mut BTreeMap<String, Decimal>,
    currency: &str,
    amount: Decimal,
) -> Result<(), CoreError> {
    let current = totals.get(currency).copied().unwrap_or_default();
    let next = current
        .checked_add(amount)
        .ok_or(CoreError::NumericOverflow)?;
    totals.insert(currency.to_string(), next);
    Ok(())
}

fn money(value: Decimal) -> String {
    format!("{:.2}", value.normalize())
}
