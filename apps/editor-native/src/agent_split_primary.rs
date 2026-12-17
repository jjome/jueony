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
    vertical: bool,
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
    field_tail: bool,
}

pub(crate) struct ReplacePrimaryReview(ReplacePrimaryTarget, String);
pub(crate) struct ApprovedReplacePrimaryReview(ReplacePrimaryReview);

/// App-owned range. The wire proposal carries only slot 0 and replacement text.
pub(crate) struct SimpleCellTextTarget {
    context: SplitPrimaryTarget,
    tab: u64,
    range: jueony_editor_native::CellTextRange,
    original: String,
    workspace: Option<crate::window::window_agent_review::RepeatedRowWorkspace>,
    citation: Option<crate::reference_citation_edit::CitationEditProof>,
}

pub(crate) struct SimpleCellTextReview(SimpleCellTextTarget, String);

impl SimpleCellTextTarget {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, page: u32, tab: u64,
        range: jueony_editor_native::CellTextRange, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        use jueony_editor_native::{CellTextPosition, ReplaceCellText};

        if tab == 0 || range.bytes.is_empty() {
            return Err(AgentEditError::InvalidRange);
        }
        let cell = range.paragraph;
        let original = editor.cell_paragraph(version, cell).map_err(document_error)?.to_owned();
        let selected = original.get(range.bytes.clone()).ok_or(AgentEditError::InvalidRange)?;
        if original.chars().count() > 4000 || !plain_cell_text(&original) {
            return Err(AgentEditError::ProtectedRange);
        }
        // A merged cell takes the caret since 12-17, but its text goes through the merged
        // primary review, not this plain-cell one.
        let layout = editor.page_layout(version, page..page + 1).map_err(document_error)?;
        if layout.pages.iter().any(|shown| shown.merged_cells.iter().any(|region| {
            region.table == cell.table && (region.row, region.column) == (cell.row, cell.column)
        })) {
            return Err(AgentEditError::ProtectedRange);
        }
        for byte in [range.bytes.start, range.bytes.end] {
            let caret = CellTextPosition { paragraph: cell, byte };
            if editor.cell_caret_rect(version, caret).map_err(document_error)?.page_index != page {
                return Err(AgentEditError::ChangedContext);
            }
        }
        let context = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        context.verify_writable_source()?;
        // Check the existing edit port on a disposable copy before exposing the excerpt.
        let bytes = editor.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let mut copy = jueony_editor_native::open();
        let copied = copy.open_document(&bytes).map_err(document_error)?;
        if copy.cell_paragraph(copied, cell).map_err(document_error)? != original {
            return Err(AgentEditError::PreflightReadback);
        }
        copy.replace_cell_text(ReplaceCellText {
            version: copied, range: range.clone(), replacement: selected,
        }).map_err(document_error)?;
        Ok(Self { context, tab, range, original, workspace: None, citation: None })
    }

    pub(crate) fn tab(&self) -> u64 { self.tab }

    pub(crate) fn bind_citation(&mut self, proof: crate::reference_citation_edit::CitationEditProof) {
        self.citation = Some(proof);
    }

    pub(crate) fn citation(&self) -> Option<&crate::reference_citation_edit::CitationEditProof> {
        self.citation.as_ref()
    }

    pub(crate) fn bind_workspace(&mut self, workspace: crate::window::window_agent_review::RepeatedRowWorkspace) {
        self.workspace = Some(workspace);
    }

    pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
        self.workspace.as_ref()
    }

    pub(crate) fn consent_scope(&self) -> String {
        let name = self.context.source.as_ref()
            .and_then(|(path, _)| path.file_name())
            .map_or_else(|| "새 문서".into(), |name| name.to_string_lossy().chars().take(60).collect::<String>());
        format!("{name} · {}쪽 {}행 {}열 · 리비전 {}",
            u64::from(self.context.page) + 1, u32::from(self.range.paragraph.row) + 1,
            u32::from(self.range.paragraph.column) + 1, self.context.version.revision)
    }

    pub(crate) fn excerpt(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, tab: u64,
        current: &jueony_editor_native::CellTextRange, format: DocumentFormat,
    ) -> Result<&str, AgentEditError> {
        if tab != self.tab || current != &self.range {
            return Err(AgentEditError::ChangedContext);
        }
        self.context.verify(editor, version, page, Some(current.paragraph), format)?;
        self.context.verify_writable_source()?;
        Ok(&self.original[self.range.bytes.clone()])
    }

    pub(crate) fn propose(
        self, calls: &[ReplacePrimaryCall],
    ) -> Result<(SimpleCellTextReview, AgentReviewText), AgentEditError> {
        let [ReplacePrimaryCall { slot: 0, replacement }] = calls else {
            return Err(AgentEditError::InvalidRange);
        };
        if replacement.len() > 16000 || replacement.chars().count() > 4000 || !plain_cell_text(replacement) {
            return Err(AgentEditError::InvalidReplacement);
        }
        let selected = &self.original[self.range.bytes.clone()];
        let remaining = self.original.chars().count() - selected.chars().count();
        if remaining + replacement.chars().count() > 4000 || selected == replacement {
            return Err(AgentEditError::InvalidReplacement);
        }
        let location = structure_units::plain_location(self.context.page, self.range.paragraph);
        let written = structure_units::cell_text(&location, selected, replacement);
        let text = AgentReviewText { before: written.before, after: written.after, changed: 1 };
        Ok((SimpleCellTextReview(self, replacement.clone()), text))
    }
}

