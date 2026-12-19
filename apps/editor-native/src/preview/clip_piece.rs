//! Copying, cutting, pasting and deleting whatever is selected: text with the objects in it, cell
//! blocks, chosen objects and pages. The older commands handle plain text first; what they do not
//! take goes through here.

use super::*;
use crate::clipboard::{ClipboardError, TextClipboard, picture_markup, text_markup};
use jueony_editor_native::clip_model::{ClipContent, ClipEdit, ClipPiece, ClipPlace, ClipRead, ClipSource, ClipSpot, ClipTable, ShapeCopyParts};
use jueony_editor_native::view_preferences::{CellTablePath, CellViewLocation, NestedTableOwner, CellCoordinate};
use jueony_editor_native::CellPathStep;

#[path = "translation.rs"]
pub(crate) mod translation;

/// 셀 붙이기: what copied cells do to the cells they are pasted on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CellPaste {
    #[default]
    Overwrite,
    ContentOnly,
    /// As a table inside the cell.
    Nested,
}

thread_local! {
    static CELL_PASTE: std::cell::Cell<CellPaste> = const { std::cell::Cell::new(CellPaste::Overwrite) };
    /// 쪽 복사하기's page, kept in Jueony as in Hangul, apart from the clipboard.
    static COPIED_PAGE: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
    /// 모양 복사's sample, what it takes from it, and whether it holds a cell.
    static COPIED_SHAPES: std::cell::RefCell<Option<(Vec<u8>, ShapeCopyParts)>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn set_cell_paste(mode: CellPaste) {
    CELL_PASTE.set(mode);
}

/// The table a cell view path leads to.
fn clip_table(path: &CellTablePath) -> ClipTable {
    let root = path.root();
    let mut control = root.control;
    let steps = path.owners().iter().map(|owner| {
        let step = CellPathStep { control, row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize };
        control = owner.control as usize;
        step
    }).collect();
    ClipTable { anchor: root.anchor, path: steps, control }
}

pub(super) fn view_path(spot: &ClipSpot) -> Option<(CellTablePath, CellViewLocation)> {
    let (last, outer) = spot.path.split_last()?;
    let first = spot.path.first()?;
    let owners: Vec<NestedTableOwner> = outer.iter().zip(&spot.path[1..]).map(|(step, next)| NestedTableOwner {
        cell: CellCoordinate { row: step.row, column: step.column }, paragraph: step.paragraph as u32, control: next.control as u32,
    }).collect();
    let path = CellTablePath::new(TableAddress { anchor: spot.anchor, control: first.control }, &owners).ok()?;
    let cell = CellCoordinate { row: last.row, column: last.column };
    Some((path, CellViewLocation::Caret { cell, paragraph: last.paragraph as u32, byte: spot.byte as u32 }))
}

impl Preview {
    /// The body objects that are chosen, however they were chosen.
    pub(crate) fn clip_owners(&self) -> Vec<BodyObjectAddress> {
        if let Some((_, _, chosen)) = self.box_selection.as_ref().filter(|_| self.has_box_selection()) {
            return chosen.iter().map(|(owner, _)| *owner).collect();
        }
        if let Some(owners) = self.mixed_object_owners() {
            return owners.into_iter().map(|owner| match owner {
                MixedObjectOwner::Equation(owner) | MixedObjectOwner::InlinePicture(owner) => owner,
            }).collect();
        }
        if let Some(owners) = self.picture_pair_owners() {
            return owners.to_vec();
        }
        let mix = self.rectangle_object_mix_owners();
        if !mix.is_empty() {
            return mix.into_iter().map(|(_, owner)| owner).collect();
        }
        let triple: Vec<_> = self.rectangle_triple_highlights().into_iter().flatten().collect();
        if !triple.is_empty() {
            return triple;
        }
        let here = |focus: Option<(DocumentVersion, u32, BodyObjectAddress)>| focus.filter(|(version, _, _)| *version == self.version).map(|(_, _, owner)| owner);
        if let Some(owner) = here(self.picture_focus).or_else(|| here(self.equation_focus)).or_else(|| here(self.text_box_focus)) {
            return vec![owner];
        }
        if let Some((rectangle, _)) = self.selected_rectangle() {
            return vec![rectangle.owner];
        }
        if let Some((_, _, owner, _)) = self.ole_focus.filter(|(version, _, _, caret)| *version == self.version && *caret == self.caret && !self.has_body_span()) {
            return vec![owner];
        }
        // An ellipse, group, chart or 글맵시 chosen by a click.
        if self.has_body_span() { Vec::new() } else { self.chosen_owners() }
    }

    /// What is selected, when it is something a copy takes.
    pub(crate) fn clip_source(&self) -> Option<ClipSource> {
        let objects = self.clip_owners();
        if !objects.is_empty() {
            return Some(ClipSource::Objects(objects));
        }
        if self.cell_view.is_some() {
            let focus = self.active_cell_view()?;
            return match focus.location {
                CellViewLocation::Block { anchor, focus: end } => Some(ClipSource::Cells {
                    table: clip_table(&focus.path),
                    rows: (anchor.row.min(end.row), anchor.row.max(end.row)),
                    columns: (anchor.column.min(end.column), anchor.column.max(end.column)),
                }),
                CellViewLocation::Caret { byte, .. } => {
                    let anchor = focus.text_anchor.filter(|anchor| *anchor != byte)?;
                    let (address, _) = body_style_selection::nested_text_position(&focus.path, focus.location)?;
                    Some(ClipSource::Text {
                        start: ClipSpot::nested(&address, byte.min(anchor) as usize), end: ClipSpot::nested(&address, byte.max(anchor) as usize),
                    })
                }
            };
        }
        if let Some((path, CellViewLocation::Block { anchor, focus })) = self.cell_view_location() {
            return Some(ClipSource::Cells {
                table: clip_table(&path),
                rows: (anchor.row.min(focus.row), anchor.row.max(focus.row)),
                columns: (anchor.column.min(focus.column), anchor.column.max(focus.column)),
            });
        }
        if let Some((start, end)) = self.cell_span() {
            return Some(ClipSource::Text { start: start.into(), end: end.into() });
        }
        if let Some(cell) = self.cell_focus {
            let anchor = cell.anchor.filter(|anchor| *anchor != cell.caret.byte)?;
            let at = |byte| ClipSpot::from(CellTextPosition { byte, ..cell.caret });
            return Some(ClipSource::Text { start: at(anchor.min(cell.caret.byte)), end: at(anchor.max(cell.caret.byte)) });
        }
        let anchor = self.selection.anchor().filter(|anchor| *anchor != self.caret)?;
        let (start, end) = if body_order(anchor) < body_order(self.caret) { (anchor, self.caret) } else { (self.caret, anchor) };
        Some(ClipSource::Text { start: start.into(), end: end.into() })
    }

    /// Where a paste goes: over the selection, or at the caret. Copied cells go over cells, unless
    /// they are to stand as a table in the cell.
    fn clip_place(&self, cells: bool) -> Option<ClipPlace> {
        let over_cells = cells && CELL_PASTE.get() != CellPaste::Nested;
        let content_only = CELL_PASTE.get() == CellPaste::ContentOnly;
        let place = |spot: ClipSpot| {
            let Some((last, outer)) = spot.path.split_last().filter(|_| over_cells) else {
                return ClipPlace::Text { start: spot.clone(), end: spot };
            };
            let table = ClipTable { anchor: spot.anchor, path: outer.to_vec(), control: last.control };
            ClipPlace::Cells { table, row: last.row, column: last.column, content_only }
        };
        match self.clip_source() {
            Some(ClipSource::Text { start, end }) if !over_cells || start.path.is_empty() => Some(ClipPlace::Text { start, end }),
            Some(ClipSource::Text { start, .. }) => Some(place(start)),
            Some(ClipSource::Cells { table, rows, columns }) => {
                if over_cells {
                    return Some(ClipPlace::Cells { table, row: rows.0, column: columns.0, content_only });
                }
                // Anything else goes to the end of the block's first cell.
                let mut path = table.path.clone();
                path.push(CellPathStep { control: table.control, row: rows.0, column: columns.0, paragraph: 0 });
                Some(place(ClipSpot { anchor: table.anchor, path, byte: 0 }))
            }
            Some(ClipSource::Objects(_) | ClipSource::Page(_)) => Some(place(self.caret.into())),
            None => {
                if let Some(focus) = self.active_cell_view() {
                    let (address, byte) = body_style_selection::nested_text_position(&focus.path, focus.location)?;
                    return Some(place(ClipSpot::nested(&address, byte)));
                }
                if let Some((version, cell)) = self.merged_cell.filter(|(version, _)| *version == self.version) {
                    debug_assert_eq!(version, self.version);
                    return Some(place(CellTextPosition { paragraph: cell, byte: 0 }.into()));
                }
                Some(place(self.cell_focus.map_or_else(|| self.caret.into(), |cell| cell.caret.into())))
            }
        }
    }

    pub(crate) fn can_paste_piece(&self) -> bool {
        self.editor.check_document_edit_policy(self.version).is_ok() && self.clip_place(false).is_some()
    }

    /// Whether the caret or block is in a table, where copied cells ask how they go in.
    pub(crate) fn pastes_on_cells(&self) -> bool {
        matches!(self.clip_place(false), Some(ClipPlace::Text { start, .. }) if !start.path.is_empty())
    }

    /// Puts the caret where a clipboard edit left it.
    fn publish_clip(&mut self, version: DocumentVersion, spot: Option<ClipSpot>) {
        self.cancel_pending_input();
        self.clear_pointer_object_focus();
        self.picture_focus = None;
        self.clear_picture_pair_focus();
        self.clear_box_selection();
        self.ole_focus = None;
        self.merged_cell = None;
        self.cell_view = None;
        self.cell_span = None;
        self.read_only_body_span = None;
        self.body_span_overlay = None;
        self.selection.clear();
        let body = spot.as_ref().map_or(self.caret, |spot| spot.body().unwrap_or(TextPosition { paragraph: spot.anchor, byte: 0 }));
        if let Some(cell) = spot.as_ref().and_then(ClipSpot::cell).filter(|cell| self.editor.cell_paragraph(version, cell.paragraph).is_ok()) {
            return self.publish_cell_caret(version, cell);
        }
        self.apply_edit(Ok(EditReceipt { version, caret: body }));
        if let Some((path, location)) = spot.as_ref().and_then(view_path) {
            let _ = self.set_cell_view(path, location);
        }
    }

    fn clip_edit(&mut self, edit: ClipEdit<'_>) -> Result<(), DocumentError> {
        self.editor.check_document_edit_policy(self.version)?;
        let (version, spot) = self.editor.clip_edit(self.version, edit)?;
        self.publish_clip(version, spot);
        Ok(())
    }

    /// Copies or cuts the selection with everything in it. `UnsupportedFormat` leaves it to the
    /// older commands.
    pub(super) fn copy_piece(
        &mut self, clipboard: &mut impl TextClipboard, cut: bool, tab_unchanged: &impl Fn() -> bool,
    ) -> Result<(), ClipboardError> {
        let source = self.clip_source().ok_or(ClipboardError::UnsupportedFormat)?;
        let version = self.version;
        if cut {
            self.editor.check_document_edit_policy(version).map_err(|_| ClipboardError::UnsupportedTarget)?;
        }
        let piece = self.editor.clip_read(version, ClipRead::Piece(&source)).map_err(|_| ClipboardError::UnsupportedFormat)?;
        let drawing = matches!(source, ClipSource::Objects(_)).then(|| self.object_drawing()).flatten().filter(|_| piece.picture.is_none());
        if !tab_unchanged() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        clipboard.write_piece(&piece, matches!(source, ClipSource::Cells { .. }), drawing.as_deref())?;
        if !cut {
            return Ok(());
        }
        if self.version != version || self.clip_source().as_ref() != Some(&source) || !tab_unchanged() {
            return Err(ClipboardError::UnsupportedTarget);
        }
        self.delete_source(&source).map_err(|_| ClipboardError::UnsupportedTarget)
    }

    /// The chosen objects as the page draws them, for programs that take only a picture.
    fn object_drawing(&self) -> Option<Vec<u8>> {
        const DPI: u32 = 192;
        let page = self.page()?;
        let chosen = self.clip_owners();
        let bounds = self.box_page_objects().into_iter().filter(|(owner, _)| chosen.contains(owner)).map(|(_, bounds)| bounds)
            .reduce(object_box::union)?;
        let pdf = self.editor.pdf_bytes(self.version, page.index..page.index + 1).ok()?;
        // The PDF renderer wants a thread of its own.
        std::thread::spawn(move || {
            let mut png = None;
            let scale = f64::from(DPI) / 96.0;
            let _ = crate::print_raster::render_pages(&pdf, 0..1, DPI, |page| {
                let edge = |at: f64, most: u32| (at * scale).clamp(0.0, f64::from(most)) as usize;
                let (left, right) = (edge(bounds.x - 1.0, page.width), edge(bounds.x + bounds.width + 1.0, page.width));
                let (top, bottom) = (edge(bounds.y - 1.0, page.height), edge(bounds.y + bounds.height + 1.0, page.height));
                if right > left && bottom > top {
                    let rgb: Vec<u8> = page.bgrx.chunks_exact(page.stride).skip(top).take(bottom - top)
                        .flat_map(|row| row[left * 4..right * 4].chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]])).collect();
                    png = Some(crate::chart_image::encode_png((right - left) as u32, (bottom - top) as u32, &rgb));
                }
                std::ops::ControlFlow::Break(())
            });
            png
        }).join().ok()?
    }

    /// Takes `source` out as one edit.
    pub(super) fn delete_source(&mut self, source: &ClipSource) -> Result<(), DocumentError> {
        self.clip_edit(ClipEdit::Delete(source))
    }

    /// 지우기 of what the older commands do not take: chosen objects, and blocks with objects in
    /// them or over sections. Returns whether there was such a selection.
    pub(crate) fn delete_chosen(&mut self) -> bool {
        let Some(source) = self.clip_source() else { return false };
        let plain = match &source {
            ClipSource::Objects(_) | ClipSource::Cells { .. } => false,
            ClipSource::Page(_) => true,
            ClipSource::Text { start, end } => {
                // Inside one paragraph the older commands know its fields and notes.
                (start.anchor == end.anchor && start.path == end.path)
                    || (start.path.is_empty() && !self.has_read_only_body_span() && start.body().zip(end.body()).is_some_and(|(start, end)| {
                        self.editor.body_span_plain_text(self.version, start, end).is_ok()
                    }))
            }
        };
        if plain {
            return false;
        }
        if self.delete_source(&source).is_err() {
            self.show_notice("선택한 내용을 지우지 못했습니다. 원문은 유지됩니다.");
        }
        true
    }

    /// Pastes a piece, a document or HTML at the caret or over the selection.
    pub(super) fn paste_content(&mut self, content: ClipContent<'_>, cells: bool) -> Result<(), ClipboardError> {
        let place = self.clip_place(cells).ok_or(ClipboardError::UnsupportedTarget)?;
        self.clip_edit(ClipEdit::Paste { content, place: &place }).map_err(|error| match error {
            DocumentError::Unsupported => ClipboardError::UnsupportedFormat,
            _ => ClipboardError::UnsupportedTarget,
        })
    }

    pub(super) fn paste_text_anywhere(&mut self, text: &str) -> Result<(), ClipboardError> {
        if text.is_empty() {
            return Ok(());
        }
        // Programs end a copied row of cells with a line break that is no line of its own.
        let text = text.strip_suffix("\r\n").or_else(|| text.strip_suffix('\n')).filter(|text| text.contains('\t')).unwrap_or(text);
        self.paste_content(ClipContent::Html(&text_markup(text)), false)
    }

    pub(super) fn paste_picture_anywhere(&mut self, picture: &[u8]) -> Result<(), ClipboardError> {
        let picture = crate::clipboard::as_png(picture).ok_or(ClipboardError::InvalidText)?;
        let (width, height) = jueony_editor_native::Jueony::inline_picture_pixels(&picture).map_err(|_| ClipboardError::UnsupportedFormat)?;
        self.paste_content(ClipContent::Html(&picture_markup(&picture, width, height)), false)
    }

    // ───────────── 쪽 ─────────────

    /// 쪽 복사하기: the shown page with its tables, pictures and notes.
    pub(crate) fn copy_page(&mut self) -> Result<(), DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        let piece = self.editor.clip_read(self.version, ClipRead::Piece(&ClipSource::Page(page)))?;
        COPIED_PAGE.with_borrow_mut(|copied| *copied = Some(piece.document));
        Ok(())
    }

    pub(crate) fn has_copied_page() -> bool {
        COPIED_PAGE.with_borrow(Option::is_some)
    }

    /// 쪽 붙이기: the copied page goes in after the shown one.
    pub(crate) fn paste_page(&mut self) -> Result<(), DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        let document = COPIED_PAGE.with_borrow(Clone::clone).ok_or(DocumentError::InvalidRange)?;
        self.clip_edit(ClipEdit::Paste { content: ClipContent::Piece(&document), place: &ClipPlace::Page(page) })
    }

    /// 쪽 지우기: the shown page, the first, the last and the only one too.
    pub(crate) fn delete_page(&mut self) -> Result<(), DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidRange)?.index;
        self.clip_edit(ClipEdit::Delete(&ClipSource::Page(page)))
    }

    // ───────────── 모양 복사 ─────────────

    /// The place 모양 복사 takes its shapes from: the caret, or where the block starts.
    fn shape_source(&self) -> Option<ClipSpot> {
        match self.clip_place(false)? {
            ClipPlace::Text { start, .. } => Some(start),
            ClipPlace::Cells { .. } | ClipPlace::Page(_) => None,
        }
    }

    /// Whether the caret is in a table cell, whose 셀 모양 can be copied.
    pub(crate) fn copies_cell_shapes(&self) -> bool {
        self.shape_source().is_some_and(|spot| !spot.path.is_empty())
    }

    pub(crate) fn copy_shapes(&mut self, parts: ShapeCopyParts) -> Result<(), DocumentError> {
        let at = self.shape_source().ok_or(DocumentError::InvalidRange)?;
        let cell = !at.path.is_empty();
        let ClipPiece { document, .. } = self.editor.clip_read(self.version, ClipRead::Shapes { at: &at, cell })?;
        COPIED_SHAPES.with_borrow_mut(|copied| *copied = Some((document, parts)));
        Ok(())
    }

    /// Whether Alt+C puts copied shapes on the selection: there is a block, and shapes to put.
    pub(crate) fn can_paste_shapes(&self) -> bool {
        COPIED_SHAPES.with_borrow(Option::is_some)
            && matches!(self.clip_source(), Some(ClipSource::Text { .. } | ClipSource::Cells { .. }))
    }

    /// 모양 붙이기 on the block, which stays chosen.
    pub(crate) fn paste_shapes(&mut self) -> Result<(), DocumentError> {
        let target = self.clip_source().ok_or(DocumentError::InvalidRange)?;
        let (sample, parts) = COPIED_SHAPES.with_borrow(Clone::clone).ok_or(DocumentError::InvalidRange)?;
        self.editor.check_document_edit_policy(self.version)?;
        let (version, _) = self.editor.clip_edit(self.version, ClipEdit::Shapes { sample: &sample, parts, target: &target })?;
        let (anchor, caret) = (self.selection.anchor(), self.caret);
        let view = self.cell_view_location().filter(|_| self.cell_view.is_some());
        let cell_anchor = self.cell_span_anchor();
        let cell = self.cell_focus;
        self.publish_clip(version, None);
        self.restore_block(anchor, caret, view, cell, cell_anchor);
        Ok(())
    }

    /// Chooses the same block again after its shapes changed.
    fn restore_block(
        &mut self, anchor: Option<TextPosition>, caret: TextPosition, view: Option<(CellTablePath, CellViewLocation)>,
        cell: Option<CellFocus>, cell_anchor: Option<CellTextPosition>,
    ) {
        if let Some((path, location)) = view {
            let _ = self.set_cell_view(path, location);
        } else if let Some(cell) = cell {
            match cell_anchor {
                Some(anchor) => { let _ = self.set_cell_span(cell.caret, anchor); },
                None => { let _ = self.set_cell_selection(cell.caret, cell.anchor.unwrap_or(cell.caret.byte)); },
            }
        } else {
            self.restore_body_block(anchor, caret);
        }
    }

    pub(super) fn restore_body_block(&mut self, anchor: Option<TextPosition>, caret: TextPosition) {
        let Some(anchor) = anchor else { return };
        if anchor.paragraph.section == caret.paragraph.section {
            let _ = self.set_body_selection(caret, anchor, true);
        } else {
            self.select_read_only_body_span(caret, anchor);
        }
    }

    // ───────────── 모두 선택 ─────────────

    /// 모두 선택: the whole body from its first paragraph to its last, whatever stands in them. In
    /// a table cell it is the cell's whole text, as in Hangul.
    pub(crate) fn select_everything(&mut self) -> bool {
        if let Some(cell) = self.cell_focus {
            let last = (0..).take_while(|index| {
                self.editor.cell_paragraph(self.version, CellParagraph { paragraph: *index, ..cell.caret.paragraph }).is_ok()
            }).last().unwrap_or(0);
            let end = CellParagraph { paragraph: last, ..cell.caret.paragraph };
            let Ok(byte) = self.editor.cell_paragraph(self.version, end).map(str::len) else { return false };
            let start = CellTextPosition { paragraph: CellParagraph { paragraph: 0, ..end }, byte: 0 };
            return self.set_cell_span(CellTextPosition { paragraph: end, byte }, start).is_some();
        }
        let Some((start, end)) = self.whole_body() else { return false };
        if start == end {
            return self.select_page_objects();
        }
        self.clear_box_selection();
        self.ole_focus = None;
        if start.paragraph.section != end.paragraph.section {
            self.select_read_only_body_span(end, start);
            return self.current_read_only_body_span().is_some();
        }
        if self.set_body_selection(end, start, true).is_none() {
            return false;
        }
        self.block_selection = None;
        true
    }

    /// The body's first and last places.
    pub(crate) fn whole_body(&self) -> Option<(TextPosition, TextPosition)> {
        let holds = |section, index| self.editor.paragraph(self.version, Paragraph { section, index }).is_ok();
        let section = (0..).take_while(|section| holds(*section, 0)).last()?;
        // Double up to a missing paragraph, then halve the gap.
        let mut missing = 1;
        while holds(section, missing) {
            missing *= 2;
        }
        let mut last = missing / 2;
        while missing - last > 1 {
            let middle = last + (missing - last) / 2;
            if holds(section, middle) { last = middle } else { missing = middle }
        }
        let end = Paragraph { section, index: last };
        let byte = self.editor.paragraph(self.version, end).ok()?.len();
        Some((TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }, TextPosition { paragraph: end, byte }))
    }

    /// A body of one paragraph without letters: its objects are all there is to choose.
    fn select_page_objects(&mut self) -> bool {
        let Some(page) = self.page() else { return false };
        let size = page.size;
        self.select_objects_in_box((size.x - 1e6, size.y - 1e6), (size.x + 1e6, size.y + 1e6), true) > 0
    }

    /// The objects on the shown page that a body block runs over, for their selection outlines.
    pub(crate) fn span_object_bounds(&self) -> Vec<PageRect> {
        if !self.has_body_span() {
            return Vec::new();
        }
        let Some(anchor) = self.selection.anchor() else { return Vec::new() };
        let (start, end) = if body_order(anchor) < body_order(self.caret) { (anchor, self.caret) } else { (self.caret, anchor) };
        let (first, last) = ((start.paragraph.section, start.paragraph.index), (end.paragraph.section, end.paragraph.index));
        self.box_page_objects().into_iter()
            .filter(|(owner, _)| !owner.is_inner() && (first..=last).contains(&(owner.anchor.section, owner.anchor.index)))
            .map(|(_, bounds)| bounds).collect()
    }
}
