use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use tempfile::tempdir;
use wait_timeout::ChildExt;

use super::engine::PdfEngine;
use super::types::{ExtractionMethod, PdfError, PdfExtraction, PdfInput, PdfLimits};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(90);
const MIN_TEXT_CHARS: usize = 80;

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemPdfEngine;

impl PdfEngine for SystemPdfEngine {
    fn extract(&self, input: &PdfInput, limits: &PdfLimits) -> Result<PdfExtraction, PdfError> {
        validate_pdf_magic(&input.bytes)?;
        let temp = tempdir().map_err(|error| PdfError::Unavailable(error.to_string()))?;
        let input_path = temp.path().join("source.pdf");
        fs::write(&input_path, &input.bytes)
            .map_err(|error| PdfError::Unavailable(error.to_string()))?;

        let info = run(command("pdfinfo").arg(&input_path), "pdfinfo")?;
        let info_text = String::from_utf8_lossy(&info.stdout);
        let page_count = parse_page_count(&info_text)?;
        if page_count == 0 {
            return Err(PdfError::NoText);
        }
        if page_count > limits.max_pages {
            return Err(PdfError::PageLimit(limits.max_pages));
        }
        if is_encrypted(&info_text) {
            return Err(PdfError::Encrypted);
        }

        let mut pages = Vec::with_capacity(page_count as usize);
        let mut used_ocr = false;
        let mut used_text = false;
        for page in 1..=page_count {
            let text = extract_text_page(&input_path, page)?;
            let page_text = if text
                .trim()
                .chars()
                .filter(|character| !character.is_whitespace())
                .count()
                >= MIN_TEXT_CHARS
                && looks_useful(&text)
            {
                used_text = true;
                text
            } else {
                used_ocr = true;
                extract_ocr_page(&input_path, page, limits)?
            };
            pages.push(page_text);
        }

        if pages.iter().all(|page| page.trim().is_empty()) {
            return Err(PdfError::NoText);
        }

        let method = match (used_text, used_ocr) {
            (true, false) => ExtractionMethod::Text,
            (false, true) => ExtractionMethod::Ocr,
            _ => ExtractionMethod::Mixed,
        };

        Ok(PdfExtraction {
            page_count,
            method,
            pages,
            warnings: Vec::new(),
        })
    }
}

fn validate_pdf_magic(bytes: &[u8]) -> Result<(), PdfError> {
    if bytes.starts_with(b"%PDF-") {
        Ok(())
    } else {
        Err(PdfError::NotPdf)
    }
}

fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

fn run(command: &mut Command, label: &str) -> Result<Output, PdfError> {
    let mut child = command
        .spawn()
        .map_err(|error| PdfError::Unavailable(format!("{label} is unavailable: {error}")))?;
    let status = child
        .wait_timeout(COMMAND_TIMEOUT)
        .map_err(|error| PdfError::Unavailable(format!("{label} failed to run: {error}")))?;
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(PdfError::Timeout);
    };
    let output = child
        .wait_with_output()
        .map_err(|error| PdfError::Unavailable(format!("{label} output failed: {error}")))?;
    if !status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(PdfError::Malformed(format!(
            "{label} exited with {status}: {}",
            stderr.trim()
        )));
    }
    Ok(output)
}

fn parse_page_count(info: &str) -> Result<u32, PdfError> {
    let line = info
        .lines()
        .find(|line| line.trim_start().starts_with("Pages:"))
        .ok_or_else(|| PdfError::Malformed("pdfinfo did not report a page count".to_string()))?;
    line.split_once(':')
        .and_then(|(_, value)| value.trim().parse::<u32>().ok())
        .ok_or_else(|| PdfError::Malformed("pdfinfo returned an invalid page count".to_string()))
}

fn is_encrypted(info: &str) -> bool {
    info.lines().any(|line| {
        let line = line.trim().to_ascii_lowercase();
        line.starts_with("encrypted:") && line.contains("yes")
    })
}

fn extract_text_page(path: &Path, page: u32) -> Result<String, PdfError> {
    let output = run(
        command("pdftotext")
            .arg("-layout")
            .arg("-enc")
            .arg("UTF-8")
            .arg("-f")
            .arg(page.to_string())
            .arg("-l")
            .arg(page.to_string())
            .arg(path)
            .arg("-"),
        "pdftotext",
    )?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn extract_ocr_page(path: &Path, page: u32, limits: &PdfLimits) -> Result<String, PdfError> {
    let temp = tempdir().map_err(|error| PdfError::Unavailable(error.to_string()))?;
    let prefix = temp.path().join("page");
    run(
        command("pdftoppm")
            .arg("-f")
            .arg(page.to_string())
            .arg("-l")
            .arg(page.to_string())
            .arg("-r")
            .arg(limits.ocr_dpi.to_string())
            .arg("-png")
            .arg(path)
            .arg(&prefix),
        "pdftoppm",
    )?;
    let image = fs::read_dir(temp.path())
        .map_err(|error| PdfError::Unavailable(error.to_string()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|value| value.to_str()) == Some("png"))
        .ok_or_else(|| PdfError::Malformed("pdftoppm did not create an image".to_string()))?;
    let output = run(
        command("tesseract")
            .arg(&image)
            .arg("stdout")
            .arg("-l")
            .arg(&limits.ocr_languages)
            .arg("--psm")
            .arg("6"),
        "tesseract",
    )?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn looks_useful(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let has_number = text.chars().any(|character| character.is_ascii_digit());
    has_number
        && [
            "invoice", "total", "amount", "payment", "date", "supplier", "vendor",
        ]
        .iter()
        .any(|word| lower.contains(word))
}

pub fn validate_pdf_input(bytes: &[u8]) -> Result<(), PdfError> {
    validate_pdf_magic(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_files_without_pdf_header() {
        assert!(matches!(
            validate_pdf_magic(b"not a pdf"),
            Err(PdfError::NotPdf)
        ));
    }

    #[test]
    fn parses_pdfinfo_pages() {
        assert_eq!(parse_page_count("Pages:           7\n").expect("pages"), 7);
    }

    #[test]
    fn detects_encrypted_pdfinfo() {
        assert!(is_encrypted("Encrypted:       yes\n"));
        assert!(!is_encrypted("Encrypted:       no\n"));
    }
}
