//! The pages painted beside the one being edited: the other cells of 쪽 배열 and the panes of
//! 편집 화면 나누기 that do not hold the caret. Each is painted as the edited page is, without a
//! caret or a selection, before it.

use std::rc::Rc;

use jueony_editor_native::{DocumentPage, TableAddress};

use super::*;

/// A page with the marks the editing view draws on it.
pub(crate) struct TilePage {
    /// Always there once the tile is made.
    pub(crate) document: Option<DocumentPage>,
    pub(crate) sheet: Sheet,
    pub(crate) body_margins: Option<[f32; 4]>,
    pub(crate) body_gutter: (f32, u8),
    pub(crate) paragraph_marks: Vec<[f32; 3]>,
    pub(crate) quick_marks: Vec<([f32; 3], char)>,
    pub(crate) field_guides: Vec<crate::memo_boxes::FieldGuide>,
    pub(crate) memos: crate::memo_boxes::AnnotationMarks,
    pub(crate) form_marks: Vec<([f32; 4], u8, String, bool)>,
    pub(crate) control_marks: Vec<([f32; 3], String)>,
    pub(crate) change_marks: crate::preview::ChangeMarks,
    pub(crate) cell_edges: Vec<(TableAddress, u16, u16, [bool; 4])>,
    pub(crate) table_colors: Vec<(TableAddress, [u8; 3])>,
    pub(crate) table_lines: super::TableLines,
}

/// One page to paint and where its pane is, in client pixels.
pub(crate) struct PageTile {
    pub(crate) page: Rc<TilePage>,
    pub(crate) view: View,
    /// The paper the pane's cells are laid out for; a page of another size is centred in its cell.
    pub(crate) cell_sheet: Sheet,
    pub(crate) left: i32,
    pub(crate) width: u32,
    pub(crate) top: u32,
    /// The pane's bottom plus the height of the bars under the document.
    pub(crate) height: u32,
}

/// Everything painted beside the edited page.
#[derive(Default)]
pub(crate) struct TileSet {
    pub(crate) tiles: Vec<PageTile>,
    /// The edited pane's height, as [`PageTile::height`], while the view is split.
    pub(crate) pane_height: Option<u32>,
    /// The bars between panes, in client pixels (left, top, right, bottom).
    pub(crate) dividers: Vec<[i32; 4]>,
}

/// What one paint pass does besides the frame.
#[derive(Clone, Default)]
pub(super) struct Pass {
    pub(super) height: Option<u32>,
    pub(super) own_sheet: Option<Sheet>,
    pub(super) dividers: Vec<[i32; 4]>,
}

/// Puts a page of its own size in the middle of the cell laid out for another.
pub(super) fn centre_in_cell(page: &mut Page, own: Sheet) {
    let (width, height) = (own.width * page.zoom, own.height * page.zoom);
    page.left += (page.right - page.left - width) / 2.0;
    page.top += (page.bottom - page.top - height) / 2.0;
    page.right = page.left + width;
    page.bottom = page.top + height;
}

impl Surface {
    /// Paints the tiles; the edited page follows as the last of `passes` passes.
    pub(super) fn paint_tiles(
        &mut self, formats: &mut TextFormats, status_format: &IDWriteTextFormat, set: &TileSet, passes: usize,
    ) -> Result<()> {
        let colours = TABLE_COLORS.with(|cell| cell.borrow().clone());
        let lines = super::TABLE_LINES.with(|cell| cell.borrow().clone());
        let mut result = Ok(());
        for (index, tile) in set.tiles.iter().enumerate() {
            let page = &*tile.page;
            let Some(document) = &page.document else { continue };
            let number = document.index;
            crate::page_arrangement::set_current_page(number);
            self.body_margins = page.body_margins;
            self.body_gutter = page.body_gutter;
            self.paragraph_marks.clone_from(&page.paragraph_marks);
            self.quick_marks.clone_from(&page.quick_marks);
            self.field_guides.clone_from(&page.field_guides);
            self.memos.clone_from(&page.memos);
            self.form_marks.clone_from(&page.form_marks);
            self.control_marks.clone_from(&page.control_marks);
            self.change_marks.clone_from(&page.change_marks);
            self.cell_edges.clone_from(&page.cell_edges);
            set_table_line_colors(page.table_colors.clone());
            super::set_table_cell_lines(page.table_lines.clone());
            self.pass = Pass { height: Some(tile.height), own_sheet: Some(page.sheet), dividers: Vec::new() };
            let frame = Frame {
                view: tile.view, sheet: tile.cell_sheet, document_page: Some(document), notice: None, focused: false,
                caret: None, anchor: None, preedit: None, search: &[], cell_block: &[], selected_picture_pair: None,
                selected_direct_objects: None, selected_equation: None, selected_rectangle_pair: [None; 2],
                selected_rectangle_triple: [None; 3], selected_rectangle_set: &[], selected_object_bounds: &[],
                selected_rectangle: None, selected_text_box: None, text_box_caret: None, text_box_caret_painted: None,
                painted_object_owners: None,
            };
            // Each page keeps its own decoded pictures, so painting several does not decode them again.
            let kept = self.tile_pictures.iter().position(|(kept, _, _)| *kept == number)
                .map(|place| self.tile_pictures.swap_remove(place));
            let (_, mut pictures, mut background) = kept.unwrap_or_else(|| (number, PictureCache::default(), PictureCache::default()));
            std::mem::swap(&mut self.pictures, &mut pictures);
            std::mem::swap(&mut self.page_background, &mut background);
            result = self.paint(
                formats, status_format, &frame, &mut story_backdrop::StoryBackdropPaint::default(), tile.top, tile.left, tile.width, None, (index, passes),
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                None,
            ).map(drop);
            std::mem::swap(&mut self.pictures, &mut pictures);
            std::mem::swap(&mut self.page_background, &mut background);
            self.tile_pictures.push((number, pictures, background));
            if result.is_err() {
                break;
            }
        }
        self.tile_pictures.retain(|(kept, _, _)| set.tiles.iter().any(|tile| tile.page.document.as_ref().is_some_and(|page| page.index == *kept)));
        set_table_line_colors(colours);
        super::set_table_cell_lines(lines);
        result
    }
}
