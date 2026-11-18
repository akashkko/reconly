/// Normalises an invoice or payment reference for exact-key comparison.
///
/// Case and whitespace are insignificant; punctuation is preserved so that
/// genuinely different references are not silently conflated.
pub fn normalize_reference(value: &str) -> String {
    let collapsed = collapse_whitespace(value);
    collapsed.trim_start_matches('#').trim().to_uppercase()
}

/// Returns true when a reference normalises to nothing (for example `"#"` or
/// whitespace) and therefore cannot identify an invoice.
pub fn is_empty_reference(value: &str) -> bool {
    normalize_reference(value).is_empty()
}

/// Normalises a supplier name for matching while preserving a display-friendly
/// copy on the original record.
///
/// Legal suffixes are removed only from the end of the name so that
/// "Acme Ltd" and "ACME LIMITED" compare equal without turning unrelated
/// names into the same key.
pub fn normalize_supplier(value: &str) -> String {
    let upper = value.to_uppercase().replace('&', " AND ");
    let mut cleaned = String::with_capacity(upper.len());
    for ch in upper.chars() {
        if ch.is_alphanumeric() || ch.is_whitespace() || ch == '&' {
            cleaned.push(ch);
        } else {
            cleaned.push(' ');
        }
    }

    let mut tokens: Vec<&str> = cleaned.split_whitespace().collect();
    while tokens.len() > 1 {
        let Some(last) = tokens.last() else { break };
        let is_legal_suffix = matches!(
            *last,
            "LTD"
                | "LIMITED"
                | "PLC"
                | "INC"
                | "LLC"
                | "GMBH"
                | "SDN"
                | "BHD"
                | "PTE"
                | "CO"
                | "COMPANY"
        );
        if !is_legal_suffix {
            break;
        }
        tokens.pop();
    }

    if tokens.is_empty() {
        collapse_whitespace(value).to_uppercase()
    } else {
        tokens.join(" ")
    }
}

/// Validates and normalises a supported ISO 4217-style currency code.
pub fn normalize_currency(value: &str) -> Result<String, String> {
    let normalized = value.trim().to_uppercase();
    if normalized.len() == 3
        && normalized.chars().all(|c| c.is_ascii_alphabetic())
        && crate::model::is_supported_currency(&normalized)
    {
        Ok(normalized)
    } else {
        Err(format!(
            "currency '{value}' must be one of {}",
            crate::model::SUPPORTED_CURRENCIES.join(", ")
        ))
    }
}

/// Collapses all runs of whitespace to a single space and trims the ends.
pub fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplier_normalisation_removes_legal_suffixes() {
        assert_eq!(normalize_supplier("Acme Ltd"), "ACME");
        assert_eq!(normalize_supplier("ACME LIMITED"), "ACME");
        assert_eq!(normalize_supplier("Acme Sdn Bhd"), "ACME");
        assert_eq!(normalize_supplier("Smith & Sons Ltd"), "SMITH AND SONS");
    }

    #[test]
    fn reference_normalisation_is_case_and_space_insensitive() {
        assert_eq!(normalize_reference("  inv 001 "), "INV 001");
        assert_eq!(normalize_reference("#INV-001"), "INV-001");
    }

    #[test]
    fn reference_normalisation_preserves_punctuation_and_flags_empty_results() {
        assert_eq!(normalize_reference("INV.001"), "INV.001");
        assert_ne!(
            normalize_reference("INV.001"),
            normalize_reference("INV-001")
        );
        assert!(is_empty_reference("#"));
        assert!(is_empty_reference(" ### "));
        assert!(is_empty_reference("   "));
        assert!(!is_empty_reference("INV.001"));
        assert!(!is_empty_reference("#INV-001"));
    }

    #[test]
    fn currency_validation_rejects_non_codes_and_unsupported_codes() {
        assert_eq!(normalize_currency("gbp").unwrap(), "GBP");
        assert!(normalize_currency("POUNDS").is_err());
        assert!(normalize_currency("12").is_err());
        assert!(normalize_currency("ABC").is_err());
    }
}
