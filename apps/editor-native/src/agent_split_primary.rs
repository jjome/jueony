use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{CellParagraph, DocumentFormat, DocumentPage, DocumentVersion, FileError, Jueony, TableSpanEdit};
use jueony_editor_native::view_preferences::DocumentContentFingerprint;
use sha2::{Digest, Sha256};

use super::{AgentEditError, AgentReviewText, document_error, preflight_document, verify_copy};

pub(crate) struct SplitPrimaryCall {
    pub(crate) slot: usize,
}

pub(crate) struct SplitPrimaryTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    cell: CellParagraph,
    page: u32,
    format: DocumentFormat,
    fingerprint: [u8; 32],
    source: Option<(PathBuf, DocumentContentFingerprint)>,
}

pub(crate) struct SplitPrimaryReview(SplitPrimaryTarget);
pub(crate) struct ApprovedSplitPrimaryReview(SplitPrimaryTarget);

impl SplitPrimaryTarget {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        // The merged paragraph read port limits this route to first-level horizontal primaries.
        editor.merged_primary_paragraph(version, cell).map_err(document_error)?;
        let edit = TableSpanEdit::Split { cell: (cell.row, cell.column) };
        if !editor.can_edit_table_span(version, cell.table, edit) {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(Self {
            editor: editor.review_identity(), version, cell, page, format,
            fingerprint: fingerprint(editor, version, format)?,
            source: bound_source(editor, version)?,
        })
    }

    fn verify(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, cell: Option<CellParagraph>, format: DocumentFormat,
    ) -> Result<(), AgentEditError> {
        if self.version != version || self.page != page || cell != Some(self.cell) || format != self.format
            || !Arc::ptr_eq(&self.editor, &editor.review_identity())
        {
            return Err(AgentEditError::ChangedContext);
        }
        if self.source != bound_source(editor, version)? || self.fingerprint != fingerprint(editor, version, format)? {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, page: u32,
        cell: Option<CellParagraph>, format: DocumentFormat, calls: &[SplitPrimaryCall],
    ) -> Result<(SplitPrimaryReview, AgentReviewText), AgentEditError> {
        if !matches!(calls, [SplitPrimaryCall { slot: 0 }]) {
            return Err(AgentEditError::InvalidRange);
        }
        self.verify(editor, version, page, cell, format)?;
        let comparison = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열의 가로 병합 셀", u64::from(page) + 1,
                u32::from(self.cell.row) + 1, u32::from(self.cell.column) + 1),
            after: "기존 격자로 분할합니다. 주 셀에 문단을 유지합니다.".into(),
            changed: 1,
        };
        Ok((SplitPrimaryReview(self), comparison))
    }
}

impl SplitPrimaryReview {
    pub(crate) fn approve(self) -> ApprovedSplitPrimaryReview {
        ApprovedSplitPrimaryReview(self.0)
    }
}

impl ApprovedSplitPrimaryReview {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32,
        selected: Option<CellParagraph>, format: DocumentFormat,
    ) -> Result<(DocumentVersion, DocumentPage), AgentEditError> {
        self.apply_with_save(editor, version, page, selected, format, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        })
    }

    pub(super) fn apply_with_save(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32,
        selected: Option<CellParagraph>, format: DocumentFormat,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<(DocumentVersion, DocumentPage), AgentEditError> {
        let Self(target) = self;
        target.verify(editor, version, page, selected, format)?;
        let cell = target.cell;
        let edit = TableSpanEdit::Split { cell: (cell.row, cell.column) };
        preflight_document(editor, version, format, |copy, before| {
            copy.edit_table_span(before, cell.table, edit).map_err(document_error)
        }, save, verify_copy)?;
        editor.split_table_span_for_preview(version, cell, page, crate::preview::validate_page).map_err(document_error)
    }
}

fn fingerprint(editor: &Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<[u8; 32], AgentEditError> {
    let bytes = editor.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
    Ok(Sha256::digest(bytes).into())
}

fn bound_source(editor: &Jueony, version: DocumentVersion) -> Result<Option<(PathBuf, DocumentContentFingerprint)>, AgentEditError> {
    match editor.view_source(version) {
        Ok(source) => Ok(Some(source)),
        Err(FileError::NoFileBinding) => Ok(None),
        Err(FileError::ExternalChange | FileError::NotFound) => Err(AgentEditError::SourceChanged),
        Err(_) => Err(AgentEditError::SourceUnavailable),
    }
}

#[cfg(test)]
pub(crate) fn split_primary_fixture() -> (Jueony, DocumentVersion, CellParagraph) {
    use jueony_editor_native::{CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition, open};

    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let created = editor.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
    let primary = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut version = created.version;
    for (paragraph, replacement) in [
        (primary, "주 셀"), (CellParagraph { column: 1, ..primary }, "둘째"),
        (CellParagraph { row: 1, ..primary }, "이웃"),
    ] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let merged = editor.edit_table_span(version, primary.table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    (editor, merged, primary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::DocumentError;

    #[test]
    fn split_primary_copy_failure_keeps_original_and_history() {
        let (mut editor, merged, cell) = split_primary_fixture();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let version = editor.open_document(&editor.encode_document(merged, format).unwrap()).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            for unsupported in [CellParagraph { column: 1, ..cell }, CellParagraph { row: 1, ..cell }] {
                assert!(SplitPrimaryTarget::capture(&editor, version, 0, unsupported, format).is_err());
            }
            let target = SplitPrimaryTarget::capture(&editor, version, 0, cell, format).unwrap();
            let (review, _) = target.propose(&editor, version, 0, Some(cell), format, &[SplitPrimaryCall { slot: 0 }]).unwrap();
            let error = review.approve().apply_with_save(&mut editor, version, 0, Some(cell), format, |copy, updated, _| {
                assert!(copy.page_layout(updated, 0..1).unwrap().pages[0].merged_cells.is_empty());
                Err(AgentEditError::PreflightSave)
            }).unwrap_err();
            assert_eq!(error, AgentEditError::PreflightSave);
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            let mut projected = false;
            let failed_layout = editor.split_table_span_for_preview(version, cell, 0, |_, _| {
                projected = true;
                Err(DocumentError::EngineFailure)
            });
            assert!(projected);
            assert_eq!(failed_layout.unwrap_err(), DocumentError::EngineFailure);
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }
}
