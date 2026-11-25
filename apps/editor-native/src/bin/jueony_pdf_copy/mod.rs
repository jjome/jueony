use super::{cli::CliError, docx_copy::cli_error};
use jueony_editor_native::pdf_copy::{self, PdfCopyError};
use serde_json::Value;
use std::path::Path;

pub(super) fn review(source: &Path) -> Result<Value, CliError> {
    pdf_copy::review(source).map_err(cli_error)
}

pub(super) fn save(source: &Path, target: &Path, approval: &str) -> Result<Value, CliError> {
    pdf_copy::save(source, target, approval).map_err(|error| match error {
        PdfCopyError::SourceChanged => CliError::Import("PDF bytes or extracted text differ from the reviewed plan."),
        other => cli_error(other),
    })
}
