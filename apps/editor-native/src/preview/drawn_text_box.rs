//! 글상자 (Ctrl+N,B) as Hangul 2024 draws it: a box dragged on the page becomes a 가로 글상자
//! of that size, placed where it was drawn.

use super::Preview;
use jueony_editor_native::{DocumentError, EditReceipt, PageLength, PageRect, TextPosition};
use std::cell::Cell;

/// A click without a drag: a box 60 mm wide and 20 mm high, as the menu's 글상자 makes (1/7200 inch).
pub(crate) const CLICK_SIZE: (u32, u32) = (17008, 5669);
/// The engine's smallest shape side, 1 mm (1/7200 inch).
const MIN_SIDE: u32 = 283;

thread_local! {
    /// The box being dragged, in page DIPs, for the renderer's selection outline.
    static DRAWING: Cell<Option<PageRect>> = const { Cell::new(None) };
}

/// Page DIPs (1/96 inch) to 1/7200 inch.
fn unit(dips: f64) -> u32 {
    (dips.max(0.0) * 75.0).round() as u32
}

/// The rectangle between two page points.
pub(crate) fn drag_rect(from: (f64, f64), to: (f64, f64)) -> PageRect {
    let (left, top) = (from.0.min(to.0), from.1.min(to.1));
    PageRect { x: left, y: top, width: (from.0 - to.0).abs(), height: (from.1 - to.1).abs() }
}

/// The size and paper offset (1/7200 inch) of a box dragged from `from` to `to` in page DIPs.
/// A drag under 1 mm both ways is a click, which takes the click size there; a thin drag keeps
/// at least 1 mm on its short side.
pub(crate) fn drawn_box(from: (f64, f64), to: (f64, f64)) -> ((u32, u32), (u32, u32)) {
    let rect = drag_rect(from, to);
    let (width, height) = (unit(rect.width), unit(rect.height));
    let size = if width < MIN_SIDE && height < MIN_SIDE { CLICK_SIZE } else { (width.max(MIN_SIDE), height.max(MIN_SIDE)) };
    (size, (unit(rect.x), unit(rect.y)))
}

/// Shows (or with None hides) the outline of the box being dragged.
pub(crate) fn set_drawing_outline(rect: Option<PageRect>) {
    DRAWING.set(rect);
}

/// The outline of the box being dragged, if any.
pub(crate) fn drawing_outline() -> Option<PageRect> {
    DRAWING.get()
}

