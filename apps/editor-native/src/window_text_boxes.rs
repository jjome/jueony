//! The text of a 글상자 edited in its place on the page (Hangul 2024: 두 번 누르기, Enter or F2 on the
//! box, or right after drawing one, puts the caret in it). The box's text opens on a screen of its
//! own over the page, as a 머리말's does (`window_story_screens`), with every body command there:
//! paragraphs, blocks, 글자·문단 모양, tables and pictures. Boxes in cells and groups, turned,
//! vertical and linked ones open the same way. Shift+Esc, Esc with nothing chosen or a click
//! beside the box goes back to the document; what was typed is one undo step there, and undo goes
//! back into the box.

use super::*;
use jueony_editor_native::{CommentParagraph, EditedStory, HiddenCommentAddress, TextBoxPlace};

pub(super) const BOX_NOTICE: &str = "글상자를 편집합니다. 글상자 밖을 누르거나 Shift+Esc를 누르면 문서로 돌아갑니다.";

impl WindowState {
    /// The text box whose screen is shown.
    pub(super) fn edited_text_box(&self) -> Option<TextBoxPlace> {
        match self.shown_screen_target()?.paragraph {
            CommentParagraph::Whole(EditedStory::TextBox(place)) => Some(place),
            _ => None,
        }
    }

    /// Opens the text box at `place` for editing, the caret where `at` (a point of the page as it
    /// is seen) falls, or at its start. False when it cannot be edited.
    pub(super) fn open_text_box_screen(&self, hwnd: HWND, place: TextBoxPlace, at: Option<(f64, f64)>) -> bool {
        if !self.active_document_allows_cell_edit() {
            return false;
        }
        let Ok(mut screen) = self.preview.borrow().new_story_screen(EditedStory::TextBox(place)) else { return false };
        if let Some((x, y)) = at {
            let (x, y) = screen.unturned_point((x, y));
            let _ = screen.begin_text_drag(x, y);
        }
        let area = screen.story_backdrop().map(|backdrop| backdrop.area);
        self.clear_rectangle_caret();
        self.clear_group_text_highlight();
        self.cancel_text_drag(hwnd);
        if !self.show_story_screen(hwnd, screen, HiddenCommentAddress::of_story(EditedStory::TextBox(place))) {
            return false;
        }
        if let (None, Some([left, top, ..])) = (at, area)
            && let Some((width, height)) = self.document_viewport(hwnd)
        {
            let mut view = self.view.get();
            view.reveal_page_point(left, top, width, height, self.preview.borrow().sheet());
            self.view.set(view);
            self.refresh_file_view(hwnd);
        }
        true
    }

    /// The chosen text box, or the one clicked in a group, opens for editing.
    pub(super) fn open_chosen_text_box(&self, hwnd: HWND) -> bool {
        let clicked = self.group_text_highlight.borrow().as_ref().map(|selected| selected.point);
        let place = {
            let Ok(preview) = self.preview.try_borrow() else { return false };
            match clicked {
                Some((x, y)) => preview.text_box_place_at(x, y),
                None => preview.chosen_text_box_place(),
            }
        };
        place.is_some_and(|place| self.open_text_box_screen(hwnd, place, clicked))
    }

    /// 두 번 누르기 on a text box anywhere on the page, also in a group: the caret goes where the
    /// pointer is.
    pub(super) fn double_click_text_box(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some((x, y)) = self.page_point(hwnd, lparam) else { return false };
        let found = self.preview.try_borrow().ok().and_then(|preview| preview.text_box_place_at(x, y));
        let Some(place) = found else { return false };
        self.cancel_object_mouse(hwnd);
        self.open_text_box_screen(hwnd, place, Some((x, y)))
    }

    /// A click beside the text box being edited closes it; the click then goes to the document
    /// under it. Always false, so that the click goes on.
    pub(super) fn leave_text_box_on_click(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        if self.edited_text_box().is_none() || self.file_prompt.get() {
            return false;
        }
        let Some(at) = self.seen_page_point(hwnd, lparam) else { return false };
        let view = self.view.get();
        if self.preview.try_borrow().is_ok_and(|preview| preview.outside_edited_box(at)) && self.close_hidden_comment_screen(hwnd)
            && let Ok(mut preview) = self.preview.try_borrow_mut()
        {
            self.view.set(view);
            // The click decides what is chosen now.
            preview.clear_box_selection();
        }
        false
    }

    /// Esc in a text box with no block chosen and nothing being written goes back to the document,
    /// the box chosen.
    pub(super) fn leave_text_box_by_key(&self, hwnd: HWND) -> bool {
        self.edited_text_box().is_some() && !self.tsf_is_composing() && self.close_hidden_comment_screen(hwnd)
    }
}