fn plain_cell_text(text: &str) -> bool {
    !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{fffc}' | '\u{2028}' | '\u{2029}'))
}

impl SimpleCellTextReview {
    pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
        self.0.workspace()
    }

    pub(crate) fn replacement_len(&self) -> usize { self.1.len() }

    pub(crate) fn apply_after_confirmation(
        self, confirmed: bool, editor: &mut Jueony, version: DocumentVersion, page: u32, tab: u64,
        current: &jueony_editor_native::CellTextRange, format: DocumentFormat,
    ) -> Result<DocumentVersion, AgentEditError> {
        use jueony_editor_native::ReplaceCellText;

        if !confirmed {
            return Ok(version);
        }
        let Self(target, replacement) = self;
        let _citation = target.citation().map(|proof| proof.hold()).transpose()
            .map_err(|_| AgentEditError::ChangedContext)?;
        target.excerpt(editor, version, page, tab, current, format)?;
        let mut expected = target.original.clone();
        expected.replace_range(target.range.bytes.clone(), &replacement);
        let edit = |editor: &mut Jueony, version| {
            editor.replace_cell_text(ReplaceCellText {
                version, range: target.range.clone(), replacement: &replacement,
            }).map(|receipt| receipt.version).map_err(document_error)
        };
        preflight_document(editor, version, format, |copy, version| {
            let edited = edit(copy, version)?;
            if copy.cell_paragraph(edited, target.range.paragraph).map_err(document_error)? != expected {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |copy, edited, reopened, saved| {
            verify_copy(copy, edited, reopened, saved)?;
            let cell = target.range.paragraph;
            if reopened.cell_paragraph(saved, cell).map_err(document_error)?
                != copy.cell_paragraph(edited, cell).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        target.context.verify_writable_source()?;
        edit(editor, version)
    }
}

impl SplitPrimaryTarget {
    /// The displayed page the target was sealed on. `verify` keeps it current.
    pub(super) fn page(&self) -> u32 {
        self.page
    }

    pub(super) fn verify_writable_source(&self) -> Result<(), AgentEditError> {
        if let Some((path, _)) = &self.source {
            let metadata = std::fs::metadata(path).map_err(|_| AgentEditError::SourceUnavailable)?;
            if metadata.permissions().readonly() {
                return Err(AgentEditError::ProtectedRange);
            }
        }
        Ok(())
    }

    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        let layout = editor.page_layout(version, page..page.checked_add(1).ok_or(AgentEditError::InvalidRange)?)
            .map_err(document_error)?;
        let shown = layout.pages.first().ok_or(AgentEditError::InvalidRange)?;
        let mut regions = shown.merged_cells.iter().filter(|region| region.table == cell.table);
        let region = regions.next().ok_or(AgentEditError::ProtectedRange)?;
        if regions.next().is_some() || (region.row, region.column, cell.paragraph) != (cell.row, cell.column, 0) {
            return Err(AgentEditError::ProtectedRange);
        }
        // A047: the review names the merge direction in both formats. Only the HWPX vertical
        // primary skips the merged paragraph check, as before.
        let vertical = (cell.row, cell.column) == (0, 0)
            && shown.table_cells.iter().filter(|region| region.table == cell.table)
                .map(|region| (region.row, region.column)).eq([(0, 1), (1, 1)]);
        if !(vertical && format == DocumentFormat::Hwpx) {
            editor.merged_primary_paragraph(version, cell).map_err(document_error)?;
        }
        let edit = TableSpanEdit::Split { cell: (cell.row, cell.column) };
        if !editor.can_edit_table_span(version, cell.table, edit) {
            return Err(AgentEditError::ProtectedRange);
        }
        let mut target = Self::seal(editor, version, page, cell, format)?;
        target.vertical = vertical;
        Ok(target)
    }

    pub(super) fn seal(editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat) -> Result<Self, AgentEditError> {
        Ok(Self {
            editor: editor.review_identity(), version, cell, page, format,
            fingerprint: fingerprint(editor, version, format)?,
            source: bound_source(editor, version)?,
            vertical: false,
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
        // A047: split a same-format copy, save and reopen it before the review is shown, so a split
        // that the saved file cannot keep never reaches approval. The approval proves it again.
        let (table, edit) = (self.cell.table, TableSpanEdit::Split { cell: (self.cell.row, self.cell.column) });
        preflight_document(editor, version, format, |copy, before| {
            copy.edit_table_span(before, table, edit).map_err(document_error)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let written = structure_units::split_text(page, self.cell, self.vertical);
        let comparison = AgentReviewText { before: written.before, after: written.after, changed: 1 };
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
        if (range.is_empty() && !original.is_empty()) || original.get(range.clone()).is_none() {
            return Err(AgentEditError::InvalidRange);
        }
        Ok(Self { context: SplitPrimaryTarget::seal(editor, version, page, cell, format)?, paragraph, range,
            original: original.into(), field_tail: false })
    }

    pub(crate) fn capture_field_tail(
        editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph,
        format: DocumentFormat, paragraph: usize, selected: &str,
    ) -> Result<Self, AgentEditError> {
        let paragraph = CellParagraph { paragraph, ..cell };
        let range = editor.find_merged_primary_field_tail(version, paragraph, selected).map_err(document_error)?;
        Ok(Self { context: SplitPrimaryTarget::seal(editor, version, page, cell, format)?, paragraph, range,
            original: selected.into(), field_tail: true })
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
        let (selected, updated) = if self.field_tail {
            if replacement == &self.original || replacement.chars().count() != self.original.chars().count()
                || replacement.encode_utf16().count() != self.original.encode_utf16().count()
            {
                return Err(AgentEditError::InvalidReplacement);
            }
            (self.original.as_str(), replacement.clone())
        } else {
            let selected = &self.original[self.range.clone()];
            let mut updated = self.original.clone();
            updated.replace_range(self.range.clone(), replacement);
            (selected, updated)
        };
        if (self.original.is_empty() && updated.is_empty()) || updated.chars().count() > 4000 {
            return Err(AgentEditError::InvalidReplacement);
        }
        let location = structure_units::primary_location(page, self.paragraph, &self.range);
        let changed = updated != self.original;
        let written = structure_units::cell_text(&location, selected, replacement);
        let comparison = AgentReviewText { before: written.before, after: written.after, changed: usize::from(changed) };
        let review = ReplacePrimaryReview(self, updated);
        if changed {
            // Try the edit on a disposable copy, so a proposal that the existing merge cannot keep
            // (such as a length change in a primary that covers several rows) never reaches approval.
            let bytes = editor.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
            let mut copy = jueony_editor_native::open();
            let copied = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
            review.edit_document(&mut copy, copied).map_err(|_error| {
                #[cfg(test)]
                eprintln!("merged primary proposal {format:?}: the dry run on a copy failed: {_error:?}");
                AgentEditError::InvalidReplacement
            })?;
        }
        Ok((review, comparison))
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

    pub(crate) fn preflight(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<(), AgentEditError> {
        self.preflight_with_save(editor, version, page, cell, format, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        })
    }

    fn edit_document(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, AgentEditError> {
        let Self(target, updated) = self;
        if target.field_tail {
            return editor.replace_merged_primary_field_tail(version, jueony_editor_native::CellTextRange {
                paragraph: target.paragraph, bytes: target.range.clone(),
            }, &target.original, updated).map_err(document_error);
        }
        editor.replace_merged_primary_paragraph(version, target.paragraph, &target.original, updated).map_err(document_error)
    }

    fn preflight_with_save(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<(), AgentEditError> {
        let Self(target, updated) = self;
        target.context.verify(editor, version, page, Some(cell), format)?;
        target.context.verify_writable_source()?;
        preflight_document(editor, version, format, |copy, version| self.edit_document(copy, version), save, |copy, edited, reopened, saved| {
            verify_copy(copy, edited, reopened, saved)?;
            if target.field_tail {
                return Ok(());
            }
            if copy.merged_primary_paragraph(edited, target.paragraph).map_err(document_error)?
                != reopened.merged_primary_paragraph(saved, target.paragraph).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            #[cfg(windows)]
            if target.original.is_empty() || updated.is_empty() {
                let shapes = |document: &Jueony, version| {
                    document.merged_primary_paragraph_shape_ids(version, target.paragraph)
                        .map_err(|_| AgentEditError::PreflightReadback)
                };
                if shapes(copy, edited)? != shapes(reopened, saved)? {
                    return Err(AgentEditError::PreflightReadback);
                }
            }
            Ok(())
        })
    }
}

impl ApprovedReplacePrimaryReview {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<DocumentVersion, AgentEditError> {
        self.apply_with_save(editor, version, page, cell, format, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        })
    }

    fn apply_with_save(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
        save: impl FnOnce(&mut Jueony, DocumentVersion, PathBuf) -> Result<(), AgentEditError>,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Self(review) = self;
        review.preflight_with_save(editor, version, page, cell, format, save)?;
        // Keep the verified source open through the live edit. Its attributes
        // can still change, so check them after the copy preflight.
        let _source = if review.0.context.source.is_some() {
            let source = editor.hold_verified_source(version).map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => AgentEditError::SourceChanged,
                _ => AgentEditError::SourceUnavailable,
            })?;
            let metadata = source.metadata().map_err(|_| AgentEditError::SourceUnavailable)?;
            if metadata.permissions().readonly() {
                return Err(AgentEditError::ProtectedRange);
            }
            Some(source)
        } else {
            None
        };
        review.edit_document(editor, version)
    }
}

impl SplitPrimaryReview {
    pub(crate) fn approve(self) -> ApprovedSplitPrimaryReview {
        ApprovedSplitPrimaryReview(self.0)
    }

    /// The merged cell that splits back into its grid, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        let target = &self.0;
        structure_units::split_text(target.page, target.cell, target.vertical).units
    }
}

/// Approval text of the merged primary and plain cell edits, written with its structure units.
mod structure_units {
    use super::*;
    use crate::review_structure::{BuiltReviewText, ReviewTextBuilder, StructureKind, StructureUnit};

    /// The split of a merged cell back into its grid.
    pub(super) fn split_text(page: u32, cell: CellParagraph, vertical: bool) -> BuiltReviewText {
        let location = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
        let merged = format!("{} 병합 셀", if vertical { "세로" } else { "가로" });
        let split = "기존 격자로 분할 · 주 셀에 문단 유지";
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::TableCell, &location, &merged, split))
            .both(&location).both("\r\n").sides(&merged, split);
        text.finish()
    }

    /// A selected cell paragraph range and its replacement, each shown as a comparison fragment.
    pub(super) fn cell_text(location: &str, selected: &str, replacement: &str) -> BuiltReviewText {
        let (before, after) = (comparison_fragment(selected), comparison_fragment(replacement));
        let unit = match (selected.is_empty(), replacement.is_empty()) {
            (true, false) => StructureUnit::insert(StructureKind::TableCell, location, &after),
            (false, true) => StructureUnit::delete(StructureKind::TableCell, location, &before),
            _ => StructureUnit::replace(StructureKind::TableCell, location, &before, &after),
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(unit).both(location).both("\r\n").sides(&before, &after);
        text.finish()
    }

    pub(super) fn primary_location(page: u32, paragraph: CellParagraph, range: &Range<usize>) -> String {
        format!("{}쪽 · {}행 {}열 · 병합 주 셀 {}번째 문단 · UTF-8 {}–{}",
            u64::from(page) + 1, u32::from(paragraph.row) + 1, u32::from(paragraph.column) + 1,
            paragraph.paragraph + 1, range.start, range.end)
    }

    pub(super) fn plain_location(page: u32, paragraph: CellParagraph) -> String {
        format!("{}쪽 · {}행 {}열 · 일반 셀 {}번째 문단",
            u64::from(page) + 1, u32::from(paragraph.row) + 1, u32::from(paragraph.column) + 1, paragraph.paragraph + 1)
    }

    impl ReplacePrimaryReview {
        /// The replaced range of the merged primary cell paragraph.
        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            let target = &self.0;
            // The stored paragraph keeps the text outside the range, so the replacement is the rest.
            let (selected, replacement) = if target.field_tail {
                (target.original.as_str(), self.1.as_str())
            } else {
                let tail = target.original.len() - target.range.end;
                (&target.original[target.range.clone()], &self.1[target.range.start..self.1.len() - tail])
            };
            let location = primary_location(target.context.page, target.paragraph, &target.range);
            cell_text(&location, selected, replacement).units
        }
    }

    impl SimpleCellTextReview {
        /// The selected text of a plain cell paragraph and its replacement.
        pub(crate) fn structure_units(&self) -> Vec<StructureUnit> {
            let target = &self.0;
            let selected = target.original.get(target.range.bytes.clone()).unwrap_or_default();
            cell_text(&plain_location(target.context.page, target.range.paragraph), selected, &self.1).units
        }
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
    split_primary_fixture_with_second("둘째", false)
}

#[cfg(test)]
fn split_primary_fixture_with_second(text: &str, bold: bool) -> (Jueony, DocumentVersion, CellParagraph) {
    use jueony_editor_native::{CellTextRange, PageLength, Paragraph, ReplaceCellText, TextPosition, open};

    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let created = editor.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
    let primary = CellParagraph { table: created.table, row: 0, column: 0, paragraph: 0 };
    let mut version = created.version;
    for (paragraph, replacement) in [
        (primary, "주 셀"), (CellParagraph { column: 1, ..primary }, text),
        (CellParagraph { row: 1, ..primary }, "이웃"),
    ] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    if bold {
        let second = CellParagraph { column: 1, ..primary };
        version = editor.set_cell_bold(version, second, true).unwrap();
    }
    let merged = editor.edit_table_span(version, primary.table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    (editor, merged, primary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::DocumentError;

    #[test]
    fn n004_source_becoming_readonly_during_preflight_blocks_live_edit() {
        let (seed, merged, owner) = split_primary_fixture();
        let second = CellParagraph { paragraph: 1, ..owner };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            let original = seed.encode_document(merged, format).unwrap();
            std::fs::write(&source, &original).unwrap();
            let mut editor = jueony_editor_native::open();
            let version = editor.open_file(source.clone()).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            let target = ReplacePrimaryTarget::capture(&editor, version, 0, owner, format,
                second.paragraph, "둘".len().."둘째".len()).unwrap();
            let (review, _) = target.propose(&editor, version, 0, Some(owner), format,
                &[ReplacePrimaryCall { slot: 0, replacement: "레".into() }]).unwrap();
            let writable = std::fs::metadata(&source).unwrap().permissions();
            let mut readonly = writable.clone();
            readonly.set_readonly(true);
            let mut saved_copy = false;
            let result = review.approve().apply_with_save(&mut editor, version, 0, owner, format, |copy, edited, path| {
                assert_eq!(copy.merged_primary_paragraph(edited, second), Ok("둘레"));
                copy.save_new_file(edited, path).unwrap();
                std::fs::set_permissions(&source, readonly).unwrap();
                saved_copy = true;
                Ok(())
            });
            std::fs::set_permissions(&source, writable).unwrap();
            assert!(saved_copy);
            assert_eq!(result, Err(AgentEditError::ProtectedRange));
            assert_eq!(std::fs::read(&source).unwrap(), original);
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        }
    }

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
    fn n004_duplicate_text_in_plain_merged_sibling_keeps_its_paragraph() {
        check_duplicate_text_in_merged_sibling(false);
    }

    #[test]
    fn n004_duplicate_text_in_bold_merged_sibling_keeps_its_direct_style() {
        check_duplicate_text_in_merged_sibling(true);
    }

    fn check_duplicate_text_in_merged_sibling(bold: bool) {
        let (mut editor, merged, owner) = if bold {
            split_primary_fixture_with_second("둘 셀", true)
        } else {
            split_primary_fixture()
        };
        let second = CellParagraph { paragraph: 1, ..owner };
        let neighbor = CellParagraph { row: 1, ..owner };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let seed = editor.encode_document(merged, format).unwrap();
            let version = editor.open_document(&seed).unwrap();
            let version = if bold { version } else {
                editor.replace_merged_primary_paragraph(version, second, "둘째", "둘 셀").unwrap()
            };
            let original = editor.encode_document(version, format).unwrap();
            let version = editor.open_document(&original).unwrap();
            let before = editor.page_layout(version, 0..1).unwrap();
            assert_eq!(before.total_pages, 1);
            let shapes = |editor: &Jueony, version| {
                [owner, second].map(|cell| editor.merged_primary_paragraph_shape_ids(version, cell).unwrap())
            };
            let expected_shapes = shapes(&editor, version);
            let bold_text = |layout: &jueony_editor_native::PageLayout| {
                layout.pages[0].text.iter().filter(|run| run.font_weight == jueony_editor_native::FontWeight::Bold)
                    .map(|run| run.text.as_str()).collect::<String>()
            };
            if bold {
                assert_ne!(expected_shapes[0].2, expected_shapes[1].2);
                assert_eq!(bold_text(&before), "둘 셀");
            }
            let range = "둘 ".len().."둘 셀".len();
            let propose = |editor: &Jueony| {
                let target = ReplacePrimaryTarget::capture(editor, version, 0, owner, format, second.paragraph, range.clone()).unwrap();
                target.propose(editor, version, 0, Some(owner), format,
                    &[ReplacePrimaryCall { slot: 0, replacement: "칸".into() }]).unwrap()
            };
            let (declined, comparison) = propose(&editor);
            assert!(comparison.before.contains("2번째 문단") && comparison.before.ends_with("셀"));
            drop(declined);
            let (misdirected, _) = propose(&editor);
            let covered = CellParagraph { column: 1, ..owner };
            assert_eq!(misdirected.approve().apply(&mut editor, version, 0, covered, format),
                Err(AgentEditError::ChangedContext));
            assert_eq!(editor.encode_document(version, format).unwrap(), original);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

            let (review, _) = propose(&editor);
            let changed = review.approve().apply(&mut editor, version, 0, owner, format).unwrap();
            let bytes = editor.encode_document(changed, format).unwrap();
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.merged_primary_paragraph(reopened, owner), Ok("주 셀"));
            assert_eq!(editor.merged_primary_paragraph(reopened, second), Ok("둘 칸"));
            assert_eq!(editor.cell_paragraph(reopened, neighbor), Ok("이웃"));
            assert_eq!(shapes(&editor, reopened), expected_shapes);
            let layout = editor.page_layout(reopened, 0..1).unwrap();
            if bold { assert_eq!(bold_text(&layout), "둘 칸"); }
            assert_eq!(layout.pages[0].merged_cells, before.pages[0].merged_cells);
            assert_eq!(layout.pages[0].table_cells, before.pages[0].table_cells);
            let undo = editor.undo(changed).unwrap();
            assert_eq!(editor.encode_document(undo, format).unwrap(), original);
            assert_eq!(editor.undo(undo), Err(DocumentError::HistoryUnavailable));
            if bold {
                let redo = editor.redo(undo).unwrap();
                assert_eq!(editor.encode_document(redo, format).unwrap(), bytes);
                assert_eq!(editor.redo(redo), Err(DocumentError::HistoryUnavailable));
            }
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
    fn n004_late_readonly_source_rejects_approved_merged_paragraph() {
        let (seed, merged, owner) = split_primary_fixture();
        let second = CellParagraph { paragraph: 1, ..owner };
        let neighbor = CellParagraph { row: 1, ..owner };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            let original = seed.encode_document(merged, format).unwrap();
            std::fs::write(&source, &original).unwrap();
            let mut editor = jueony_editor_native::open();
            let version = editor.open_file(source.clone()).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            let approve = |editor: &Jueony| {
                let range = "둘".len().."둘째".len();
                let target = ReplacePrimaryTarget::capture(editor, version, 0, owner, format, second.paragraph, range).unwrap();
                let (review, _) = target.propose(editor, version, 0, Some(owner), format,
                    &[ReplacePrimaryCall { slot: 0, replacement: "레".into() }]).unwrap();
                review.approve()
            };
            let approval = approve(&editor);
            let writable = std::fs::metadata(&source).unwrap().permissions();
            let mut readonly = writable.clone();
            readonly.set_readonly(true);
            std::fs::set_permissions(&source, readonly).unwrap();
            let rejected = approval.apply(&mut editor, version, 0, owner, format);
            std::fs::set_permissions(&source, writable).unwrap();

            assert_eq!(rejected, Err(AgentEditError::ProtectedRange));
            assert_eq!(std::fs::read(&source).unwrap(), original);
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

            let changed = approve(&editor).apply(&mut editor, version, 0, owner, format).unwrap();
            assert_eq!(changed.revision, version.revision + 1);
            let copy = scratch.path().join(format!("copy.{extension}"));
            editor.save_new_file(changed, copy.clone()).unwrap();
            let mut reopened = jueony_editor_native::open();
            let saved = reopened.open_file(copy).unwrap();
            assert_eq!(reopened.merged_primary_paragraph(saved, owner), Ok("주 셀"));
            assert_eq!(reopened.merged_primary_paragraph(saved, second), Ok("둘레"));
            assert_eq!(reopened.cell_paragraph(saved, neighbor), Ok("이웃"));
            let undone = editor.undo(changed).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(&source).unwrap(), original);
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

#[cfg(test)]
#[test]
fn a032_simple_cell_local_review_round_trip() {
    use jueony_editor_native::{CellTextRange, DocumentError, Paragraph, open};

    let mut seed = open();
    let version = seed.open_document(include_bytes!("../tests/fixtures/a032-styled-cell.hwpx")).unwrap();
    let table = seed.tables(version, Paragraph { section: 0, index: 0 }).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let neighbor = CellParagraph { column: 1, ..cell };
    let font_sizes = |editor: &Jueony, version, glyphs: &str| {
        editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
            .filter(|run| run.text.chars().any(|ch| glyphs.contains(ch)))
            .map(|run| run.font_size).collect::<Vec<_>>()
    };
    let selection = CellTextRange { paragraph: cell, bytes: "앞".len().."앞🙂".len() };
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("source.{ext}"));
        let bytes = seed.encode_document(version, format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        let selected_sizes = font_sizes(&editor, version, "앞🙂뒤");
        let neighbor_sizes = font_sizes(&editor, version, "이웃");
        let size = selected_sizes[0];
        assert!(selected_sizes.iter().all(|&value| value == size));
        assert!(!neighbor_sizes.is_empty() && neighbor_sizes.iter().all(|&value| value < size));
        let capture = |editor: &Jueony| SimpleCellTextTarget::capture(editor, version, 0, 1, selection.clone(), format);
        let target = capture(&editor).unwrap();
        assert_eq!(target.excerpt(&editor, version, 0, 1, &selection, format).unwrap(), "🙂");
        assert!(target.excerpt(&editor, version, 0, 2, &selection, format).is_err());
        assert!(target.excerpt(&editor, version, 1, 1, &selection, format).is_err());
        assert!(capture(&editor).unwrap().propose(&[ReplacePrimaryCall { slot: 1, replacement: "X".into() }]).is_err());
        assert!(capture(&editor).unwrap().propose(&[ReplacePrimaryCall { slot: 0, replacement: "X\nY".into() }]).is_err());
        let calls = [ReplacePrimaryCall { slot: 0, replacement: "새".into() }];
        let (cancelled, _) = capture(&editor).unwrap().propose(&calls).unwrap();
        assert_eq!(cancelled.apply_after_confirmation(false, &mut editor, version, 0, 1, &selection, format).unwrap(), version);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        let (approved, _) = capture(&editor).unwrap().propose(&calls).unwrap();
        let updated = approved.apply_after_confirmation(true, &mut editor, version, 0, 1, &selection, format).unwrap();
        assert_eq!(updated.revision, version.revision + 1);
        let copy = scratch.path().join(format!("copy.{ext}"));
        editor.save_new_file(updated, copy.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(copy).unwrap();
        assert_eq!(reopened.cell_paragraph(saved, cell), Ok("앞새뒤"));
        assert_eq!(reopened.cell_paragraph(saved, neighbor), Ok("이웃"));
        let reopened_sizes = font_sizes(&reopened, saved, "앞새뒤");
        assert!(!reopened_sizes.is_empty() && reopened_sizes.iter().all(|&value| value == size));
        assert_eq!(font_sizes(&reopened, saved, "이웃"), neighbor_sizes);
        let undone = editor.undo(updated).unwrap();
        assert_eq!(editor.cell_paragraph(undone, cell), Ok("앞🙂뒤"));
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&source).unwrap(), bytes);

        use jueony_editor_native::workspaces::{
            FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
        };
        let mut editor = open();
        let version = editor.open_file(source.clone()).unwrap();
        // Document versions are unique across editors, so capture against this editor's version.
        let capture = |editor: &Jueony| SimpleCellTextTarget::capture(editor, version, 0, 1, selection.clone(), format);
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "A032" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(scratch.path())).unwrap();
        let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &profile, workspace).unwrap();
        let relative = FolderRelativePath::parse(std::path::Path::new(source.file_name().unwrap())).unwrap();
        editor.bind_workspace_edit_policy(version, Some(profile.clone()), source.clone());
        let (locked, _) = capture(&editor).unwrap().propose(&calls).unwrap();
        policy.protect_file(&relative, true).unwrap();
        assert!(locked.apply_after_confirmation(true, &mut editor, version, 0, 1, &selection, format).is_err());
        policy.protect_file(&relative, false).unwrap();
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let (replaced, _) = capture(&editor).unwrap().propose(&calls).unwrap();
        let old = scratch.path().join(format!("old.{ext}"));
        std::fs::rename(&source, &old).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        assert!(replaced.apply_after_confirmation(true, &mut editor, version, 0, 1, &selection, format).is_err());
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}

#[cfg(test)]
#[path = "n004_spanning_primary_agent_test.rs"]
mod spanning_primary_agent_test;

// It drives `Preview` and the agent edit controller, which the R10 context boundary target
// (it includes this file) stubs or leaves out, as the other desktop agent tests are gated.
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "a047_agent_test.rs"]
mod a047_agent_test;
