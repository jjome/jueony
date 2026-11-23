use ::rhwp::model::{
    control::Control,
    paragraph::{ColumnBreakType, Paragraph},
};
use ::rhwp::parser::{detect_format, parse_document_with_metadata, FileFormat, ParseError};
use ::rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;
use std::sync::{Arc, Weak};

use crate::{
    AppliedEdit, BodyParagraph, CheckpointError, CreateDocumentError, DocumentEdit, DocumentFormat,
    EditDocumentError, EncodeDocumentError, LayoutDocumentError, NewDocument, OpenDocumentError,
    Page, PageLayout, PageRange, PageTextRun, ReadDocumentError, Rect, TextPosition, TextRange,
};

pub(super) struct EngineDocument {
    core: DocumentCore,
    checkpoints: Vec<CheckpointEntry>,
}

pub(super) struct EngineCheckpoint(Arc<()>);

struct CheckpointEntry {
    snapshot: u32,
    token: Weak<()>,
}

impl EngineDocument {
    pub(super) fn create(settings: NewDocument) -> Result<Self, CreateDocumentError> {
        let mut core = DocumentCore::new_empty();
        match settings {
            NewDocument::A4Portrait => core
                .create_blank_document_native()
                .map_err(|_| CreateDocumentError)?,
        };
        Ok(Self { core, checkpoints: Vec::new() })
    }

    pub(super) fn open(bytes: &[u8]) -> Result<Self, OpenDocumentError> {
        match detect_format(bytes) {
            FileFormat::Hwp | FileFormat::Hwpx => {}
            FileFormat::Empty => return Err(OpenDocumentError::InvalidDocument),
            FileFormat::DrmProtected => return Err(OpenDocumentError::ProtectedDocument),
            _ => return Err(OpenDocumentError::UnsupportedFormat),
        }
        let core = DocumentCore::from_bytes(bytes).map_err(|_| classify_open_failure(bytes))?;
        let header = &core.document().header;
        if header.distribution || header.encrypted {
            return Err(OpenDocumentError::ProtectedDocument);
        }
        Ok(Self { core, checkpoints: Vec::new() })
    }

    pub(super) fn paragraph_text(&self, paragraph: BodyParagraph) -> Result<&str, ReadDocumentError> {
        body_paragraph(&self.core, paragraph)
            .map(|paragraph| paragraph.text.as_str())
            .ok_or(ReadDocumentError::ParagraphNotFound)
    }

    pub(super) fn apply(&mut self, edit: DocumentEdit<'_>) -> Result<AppliedEdit, EditDocumentError> {
        match edit {
            DocumentEdit::ReplaceText { range, replacement } => {
                self.replace_text(range, replacement)
            }
            DocumentEdit::SplitParagraph { at } => self.split_paragraph(at),
            DocumentEdit::JoinParagraphs { first } => self.join_paragraphs(first),
            DocumentEdit::InsertTable { at, rows, columns } => self.insert_table(at, rows, columns),
        }
    }

