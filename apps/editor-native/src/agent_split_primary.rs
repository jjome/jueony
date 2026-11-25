use std::{path::PathBuf, sync::Arc};
use std::ops::Range;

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

pub(crate) struct ReplacePrimaryCall {
    pub(crate) slot: usize,
    pub(crate) replacement: String,
}

pub(crate) struct ReplacePrimaryTarget {
    context: SplitPrimaryTarget,
    paragraph: CellParagraph,
    range: Range<usize>,
    original: String,
}

pub(crate) struct ReplacePrimaryReview(ReplacePrimaryTarget, String);
pub(crate) struct ApprovedReplacePrimaryReview(ReplacePrimaryReview);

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
        Self::seal(editor, version, page, cell, format)
    }

    pub(super) fn seal(editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat) -> Result<Self, AgentEditError> {
        Ok(Self {
            editor: editor.review_identity(), version, cell, page, format,
            fingerprint: fingerprint(editor, version, format)?,
            source: bound_source(editor, version)?,
        })
    }

    pub(super) fn verify(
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
        let location = format!("{}쪽 · {}행 {}열", u64::from(page) + 1,
            u32::from(self.cell.row) + 1, u32::from(self.cell.column) + 1);
        let comparison = AgentReviewText {
            before: format!("{location}\r\n가로 병합 셀"),
            after: format!("{location}\r\n기존 격자로 분할 · 주 셀에 문단 유지"),
            changed: 1,
        };
        Ok((SplitPrimaryReview(self), comparison))
    }
}

impl ReplacePrimaryTarget {
    pub(crate) fn verify(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, cell: Option<CellParagraph>, format: DocumentFormat,
    ) -> Result<(), AgentEditError> {
        self.context.verify(editor, version, page, cell, format)
    }
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph,
        format: DocumentFormat, paragraph: usize, range: Range<usize>,
    ) -> Result<Self, AgentEditError> {
        let paragraph = CellParagraph { paragraph, ..cell };
        let original = editor.merged_primary_paragraph(version, paragraph).map_err(document_error)?;
        if range.is_empty() || original.get(range.clone()).is_none() {
            return Err(AgentEditError::InvalidRange);
        }
        Ok(Self { context: SplitPrimaryTarget::seal(editor, version, page, cell, format)?, paragraph, range, original: original.into() })
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, page: u32, cell: Option<CellParagraph>,
        format: DocumentFormat, calls: &[ReplacePrimaryCall],
    ) -> Result<(ReplacePrimaryReview, AgentReviewText), AgentEditError> {
        let [ReplacePrimaryCall { slot: 0, replacement }] = calls else {
            return Err(AgentEditError::InvalidRange);
        };
        self.context.verify(editor, version, page, cell, format)?;
        if replacement.len() > 4 * 4000 || replacement.chars().any(|ch| ch.is_control() || ch == '\u{fffc}') {
            return Err(AgentEditError::InvalidReplacement);
        }
        let selected = &self.original[self.range.clone()];
        let mut updated = self.original.clone();
        updated.replace_range(self.range.clone(), replacement);
        if updated.is_empty() || updated.chars().count() > 4000 {
            return Err(AgentEditError::InvalidReplacement);
        }
        let location = format!("{}쪽 · {}행 {}열 · 병합 주 셀 {}번째 문단 · UTF-8 {}–{}",
            u64::from(page) + 1, u32::from(self.paragraph.row) + 1, u32::from(self.paragraph.column) + 1,
            self.paragraph.paragraph + 1, self.range.start, self.range.end);
        let comparison = AgentReviewText {
            before: format!("{location}\r\n{}", comparison_fragment(selected)),
            after: format!("{location}\r\n{}", comparison_fragment(replacement)),
            changed: usize::from(updated != self.original),
        };
        Ok((ReplacePrimaryReview(self, updated), comparison))
    }
}

// Keep invisible direction changes and line breaks visible in the comparison only.
fn comparison_fragment(text: &str) -> String {
    use std::fmt::Write;
    if text.is_empty() {
        return "(빈 문자열)".into();
    }
    let mut display = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => display.push_str("\\\\"),
            '\r' => display.push_str("\\r"),
            '\n' => display.push_str("\\n"),
            '\t' => display.push_str("\\t"),
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                let _ = write!(display, "\\u{{{:04X}}}", u32::from(ch));
            }
            ch if ch.is_control() => {
                let _ = write!(display, "\\u{{{:04X}}}", u32::from(ch));
            }
            ch => display.push(ch),
        }
    }
    display
}

impl ReplacePrimaryReview {
    pub(crate) fn approve(self) -> ApprovedReplacePrimaryReview { ApprovedReplacePrimaryReview(self) }
}