impl Preview {
    /// Puts in the 가로 글상자 dragged from `from` to `to` on the shown page, anchored to the body
    /// paragraph where the drag began (or the caret's when the drag began off the text), and
    /// selects it.
    pub(crate) fn insert_drawn_text_box(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<(), DocumentError> {
        if let Some(hit) = self.body_hit(from.0, from.1) {
            let anchor = TextPosition { paragraph: hit.paragraph, byte: 0 };
            self.set_pointer_selection(anchor, anchor).ok_or(DocumentError::InvalidRange)?;
        }
        let (version, at) = self.body_insertion()?;
        let ((width, height), (x, y)) = drawn_box(from, to);
        let updated = self.editor.insert_shape(
            version, at, 0, (PageLength(width), PageLength(height)), (PageLength(x), PageLength(y)), "",
        )?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: at }));
        // The new box is the last text box of its paragraph on this page.
        let chosen = self.page().and_then(|page| {
            page.text_boxes.iter().filter(|item| item.owner.anchor == at.paragraph)
                .max_by_key(|item| item.owner.control).map(|item| (page.index, item.owner))
        });
        if let Some((page, owner)) = chosen {
            self.clear_pointer_object_focus();
            self.text_box_focus = Some((self.version, page, owner));
        }
        self.show_notice("글상자를 넣었습니다. 두 번 누르거나 F2를 누르면 내용을 입력합니다.");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_box_keeps_its_size_and_place_in_either_direction() {
        // 96 DIPs are one inch, 7200 units.
        assert_eq!(drawn_box((10.0, 20.0), (106.0, 68.0)), ((7200, 3600), (750, 1500)));
        assert_eq!(drawn_box((106.0, 68.0), (10.0, 20.0)), ((7200, 3600), (750, 1500)));
        assert_eq!(drawn_box((106.0, 20.0), (10.0, 68.0)), ((7200, 3600), (750, 1500)));
    }

    #[test]
    fn a_click_takes_the_menu_size_and_a_thin_drag_keeps_one_millimetre() {
        assert_eq!(drawn_box((40.0, 40.0), (41.0, 42.0)), (CLICK_SIZE, (3000, 3000)));
        assert_eq!(drawn_box((40.0, 40.0), (140.0, 40.0)), ((7500, MIN_SIDE), (3000, 3000)));
        assert_eq!(drawn_box((-5.0, 40.0), (20.0, 80.0)).1, (0, 3000));
    }

    /// The shown page's one text box, with its empty-story caret checked against the box.
    fn empty_box(preview: &Preview) -> jueony_editor_native::PageTextBox {
        let page = preview.page().expect("a shown page");
        let [item] = page.text_boxes.as_slice() else { panic!("one text box: {:?}", page.text_boxes) };
        let story = item.story_runs.expect("an empty story is proven");
        assert_eq!((story.count, story.utf16_len), (0, 0), "{item:?}");
        let caret = item.empty_caret.expect("the caret of the empty box");
        let bounds = item.bounds;
        // Hangul's caret stands inside the box at the start of its first line.
        assert!(caret.x >= bounds.x && caret.x < bounds.x + bounds.width / 2.0, "{caret:?} in {bounds:?}");
        assert!(caret.y >= bounds.y && caret.y < bounds.y + bounds.height / 2.0, "{caret:?} in {bounds:?}");
        assert!(caret.height > 6.0 && caret.height < 30.0 && caret.width == 0.0, "{caret:?}");
        assert!(crate::render::rectangle_story_caret_run(page, story, 0).is_some());
        assert!(crate::render::rectangle_story_caret_run(page, story, 1).is_none());
        *item
    }

    fn box_text(preview: &Preview, owner: jueony_editor_native::BodyObjectAddress) -> String {
        preview.editor.body_object_text(preview.version, owner, jueony_editor_native::BodyObjectStory::TextBox, 0)
            .unwrap().to_owned()
    }

    #[test]
    fn a_drawn_box_takes_typing_at_once_as_in_hangul() {
        let mut preview = Preview::new().unwrap();
        preview.insert_drawn_text_box((120.0, 160.0), (320.0, 240.0)).unwrap();
        let owner = preview.visible_selected_text_box().expect("the new box is chosen");
        let drawn = empty_box(&preview);
        assert_eq!(drawn.owner, owner);
        assert!(drawn.restorable_selection);

        // A letter goes in at the caret; the box then proves its one run as before.
        assert!(preview.insert_at_selected_text_box_caret(owner, 0, 'a').unwrap());
        assert_eq!(box_text(&preview, owner), "a");
        let typed = preview.page().unwrap().text_boxes[0];
        assert_eq!(typed.empty_caret, None);
        assert_eq!(typed.story_runs.map(|runs| runs.utf16_len), Some(1));
        assert_eq!(preview.text_box_caret_acp_for(owner), Some(1));

        // Undo brings the empty box back with its caret.
        let applied = preview.document_version();
        assert!(preview.undo_text_box_edit_at_caret(applied, owner, 0).unwrap().is_some());
        assert_eq!(box_text(&preview, owner), "");
        assert_eq!(preview.visible_selected_text_box(), Some(owner));
        empty_box(&preview);

        // A Hangul syllable, then Backspace empties the box again; one more Backspace does nothing.
        assert!(preview.insert_at_selected_text_box_caret(owner, 0, '한').unwrap());
        assert_eq!(box_text(&preview, owner), "한");
        assert!(preview.delete_at_selected_text_box_caret(owner, 1, true).unwrap());
        assert_eq!(box_text(&preview, owner), "");
        empty_box(&preview);
        assert!(!preview.delete_at_selected_text_box_caret(owner, 0, true).unwrap());
    }

    #[test]
    fn an_empty_box_chosen_with_a_click_takes_typing() {
        let mut preview = Preview::new().unwrap();
        preview.insert_drawn_text_box((120.0, 160.0), (320.0, 240.0)).unwrap();
        let drawn = empty_box(&preview);
        preview.clear_pointer_object_focus();
        preview.text_box_focus = None;
        assert_eq!(preview.visible_selected_text_box(), None);
        let bounds = drawn.bounds;
        let _ = preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
        assert_eq!(preview.visible_selected_text_box(), Some(drawn.owner));
        assert!(preview.insert_at_selected_text_box_caret(drawn.owner, 0, '7').unwrap());
        assert_eq!(box_text(&preview, drawn.owner), "7");
    }

    #[test]
    fn the_drag_outline_is_shown_until_hidden() {
        set_drawing_outline(Some(drag_rect((30.0, 50.0), (10.0, 20.0))));
        assert_eq!(drawing_outline(), Some(PageRect { x: 10.0, y: 20.0, width: 20.0, height: 30.0 }));
        set_drawing_outline(None);
        assert_eq!(drawing_outline(), None);
    }
}
