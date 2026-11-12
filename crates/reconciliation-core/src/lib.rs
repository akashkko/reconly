//! Deterministic, explainable reconciliation engine for Reconly.
//!
//! This crate is intentionally independent of HTTP, database and frontend code.
//! All monetary values use [`rust_decimal::Decimal`]; floating point is never
//! used for financial arithmetic.

pub mod csv_import;
pub mod engine;
pub mod error;
pub mod model;
pub mod normalize;

pub use error::CoreError;
