use super::{cli::CliError, docx_copy::cli_error};
use jueony_editor_native::pdf_ocr_copy;
use serde_json::Value;
use std::{ffi::OsStr, path::Path};

pub(super) struct Request<'a>(pdf_ocr_copy::Request<'a>);

impl<'a> Request<'a> {
    pub(super) fn parse(source: &'a OsStr, page: &OsStr, language: &'a OsStr) -> Result<Self, CliError> {
        pdf_ocr_copy::Request::parse(source, page, language).map(Self).map_err(|_| CliError::Usage)
    }
}

pub(super) fn review(request: Request<'_>) -> Result<Value, CliError> {
    pdf_ocr_copy::review(request.0).map_err(cli_error)
}

pub(super) fn save(request: Request<'_>, target: &Path, digest: &str) -> Result<Value, CliError> {
    pdf_ocr_copy::save(request.0, target, digest).map_err(cli_error)
}