    fn replace_text(
        &mut self,
        range: TextRange,
        replacement: &str,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let original = editable_paragraph(&self.core, target)?.text.as_str();
        let before = original
            .get(..range.bytes.start)
            .ok_or(EditDocumentError::InvalidRange)?;
        let selected = original
            .get(range.bytes.clone())
            .ok_or(EditDocumentError::InvalidRange)?;
        if replacement.chars().any(char::is_control) || selected.chars().any(char::is_control) {
            return Err(EditDocumentError::UnsupportedContent);
        }

        let insertion_end = Some(TextPosition {
            paragraph: target,
            byte: range.bytes.start + replacement.len(),
        });
        let changed = selected != replacement;
        if changed {
            let start = before.chars().count();
            let count = selected.chars().count();
            let mut expected = original.to_owned();
            expected.replace_range(range.bytes, replacement);

            self.atomic_edit(|core| {
                if count != 0 {
                    core.delete_text_native(target.section, target.paragraph, start, count)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                if !replacement.is_empty() {
                    core.insert_text_native(target.section, target.paragraph, start, replacement)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                if body_paragraph(core, target).map(|paragraph| paragraph.text.as_str())
                    != Some(expected.as_str())
                {
                    return Err(EditDocumentError::EditFailed);
                }
                Ok(())
            })?;
        }

        Ok(AppliedEdit {
            changed,
            affected_from: target,
            insertion_end,
        })
    }

    fn split_paragraph(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let first = at.paragraph;
        let original = structurally_editable_paragraph(&self.core, first)?;
        let (prefix, suffix) = original
            .text
            .split_at_checked(at.byte)
            .ok_or(EditDocumentError::InvalidRange)?;
        let offset = prefix.chars().count();
        let prefix = prefix.to_owned();
        let suffix = suffix.to_owned();
        let original_count = self.core.document().sections[first.section].paragraphs.len();
        let next = BodyParagraph {
            paragraph: first.paragraph + 1,
            ..first
        };

        self.atomic_edit(|core| {
            core.split_paragraph_native(first.section, first.paragraph, offset, None)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let paragraphs = &core.document().sections[first.section].paragraphs;
            if paragraphs.len() != original_count + 1
                || paragraphs[first.paragraph].text != prefix
                || paragraphs[next.paragraph].text != suffix
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;

        Ok(AppliedEdit {
            changed: true,
            affected_from: first,
            insertion_end: Some(TextPosition {
                paragraph: next,
                byte: 0,
            }),
        })
    }

    fn join_paragraphs(&mut self, first: BodyParagraph) -> Result<AppliedEdit, EditDocumentError> {
        let previous = structurally_editable_paragraph(&self.core, first)?;
        let next = BodyParagraph {
            paragraph: first.paragraph + 1,
            ..first
        };
        let following = structurally_editable_paragraph(&self.core, next)?;
        if !following.controls.is_empty()
            || following.column_type != ColumnBreakType::None
            || following.raw_break_type != 0
            || following.numbering_restart.is_some()
            || following.style_id != previous.style_id
            || following.para_shape_id != previous.para_shape_id
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let original_count = self.core.document().sections[first.section].paragraphs.len();
        let insertion_end = Some(TextPosition {
            paragraph: first,
            byte: previous.text.len(),
        });
        let mut expected = previous.text.clone();
        expected.push_str(&following.text);

        self.atomic_edit(|core| {
            core.merge_paragraph_native(first.section, next.paragraph)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let paragraphs = &core.document().sections[first.section].paragraphs;
            if paragraphs.len() != original_count - 1 || paragraphs[first.paragraph].text != expected {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;

        Ok(AppliedEdit {
            changed: true,
            affected_from: first,
            insertion_end,
        })
    }

    fn insert_table(
        &mut self,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if rows == 0 || !(1..=256).contains(&columns) {
            return Err(EditDocumentError::InvalidTableSize);
        }
        let target = at.paragraph;
        let text = editable_paragraph(&self.core, target)?.text.as_str();
        let start = text
            .get(..at.byte)
            .ok_or(EditDocumentError::InvalidRange)?
            .chars()
            .count();
        self.atomic_edit(|core| {
            core.create_table_native(target.section, target.paragraph, start, rows, columns)
                .map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: target,
            insertion_end: None,
        })
    }

    fn atomic_edit(
        &mut self,
        apply: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<(), EditDocumentError> {
        self.prune_checkpoints();
        let snapshot = self.core.save_snapshot_native();
        let mut result = apply(&mut self.core);
        if result.is_err() && self.core.restore_snapshot_native(snapshot).is_err() {
            result = Err(EditDocumentError::RecoveryFailed);
        }
        self.core.discard_snapshot_native(snapshot);
        result
    }

    pub(super) fn checkpoint(&mut self) -> Result<EngineCheckpoint, CheckpointError> {
        self.prune_checkpoints();
        // One slot stays available to roll back an edit without evicting active history.
        if self.checkpoints.len() >= DocumentCore::MAX_SNAPSHOTS - 1 {
            return Err(CheckpointError::CapacityReached);
        }
        let token = Arc::new(());
        self.checkpoints.push(CheckpointEntry {
            snapshot: self.core.save_snapshot_native(),
            token: Arc::downgrade(&token),
        });
        Ok(EngineCheckpoint(token))
    }

    pub(super) fn restore_checkpoint(&mut self, checkpoint: &EngineCheckpoint) -> Result<(), CheckpointError> {
        let index = self.checkpoint_index(checkpoint)?;
        self.core.restore_snapshot_native(self.checkpoints[index].snapshot)
            .map_err(|_| CheckpointError::RestoreFailed)?;
        Ok(())
    }

    pub(super) fn discard_checkpoint(&mut self, checkpoint: &EngineCheckpoint) -> Result<(), CheckpointError> {
        let index = self.checkpoint_index(checkpoint)?;
        let entry = self.checkpoints.swap_remove(index);
        self.core.discard_snapshot_native(entry.snapshot);
        Ok(())
    }

    fn checkpoint_index(&self, checkpoint: &EngineCheckpoint) -> Result<usize, CheckpointError> {
        self.checkpoints.iter()
            .position(|entry| std::ptr::eq(entry.token.as_ptr(), Arc::as_ptr(&checkpoint.0)))
            .ok_or(CheckpointError::InvalidCheckpoint)
    }

    fn prune_checkpoints(&mut self) {
        self.checkpoints.retain(|entry| {
            if entry.token.strong_count() != 0 {
                return true;
            }
            self.core.discard_snapshot_native(entry.snapshot);
            false
        });
    }

    pub(super) fn layout(&self, range: PageRange) -> Result<PageLayout, LayoutDocumentError> {
        let total_pages = self.core.page_count();
        if range.0.start > range.0.end || range.0.end > total_pages {
            return Err(LayoutDocumentError::InvalidPageRange);
        }

        let mut pages = Vec::new();
        for index in range.0 {
            let tree = self
                .core
                .build_page_render_tree(index)
                .map_err(|_| LayoutDocumentError::LayoutFailed)?;
            let mut page = Page {
                index,
                size: page_rect(tree.root.bbox),
                text: Vec::new(),
                tables: Vec::new(),
            };
            collect_preview(&tree.root, &mut page);
            pages.push(page);
        }
        Ok(PageLayout { total_pages, pages })
    }

    pub(super) fn encode(&self, format: DocumentFormat) -> Result<Vec<u8>, EncodeDocumentError> {
        let document = match format {
            DocumentFormat::Hwp => self.core.export_hwp_with_adapter_snapshot_with_report(),
            DocumentFormat::Hwpx => self.core.export_hwpx_native_with_report(),
        }
        .map_err(|_| EncodeDocumentError::SerializationFailed)?;
        if !document.content_loss().is_empty() {
            return Err(EncodeDocumentError::ContentLoss);
        }
        Ok(document.into_bytes())
    }
}

fn classify_open_failure(bytes: &[u8]) -> OpenDocumentError {
    // The document constructor flattens parser errors to a display string.
    // Consult the typed parser only on failure to recover the caller-facing category.
    match parse_document_with_metadata(bytes) {
        Err(ParseError::EncryptedDocument) => OpenDocumentError::ProtectedDocument,
        Err(ParseError::UnsupportedFormat { .. }) => OpenDocumentError::UnsupportedFormat,
        Err(_) => OpenDocumentError::InvalidDocument,
        Ok(_) => OpenDocumentError::OpenFailed,
    }
}

fn body_paragraph(core: &DocumentCore, target: BodyParagraph) -> Option<&Paragraph> {
    core.document()
        .sections
        .get(target.section)?
        .paragraphs
        .get(target.paragraph)
}

fn editable_paragraph(core: &DocumentCore, target: BodyParagraph) -> Result<&Paragraph, EditDocumentError> {
    let paragraph = body_paragraph(core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
    if !paragraph.field_ranges.is_empty()
        || paragraph.controls.iter().any(|control| {
            !matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))
        })
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(paragraph)
}

fn structurally_editable_paragraph(
    core: &DocumentCore,
    target: BodyParagraph,
) -> Result<&Paragraph, EditDocumentError> {
    let paragraph = editable_paragraph(core, target)?;
    // The ten standard header bytes contain counters and the paragraph instance ID.
    // Nonzero trailing bytes can describe revision metadata that a join would discard.
    let extended_revision = paragraph
        .raw_header_extra
        .get(10..)
        .is_some_and(|extension| extension.iter().any(|&byte| byte != 0));
    if !paragraph.orphan_field_ends.is_empty()
        || !paragraph.range_tags.is_empty()
        || !paragraph.title_marks.is_empty()
        || !paragraph.markpen_marks.is_empty()
        || paragraph.text.chars().any(char::is_control)
        || extended_revision
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(paragraph)
}

fn page_rect(bounds: BoundingBox) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
    }
}

fn collect_preview(node: &RenderNode, page: &mut Page) {
    if !node.visible || node.editor_only {
        return;
    }
    match &node.node_type {
        RenderNodeType::TextRun(run) if !run.is_vertical && run.rotation == 0.0 => {
            let text = run.display_or_text();
            if !text.is_empty() {
                page.text.push(PageTextRun {
                    text: text.to_owned(),
                    bounds: page_rect(node.bbox),
                    baseline_y: node.bbox.y + run.baseline,
                    font_family: run.style.font_family.clone(),
                    font_size: run.style.font_size,
                });
            }
        }
        RenderNodeType::Table(_) => page.tables.push(page_rect(node.bbox)),
        _ => {}
    }
    for child in &node.children {
        collect_preview(child, page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn insert(text: &str) -> DocumentEdit<'_> {
        DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: text,
        }
    }

    fn first_visible_font_size(document: &EngineDocument) -> f64 {
        document.layout(PageRange(0..1)).unwrap().pages[0].text[0].font_size
    }

    #[test]
    fn checkpoints_restore_character_formatted_layout() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.apply(insert("본문")).unwrap();
        let plain = document.checkpoint().unwrap();
        let plain_size = first_visible_font_size(&document);
        document.core.apply_char_format_native(0, 0, 0, 2, r#"{"fontSize":2000}"#).unwrap();
        let styled = document.checkpoint().unwrap();
        let styled_size = first_visible_font_size(&document);
        assert!(styled_size > plain_size);

        document.restore_checkpoint(&plain).unwrap();
        assert_eq!(first_visible_font_size(&document), plain_size);
        document.restore_checkpoint(&styled).unwrap();
        assert_eq!(first_visible_font_size(&document), styled_size);
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "본문");
    }

    #[test]
    fn capacity_preserves_checkpoints_during_an_edit_and_recovers_dropped_slots() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let mut checkpoints = (1..DocumentCore::MAX_SNAPSHOTS)
            .map(|_| document.checkpoint().unwrap())
            .collect::<Vec<_>>();
        assert!(matches!(document.checkpoint(), Err(CheckpointError::CapacityReached)));
        document.apply(insert("new text")).unwrap();
        document.restore_checkpoint(&checkpoints[0]).unwrap();
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "");

        drop(checkpoints.pop());
        let newest = document.checkpoint().unwrap();
        document.restore_checkpoint(&newest).unwrap();
        assert!(matches!(document.checkpoint(), Err(CheckpointError::CapacityReached)));
    }
}
