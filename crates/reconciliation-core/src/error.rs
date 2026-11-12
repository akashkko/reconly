use thiserror::Error;

/// Errors that prevent a CSV import or reconciliation run from starting.
///
/// Row-level validation problems are intentionally not represented here: they
/// are collected as [`crate::csv_import::CsvRowError`] values so a single bad
/// row does not hide the rest of the file.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid reconciliation configuration: {0}")]
    InvalidConfig(String),

    #[error("invalid column mapping: {0}")]
    InvalidMapping(String),

    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("row limit exceeded: maximum {limit} data rows")]
    TooManyRows { limit: usize },
}
