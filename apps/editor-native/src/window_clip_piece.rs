//! The window's side of the clipboard: 셀 붙이기's question, 골라 붙이기, whole pages and 모양 복사.

use super::*;
use crate::clipboard::{self, ClipboardError, Offer, PasteInput};
use crate::preview::clip_piece::{CellPaste, set_cell_paste};

impl WindowState {
    /// Asks how copied cells go into the cells at the caret. False when the paste was given up.
    fn settle_cell_paste(&self, hwnd: HWND, copied_cells: impl FnOnce() -> bool) -> bool {
        set_cell_paste(CellPaste::Overwrite);
        if cfg!(test) || !self.preview.try_borrow().is_ok_and(|preview| preview.pastes_on_cells()) || !copied_cells() {
            return true;
        }
        self.file_prompt.set(true);
        let mode = crate::paste_special_dialog::choose_cells(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(mode) = mode {
            set_cell_paste(mode);
        }
        mode.is_some()
    }

    /// Before 붙이기: whether it goes on.
    pub(super) fn paste_may_go_on(&self, hwnd: HWND) -> bool {
        self.settle_cell_paste(hwnd, || {
            let first = clipboard::offers(hwnd).first().copied();
            first.filter(|offer| matches!(offer, Offer::Piece | Offer::Html)).and_then(|offer| clipboard::read_offer(hwnd, offer).ok())
                .is_some_and(|input| input.is_cells())
        })
    }

    /// 골라 붙이기 (Ctrl+Alt+V): the forms on the clipboard to choose from.
    pub(super) fn open_paste_special(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let offers = clipboard::offers(hwnd);
        if offers.is_empty() {
            return;
        }
        if !self.active_document_allows_cell_edit() || !self.preview.try_borrow().is_ok_and(|preview| preview.can_paste_piece()) {
            return self.set_notice(hwnd, "현재 문서의 이 자리에는 붙일 수 없습니다.");
        }
        let tab = self.active_document_tab();
        self.file_prompt.set(true);
        let chosen = crate::paste_special_dialog::choose_form(hwnd, offers);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(offer) = chosen else { return };
        if offer == Offer::Object {
            return self.embed_copied_object(hwnd);
        }
        let input = clipboard::read_offer(hwnd, offer);
        if !self.settle_cell_paste(hwnd, || input.as_ref().is_ok_and(PasteInput::is_cells)) {
            return;
        }
        self.run_edit_key(hwnd, |preview| {
            let pasted = input.and_then(|input| {
                if self.active_document_tab() != tab {
                    return Err(ClipboardError::UnsupportedTarget);
                }
                preview.paste_input(input, &|| self.active_document_tab() == tab)
            });
            if let Err(error) = pasted {
                preview.show_clipboard_error(error);
            }
        });
    }

    /// 쪽 복사하기.
    pub(super) fn copy_page(&self, hwnd: HWND) {
        let copied = self.preview.borrow_mut().copy_page();
        self.set_notice(hwnd, match copied {
            Ok(()) => "현재 쪽을 복사했습니다. 쪽 붙이기를 하면 그때의 쪽 뒤에 붙습니다.",
            Err(_) => "현재 쪽을 복사하지 못했습니다.",
        });
    }

    /// 쪽 붙이기: after the shown page.
    pub(super) fn paste_page(&self, hwnd: HWND) {
        if !Preview::has_copied_page() {
            return self.set_notice(hwnd, "먼저 쪽 복사하기로 쪽을 복사하세요.");
        }
        self.edit_page(hwnd, Preview::paste_page, "복사한 쪽을 붙이지 못했습니다. 원문은 유지됩니다.");
    }

    /// 쪽 지우기.
    pub(super) fn delete_page(&self, hwnd: HWND) {
        self.edit_page(hwnd, Preview::delete_page, "현재 쪽을 지우지 못했습니다. 원문은 유지됩니다.");
    }

    fn edit_page(&self, hwnd: HWND, edit: fn(&mut Preview) -> std::result::Result<(), DocumentError>, failure: &str) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "현재 문서의 쪽은 고칠 수 없습니다.");
        }
        let edited = edit(&mut self.preview.borrow_mut());
        if edited.is_err() {
            return self.set_notice(hwnd, failure);
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
    }

    /// 모양 복사 (Alt+C): with a block, puts the copied shapes on it; without one, asks which
    /// shapes of the caret's place to copy. False leaves it to the older command.
    pub(super) fn copy_or_paste_shapes(&self, hwnd: HWND) -> bool {
        let Ok((paste, cell)) = self.preview.try_borrow().map(|preview| (preview.can_paste_shapes(), preview.copies_cell_shapes())) else {
            return true;
        };
        if paste {
            self.run_edit_key(hwnd, |preview| {
                if preview.paste_shapes().is_err() {
                    preview.show_notice("블록에 모양을 붙이지 못했습니다. 원문은 유지됩니다.");
                }
            });
            return true;
        }
        if self.preview.try_borrow().is_ok_and(|preview| preview.clip_source().is_some()) {
            self.set_notice(hwnd, "먼저 블록 없이 Alt+C로 모양을 복사하세요.");
            return true;
        }
        self.file_prompt.set(true);
        let parts = crate::format_copy_dialog::choose(hwnd, cell);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(parts) = parts else { return true };
        self.run_edit_key(hwnd, |preview| {
            // 칸 단위 블록 keeps its own copy of the body's shapes.
            let _ = preview.capture_format_copy_parts(parts.characters || parts.character_style, parts.paragraphs || parts.paragraph_style);
            let notice = match preview.copy_shapes(parts) {
                Ok(()) => "모양을 복사했습니다. 블록을 정하고 Alt+C를 누르면 그 모양이 붙습니다.",
                Err(_) => "이 자리의 모양을 복사하지 못했습니다.",
            };
            preview.show_notice(notice);
        });
        true
    }
}
