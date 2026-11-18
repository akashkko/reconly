use super::types::{PdfError, PdfExtraction, PdfInput, PdfLimits};

pub trait PdfEngine: Send + Sync {
    fn extract(
        &self,
        input: &PdfInput,
        limits: &PdfLimits,
    ) -> Result<PdfExtraction, PdfError>;
}