impl ApprovedReplacePrimaryReview {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Self(ReplacePrimaryReview(target, updated)) = self;
        target.context.verify(editor, version, page, Some(cell), format)?;
        let edit = |copy: &mut Jueony, version| {
            copy.replace_merged_primary_paragraph(version, target.paragraph, &target.original, &updated)
                .map_err(document_error)
        };
        preflight_document(editor, version, format, edit, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |copy, edited, reopened, saved| {
            verify_copy(copy, edited, reopened, saved)?;
            if copy.merged_primary_paragraph(edited, target.paragraph).map_err(document_error)?
                != reopened.merged_primary_paragraph(saved, target.paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        edit(editor, version)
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

pub(super) fn bound_source(editor: &Jueony, version: DocumentVersion) -> Result<Option<(PathBuf, DocumentContentFingerprint)>, AgentEditError> {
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
    fn a050_review_binds_second_merged_paragraph_and_utf8_range() {
        let (mut editor, merged, owner) = split_primary_fixture();
        let second = CellParagraph { paragraph: 1, ..owner };
        let covered = CellParagraph { column: 1, ..owner };
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let input = editor.encode_document(merged, format).unwrap();
            let version = editor.open_document(&input).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            let first = editor.merged_primary_paragraph(version, owner).unwrap().to_owned();
            assert_eq!(first, "주 셀");
            assert_eq!(editor.merged_primary_paragraph(version, second), Ok("둘째"));
            let range = "둘".len().."둘째".len();
            assert!(ReplacePrimaryTarget::capture(&editor, version, 0, covered, format, 1, range.clone()).is_err());
            assert!(ReplacePrimaryTarget::capture(&editor, version, 0, owner, format, 99, range.clone()).is_err());
            assert!(ReplacePrimaryTarget::capture(&editor, version, 0, owner, format, 1, 1..3).is_err());

            let approved = |editor: &Jueony, version| {
                let target = ReplacePrimaryTarget::capture(editor, version, 0, owner, format, 1, range.clone()).unwrap();
                let (review, words) = target.propose(editor, version, 0, Some(owner), format,
                    &[ReplacePrimaryCall { slot: 0, replacement: "레".into() }]).unwrap();
                assert!(words.before.contains("2번째 문단") && words.before.ends_with("째"));
                assert!(words.after.ends_with("레"));
                review.approve()
            };
            let wrong_context = approved(&editor, version);
            assert_eq!(wrong_context.apply(&mut editor, version, 0, second, format), Err(AgentEditError::ChangedContext));
            assert_eq!(editor.encode_document(version, format).unwrap(), before);

            let stale = approved(&editor, version);
            let split = editor.edit_table_span(version, owner.table,
                TableSpanEdit::Split { cell: (owner.row, owner.column) }).unwrap();
            let split_bytes = editor.encode_document(split, format).unwrap();
            assert_eq!(stale.apply(&mut editor, split, 0, owner, format), Err(AgentEditError::ChangedContext));
            assert_eq!(editor.encode_document(split, format).unwrap(), split_bytes);
            let restored = editor.undo(split).unwrap();

            let result = approved(&editor, restored).apply(&mut editor, restored, 0, owner, format).unwrap();
            let saved = editor.encode_document(result, format).unwrap();
            let reopened = editor.open_document(&saved).unwrap();
            assert_eq!(editor.merged_primary_paragraph(reopened, owner), Ok(first.as_str()));
            assert_eq!(editor.merged_primary_paragraph(reopened, second), Ok("둘레"));
            assert_eq!(editor.cell_paragraph(reopened, CellParagraph { row: 1, ..owner }), Ok("이웃"));
            let undone = editor.undo(result).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        }
    }

    #[test]
    fn n004_replace_primary_distinguishes_owners_and_rejects_reshaped_targets() {
        let (mut editor, merged, cell) = split_primary_fixture();
        let covered = CellParagraph { column: 1, ..cell };
        let ordinary = CellParagraph { row: 1, ..cell };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let source = editor.encode_document(merged, format).unwrap();
            let version = editor.open_document(&source).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            let page = &editor.page_layout(version, 0..1).unwrap().pages[0];
            assert!(page.merged_cells.iter().any(|entry| entry.table == cell.table
                && (entry.row, entry.column) == (cell.row, cell.column)));
            assert!(!page.table_cells.iter().any(|entry| entry.table == cell.table
                && (entry.row, entry.column) == (covered.row, covered.column)));
            assert_eq!(editor.cell_paragraph(version, ordinary), Ok("이웃"));
            for rejected in [ordinary, covered] {
                assert!(ReplacePrimaryTarget::capture(&editor, version, 0, rejected, format, 0, 0..3).is_err());
            }
            assert!(editor.cell_paragraph(version, covered).is_err());
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            let original = editor.merged_primary_paragraph(version, cell).unwrap().to_owned();
            let proposal = |editor: &Jueony, version| {
                let target = ReplacePrimaryTarget::capture(editor, version, 0, cell, format, 0, 0.."주".len()).unwrap();
                let (review, text) = target.propose(editor, version, 0, Some(cell), format,
                    &[ReplacePrimaryCall { slot: 0, replacement: "앞".into() }]).unwrap();
                assert_eq!(text.changed, 1);
                review.approve()
            };

            let stale = proposal(&editor, version);
            let reshaped = editor.edit_table_span(version, cell.table,
                TableSpanEdit::Split { cell: (cell.row, cell.column) }).unwrap();
            let reshaped_bytes = editor.encode_document(reshaped, format).unwrap();
            assert_eq!(stale.apply(&mut editor, reshaped, 0, cell, format), Err(AgentEditError::ChangedContext));
            assert_eq!(editor.encode_document(reshaped, format).unwrap(), reshaped_bytes);
            let restored = editor.undo(reshaped).unwrap();
            assert_eq!(editor.encode_document(restored, format).unwrap(), before);

            let updated = proposal(&editor, restored).apply(&mut editor, restored, 0, cell, format).unwrap();
            assert_eq!(updated.revision, restored.revision + 1);
            let after = editor.encode_document(updated, format).unwrap();
            let readback = editor.open_document(&after).unwrap();
            assert_eq!(editor.merged_primary_paragraph(readback, cell).unwrap(), format!("앞{}", &original["주".len()..]));
            assert_eq!(editor.cell_paragraph(readback, ordinary), Ok("이웃"));
            assert!(editor.cell_paragraph(readback, covered).is_err());
            let undone = editor.undo(updated).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        }
    }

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
