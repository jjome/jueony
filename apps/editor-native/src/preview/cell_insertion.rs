//! 입력's objects with the caret in a table cell (a merged one and one of a nested table too):
//! pictures, charts drawn as pictures, OLE objects, shapes, text boxes, form objects, fields and
//! links go in at the caret as in the body (Hangul 2024 runs the same commands there). An object
//! wider than the cell is made to fit it, its sides kept in proportion.

use super::*;
use jueony_editor_native::text_format::{FormatTarget, StoryObject};
use jueony_editor_native::{CellConversionSpan, ConversionPlace};

/// The cell's own inner margins on both sides, about 3.6 mm, kept free.
const CELL_MARGINS: u32 = 1020;
const SMALLEST_SIDE: u32 = 283;

impl Preview {
    /// Whether 입력's commands put their object in a cell now: the caret is in one, no F5 block.
    pub(crate) fn inserts_in_cell(&self) -> bool {
        self.cell_insertion_point().is_some()
    }

    pub(super) fn cell_insertion_point(&self) -> Option<(ConversionPlace, usize)> {
        let target = match self.story_format_target()? {
            FormatTarget::Cell(span @ (CellConversionSpan::Text(_) | CellConversionSpan::NestedText { .. })) => FormatTarget::Cell(span),
            _ => return None,
        };
        let (place, _) = self.editor.format_places(self.version, &target).ok()?.into_iter().next()?;
        let byte = match (self.cell_focus, self.active_cell_view().map(|view| view.location)) {
            (Some(focus), None) => focus.caret.byte,
            (_, Some(CellViewLocation::Caret { byte, .. })) => byte as usize,
            _ => return None,
        };
        Some((place, byte))
    }

    /// The width an object may take in the caret's cell.
    fn cell_inner_width(&self) -> Option<u32> {
        let (table, row, column, nested) = match (self.cell_focus, self.active_cell_view()) {
            (Some(focus), None) => (focus.caret.paragraph.table, focus.caret.paragraph.row, focus.caret.paragraph.column, false),
            (_, Some(view)) => match (view.path.owners().first(), view.location) {
                (Some(owner), _) => (view.path.root(), owner.cell.row, owner.cell.column, true),
                (None, CellViewLocation::Caret { cell, .. }) => (view.path.root(), cell.row, cell.column, false),
                _ => return None,
            },
            _ => return None,
        };
        let page = self.page()?;
        let bounds = page.table_cells.iter().chain(&page.merged_cells)
            .find(|cell| cell.table == table && cell.row == row && cell.column == column)?.bounds;
        // Page DIPs (1/96 inch) to 1/7200 inch. A nested table's own cell is narrower still.
        let width = (bounds.width.max(0.0) * 75.0) as u32;
        let width = if nested { width / 2 } else { width };
        Some(width.saturating_sub(CELL_MARGINS).max(SMALLEST_SIDE))
    }

    /// `size` made to fit the caret's cell.
    fn fitted(&self, (width, height): (u32, u32)) -> (PageLength, PageLength) {
        match self.cell_inner_width().filter(|limit| *limit < width) {
            Some(limit) => {
                let scaled = (u64::from(height) * u64::from(limit) / u64::from(width)) as u32;
                (PageLength(limit), PageLength(if height == 0 { 0 } else { scaled.max(SMALLEST_SIDE) }))
            }
            None => (PageLength(width), PageLength(height)),
        }
    }

    /// Puts what `object` makes in the caret's cell; None when the caret is in no cell, and then the
    /// body's command runs.
    pub(super) fn put_in_cell(&mut self, object: impl FnOnce(&Self) -> StoryObject) -> Option<Result<(), DocumentError>> {
        let (place, byte) = self.cell_insertion_point()?;
        let object = object(self);
        Some(self.editor.insert_in_story(self.version, &place, byte, &object).map(|(version, byte)| {
            self.cancel_pending_input();
            self.show_cell_caret(version, byte);
        }))
    }

