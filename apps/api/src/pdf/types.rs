use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfKind {
    Invoice,
    Payment,
}

impl PdfKind {
    pub fn parse(value: &str) -> Result<Self, PdfError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "invoice" => Ok(Self::Invoice),
            "payment" => Ok(Self::Payment),
            other => Err(PdfError::InvalidKind(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Invoice => "invoice",
            Self::Payment => "payment",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExtractionMethod {
    Text,
    Ocr,
    Mixed,
}

impl ExtractionMethod {
    pub fn parse(value: &str) -> Result<Self, PdfError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "text" => Ok(Self::Text),
            "ocr" => Ok(Self::Ocr),
            "mixed" => Ok(Self::Mixed),
            other => Err(PdfError::InvalidExtractionMethod(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Ocr => "ocr",
            Self::Mixed => "mixed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::High => 3,
            Self::Medium => 2,
            Self::Low => 1,
        }
    }

    pub fn lowest(values: impl IntoIterator<Item = Confidence>) -> Confidence {
        values
            .into_iter()
            .min_by_key(|value| value.rank())
            .unwrap_or(Confidence::Low)
    }
}

#[derive(Debug, Clone)]
pub struct PdfInput {
    pub kind: PdfKind,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct PdfLimits {
    pub max_pages: u32,
    pub ocr_dpi: u32,
    pub ocr_languages: String,
}

impl PdfLimits {
    pub fn defaults() -> Self {
        Self {
            max_pages: 25,
            ocr_dpi: 300,
            ocr_languages: "eng".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PdfExtraction {
    pub page_count: u32,
    pub method: ExtractionMethod,
    pub pages: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PdfImportRow {
    pub row_index: usize,
    pub source_page: u32,
    pub confidence: Confidence,
    pub field_confidence: BTreeMap<String, Confidence>,
    pub invoice_number: Option<String>,
    pub supplier_name: Option<String>,
    pub invoice_date: Option<String>,
    pub due_date: Option<String>,
    pub amount: Option<String>,
    pub currency: Option<String>,
    pub purchase_order: Option<String>,
    pub payment_reference: Option<String>,
    pub payment_date: Option<String>,
    pub invoice_reference: Option<String>,
    pub warnings: Vec<String>,
}

impl PdfImportRow {
    pub fn empty(row_index: usize, source_page: u32) -> Self {
        Self {
            row_index,
            source_page,
            confidence: Confidence::Low,
            field_confidence: BTreeMap::new(),
            invoice_number: None,
            supplier_name: None,
            invoice_date: None,
            due_date: None,
            amount: None,
            currency: None,
            purchase_order: None,
            payment_reference: None,
            payment_date: None,
            invoice_reference: None,
            warnings: Vec::new(),
        }
    }
}

#[derive(Debug, Error)]
pub enum PdfError {
    #[error("PDF processing is unavailable: {0}")]
    Unavailable(String),
    #[error("The PDF file is malformed: {0}")]
    Malformed(String),
    #[error("Password-protected PDFs are not supported.")]
    Encrypted,
    #[error("The PDF exceeds the {0}-page limit.")]
    PageLimit(u32),
    #[error("PDF processing timed out.")]
    Timeout,
    #[error("The PDF contains no extractable text.")]
    NoText,
    #[error("Invalid PDF import kind '{0}'.")]
    InvalidKind(String),
    #[error("Invalid PDF extraction method '{0}'.")]
    InvalidExtractionMethod(String),
    #[error("The uploaded file is not a valid PDF.")]
    NotPdf,
}
