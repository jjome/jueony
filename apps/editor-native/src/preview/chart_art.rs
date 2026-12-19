//! 차트 and 글맵시 on the page: which one is chosen, its content, a new one at the caret or beside a
//! table, and the changes its dialog and commands make.
use super::*;
use jueony_editor_native::{CommentParagraph, DrawnContent, HiddenCommentAddress, ObjectPath, PageObjectKind, Paragraph};

/// A chosen 차트 or 글맵시 as a dialog was opened on it.
#[derive(Clone, Debug)]
pub(crate) struct DrawnTarget {
    version: DocumentVersion,
    path: ObjectPath,
    pub(crate) content: DrawnContent,
    /// Width over height on the page.
    pub(crate) ratio: f64,
}

/// Cells to make a chart of, and the paragraph it goes in.
#[derive(Clone, Debug)]
pub(crate) struct ChartCells {
    version: DocumentVersion,
    table: Paragraph,
    pub(crate) rows: Vec<Vec<String>>,
}

impl Preview {
    fn chosen_kind(&self) -> Option<PageObjectKind> {
        self.selected_object().map(|object| object.kind)
    }

    /// Whether one chart is chosen, for the 차트 commands and their ribbon tabs.
    pub(crate) fn chart_chosen(&self) -> bool {
        self.chosen_kind() == Some(PageObjectKind::Chart)
    }

    /// Whether one 글맵시 is chosen, for its commands and ribbon tab.
    pub(crate) fn text_art_chosen(&self) -> bool {
        self.chosen_kind() == Some(PageObjectKind::TextArt)
    }

    pub(crate) fn drawn_target(&self) -> Option<DrawnTarget> {
        let object = self.selected_object().filter(|object| matches!(object.kind, PageObjectKind::Chart | PageObjectKind::TextArt))?;
        let content = self.editor.drawn_content(self.version, &object.path)?;
        let ratio = (object.bounds.width / object.bounds.height.max(1.0)).clamp(0.1, 10.0);
        Some(DrawnTarget { version: self.version, path: object.path, content, ratio })
    }

    /// The chosen 차트 or 글맵시 becomes `content` and stays chosen, as one undo step.
    pub(crate) fn change_drawn(&mut self, target: &DrawnTarget, content: &DrawnContent) -> Result<bool, DocumentError> {
        if self.version != target.version || self.content_read_only() {
            return Err(DocumentError::StaleVersion);
        }
        let _source = self.hold_text_box_edit_source(target.version)?;
        self.editor.check_document_edit_policy(target.version)?;
        let updated = self.editor.set_drawn_content(target.version, &target.path, content)?;
        if updated == target.version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.refresh_story_page(updated);
        self.clear_pointer_object_focus();
        self.select_object(&target.path);
        Ok(true)
    }

    /// A new 차트 or 글맵시 of `size` (HWPUNIT) at `byte` of `place`, as one undo step; it is chosen.
    pub(crate) fn insert_drawn(
        &mut self, version: DocumentVersion, place: CommentParagraph, byte: usize, content: &DrawnContent, size: (u32, u32),
    ) -> Result<(), DocumentError> {
        if version != self.version || self.content_read_only() {
            return Err(DocumentError::StaleVersion);
        }
        let _source = self.hold_text_box_edit_source(version)?;
        self.editor.check_document_edit_policy(version)?;
        let wanted = match content {
            DrawnContent::Chart { .. } => PageObjectKind::Chart,
            DrawnContent::TextArt(_) => PageObjectKind::TextArt,
        };
        let known: Vec<ObjectPath> = self.page().map(|page| page.drawings.objects.iter().map(|object| object.path.clone()).collect()).unwrap_or_default();
        let (updated, control) = self.editor.insert_drawn_content(version, &place, byte, content, size)?;
        self.cancel_pending_input();
        self.return_to_hidden_comment(&HiddenCommentAddress { paragraph: place.clone(), control, byte }, updated);
        // In the body its path is known; inside a cell or box it is the new object of its kind.
        let path = match place {
            CommentParagraph::Body(anchor) => Some(ObjectPath { anchor, steps: Vec::new(), control }),
            _ => self.page().and_then(|page| {
                page.drawings.objects.iter()
                    .find(|object| object.kind == wanted && object.path.control == control && !known.contains(&object.path))
                    .map(|object| object.path.clone())
            }),
        };
        if let Some(path) = path {
            self.select_object(&path);
        }
        Ok(())
    }

    /// The F5 cell block, or the whole table the caret or the choice is in.
    pub(crate) fn chart_cells(&self) -> Option<ChartCells> {
        if self.content_read_only() {
            return None;
        }
        let (mut range, block) = self.cells_range()?;
        let one = range.rows.0 == range.rows.1 && range.columns.0 == range.columns.1;
        if !block || one {
            (range.rows, range.columns) = ((0, u16::MAX - 1), (0, u16::MAX - 1));
        }
        let rows = self.editor.cells_text(self.version, &range).ok()?;
        Some(ChartCells { version: self.version, table: range.table.anchor, rows })
    }

    /// Whether a table's cells are there to chart.
    pub(crate) fn has_chart_cells(&self) -> bool {
        !self.content_read_only() && self.cells_range().is_some()
    }

    /// A chart of table cells: in the paragraph after the table, or beside it in the last one.
    pub(crate) fn insert_chart_of_cells(&mut self, cells: &ChartCells, content: &DrawnContent, size: (u32, u32)) -> Result<(), DocumentError> {
        let after = Paragraph { index: cells.table.index + 1, ..cells.table };
        self.insert_drawn(cells.version, CommentParagraph::Body(after), 0, content, size)
            .or_else(|_| self.insert_drawn(cells.version, CommentParagraph::Body(cells.table), 0, content, size))
    }
}