    /// The cell paragraph the caret is in, its text and the block in it (empty at the caret).
    pub(crate) fn cell_text_at_caret(&self) -> Option<(ConversionPlace, String, std::ops::Range<usize>)> {
        let (span, bytes) = match self.story_format_target()? {
            FormatTarget::Cell(CellConversionSpan::Text(mut range)) => {
                let bytes = range.bytes.clone();
                range.bytes.start = 0;
                (CellConversionSpan::Text(range), bytes)
            }
            FormatTarget::Cell(CellConversionSpan::NestedText { address, bytes }) => {
                (CellConversionSpan::NestedText { address, bytes: 0..bytes.end }, bytes)
            }
            _ => return None,
        };
        let scope = jueony_editor_native::ConversionScope::Cell(span);
        let first = self.editor.conversion_paragraphs(self.version, &scope).ok()?.into_iter().next()?;
        Some((first.place, first.text, bytes))
    }

    /// Puts `text` in place of `bytes` of a paragraph [`Self::cell_text_at_caret`] gave, with the
    /// caret after it, as one undo step.
    pub(crate) fn replace_at_cell_caret(&mut self, place: ConversionPlace, bytes: std::ops::Range<usize>, text: String) -> Result<(), DocumentError> {
        let after = bytes.start + text.len();
        let change = jueony_editor_native::StoryCharacterReplacement { place, bytes, text };
        let version = self.editor.replace_story_characters(self.version, &[change])?;
        self.cancel_pending_input();
        self.show_cell_caret(version, after);
        Ok(())
    }

    /// Shows `version` with the caret at `byte` of the cell paragraph it is in.
    fn show_cell_caret(&mut self, version: DocumentVersion, byte: usize) {
        if let Some((path, cell, paragraph)) = self.active_cell_view().and_then(|view| match view.location {
            CellViewLocation::Caret { cell, paragraph, .. } => Some((view.path.clone(), cell, paragraph)),
            CellViewLocation::Block { .. } => None,
        }) {
            self.cell_view = None;
            self.refresh_story_page(version);
            let location = CellViewLocation::Caret { cell, paragraph, byte: byte as u32 };
            if self.set_cell_view(path, location).is_none() {
                self.show_notice("개체를 넣었습니다. 이 셀에서는 개체 옆에 캐럿을 다시 놓지 못합니다.");
            }
        } else if let Some(focus) = self.cell_focus {
            self.publish_cell_caret(version, CellTextPosition { byte, ..focus.caret });
        }
    }

    /// A picture file's bytes in the cell, at its own `size` (1/7200 inch) or as wide as the cell.
    pub(crate) fn insert_cell_picture(&mut self, size: (PageLength, PageLength), bytes: &[u8]) -> Result<(), DocumentError> {
        self.put_in_cell(|preview| {
            let (width, height) = preview.fitted((size.0.0, size.1.0));
            StoryObject::Png { width, height, bytes: bytes.to_vec() }
        }).unwrap_or(Err(DocumentError::Unsupported))
    }

    pub(super) fn insert_cell_ole(&mut self, storage: &[u8], size: (u32, u32), icon: bool, link: bool) -> Option<Result<(), DocumentError>> {
        self.put_in_cell(|preview| {
            let (width, height) = preview.fitted(size);
            StoryObject::Ole { storage: storage.to_vec(), width, height, icon, link }
        })
    }

    pub(super) fn insert_cell_shape(&mut self, kind: u8, text: &str) -> Option<Result<(), DocumentError>> {
        self.put_in_cell(|preview| {
            let size = match kind {
                0 => (17008, 5669),
                7 => (5669, 17008),
                3 => (11339, 0),
                // 문단 띠 is as wide as the cell.
                8 => (preview.cell_inner_width().unwrap_or(11339), SMALLEST_SIDE.max(300)),
                _ => (11339, 8504),
            };
            let (width, height) = preview.fitted(size);
            StoryObject::Shape { kind, width, height, text: text.to_owned() }
        })
    }
}
