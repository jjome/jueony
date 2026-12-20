//! Memos typed in their boxes beside the page, 메모 내용 보기 and the 주석 commands. 양식 개체 are
//! in `window_forms.rs`; its edit boxes are typed in here too.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, RECT};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, HFONT, LOGFONTW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetParent, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, HMENU, PostMessageW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetWindowPos, SetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WS_BORDER, WS_CHILD, WS_VISIBLE,
};
use windows::core::PCWSTR;

use super::*;
use crate::memo_boxes::{self, WindowBox};
use crate::preview::annotations as marks;
use jueony_editor_native::annotations::{ControlPlace, MemoView, NoteView};

const EDIT_ID: usize = 0xE2F0;
/// Posted to the window when the typed box loses the focus.
const EDIT_DONE: usize = 0xE2F1;
const EN_KILLFOCUS: usize = 0x0200;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Typed {
    Memo(u32),
    Form(ControlPlace),
}

struct BoxEditor {
    edit: HWND,
    font: HFONT,
    typed: Typed,
    original: String,
}

thread_local! {
    static EDITOR: RefCell<Option<BoxEditor>> = const { RefCell::new(None) };
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn ui_font(height: i32) -> HFONT {
    let mut face = LOGFONTW { lfHeight: -height.max(6), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    unsafe { CreateFontIndirectW(&face) }
}

/// The mouse parameter as window DIPs.
pub(super) fn window_point(hwnd: HWND, parameter: LPARAM) -> (f32, f32) {
    let scale = 96.0 / dpi(hwnd) as f32;
    (f32::from(parameter.0 as i16) * scale, f32::from((parameter.0 >> 16) as i16) * scale)
}

pub(super) fn pixels(hwnd: HWND, bounds: WindowBox) -> RECT {
    let scale = dpi(hwnd) as f32 / 96.0;
    let [left, top, right, bottom] = bounds.map(|edge| (edge * scale).round() as i32);
    RECT { left, top, right, bottom }
}

unsafe extern "system" fn edit_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM, id: usize, _data: usize) -> LRESULT {
    // Esc and Shift+Esc leave the box with what was typed, as Hangul's 닫기.
    if message == WM_KEYDOWN && word.0 == usize::from(VK_ESCAPE.0) {
        if let Ok(parent) = unsafe { GetParent(window) } {
            let _ = unsafe { SetFocus(Some(parent)) };
        }
        return LRESULT(0);
    }
    // Ctrl+S saves with what was typed so far.
    if message == WM_KEYDOWN && word.0 == usize::from(b'S') && pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL.0) {
        if let Ok(parent) = unsafe { GetParent(window) } {
            let _ = unsafe { SetFocus(Some(parent)) };
            let _ = unsafe { PostMessageW(Some(parent), WM_COMMAND, WPARAM(crate::document_menu::MenuCommand::Save as usize), LPARAM(0)) };
        }
        return LRESULT(0);
    }
    // Ctrl+L (다시 찾기) goes on from the box; leaving it takes what was typed first.
    if message == WM_KEYDOWN && word.0 == usize::from(b'L') && pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL.0)
        && !pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT.0)
    {
        if let Ok(parent) = unsafe { GetParent(window) } {
            let _ = unsafe { SetFocus(Some(parent)) };
            let _ = unsafe { PostMessageW(Some(parent), WM_COMMAND, WPARAM(crate::document_menu::MenuCommand::FindNext as usize), LPARAM(0)) };
        }
        return LRESULT(0);
    }
    // Its letter is not typed.
    if message == WM_CHAR && matches!(word.0, 0x0C | 0x13) {
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(window, Some(edit_proc), id) };
    }
    unsafe { DefSubclassProc(window, message, word, parameter) }
}

/// The text in a box, with the document's line ends.
fn box_text(edit: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let length = unsafe { GetWindowTextW(edit, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length]).replace("\r\n", "\n")
}

/// What closing the open box would change in `shown`, and the text in it; none when no box is open
/// or nothing was typed there. The box stays as it is.
pub(super) fn typed_box_edit(shown: &crate::preview::Preview) -> Option<(jueony_editor_native::annotations::AnnotationEdit, String)> {
    use jueony_editor_native::annotations::AnnotationEdit;
    EDITOR.with_borrow(|editor| {
        let editor = editor.as_ref()?;
        let text = box_text(editor.edit);
        if text == editor.original {
            return None;
        }
        let edit = match &editor.typed {
            Typed::Memo(field) => AnnotationEdit::SetMemo { place: shown.memo_of(*field)?.place, text: text.clone() },
            Typed::Form(place) => {
                let form = super::window_forms::typed_form(shown, place, &text)?;
                AnnotationEdit::SetForms(vec![(form.place, form.data)])
            }
        };
        Some((edit, text))
    })
}

impl WindowState {
    // ---- the box text is typed in ---------------------------------------------------------------

    pub(super) fn open_box_editor(&self, hwnd: HWND, typed: Typed, text: &str, bounds: WindowBox) {
        self.open_box_editor_at(hwnd, typed, text, bounds, None);
        let edit = EDITOR.with_borrow(|editor| editor.as_ref().map(|editor| editor.edit));
        if let Some(edit) = edit {
            let _ = unsafe { SetFocus(Some(edit)) };
        }
    }

    /// The same without taking the keys: `found`, UTF-16 units of the text with CR LF, is marked in it
    /// (the caret stands at the end without one).
    fn open_box_editor_at(&self, hwnd: HWND, typed: Typed, text: &str, bounds: WindowBox, found: Option<std::ops::Range<usize>>) {
        self.finish_box_editor(hwnd);
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else { return };
        let one_line = match &typed {
            Typed::Memo(_) => false,
            Typed::Form(place) => !self.preview.borrow().form_at(place).is_some_and(|form| form.data.number("MultiLine", 0) != 0),
        };
        // ES_AUTOHSCROLL, or ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN; ES_NOHIDESEL keeps found
        // words marked while the keys go to 찾기.
        let style = if one_line { 0x0080 } else { 0x0004 | 0x0040 | 0x1000 } | if found.is_some() { 0x0100 } else { 0 };
        let area = pixels(hwnd, bounds);
        let edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(style),
                area.left, area.top, (area.right - area.left).max(40), (area.bottom - area.top).max(18), Some(hwnd),
                Some(HMENU(std::ptr::without_provenance_mut(EDIT_ID))), Some(HINSTANCE(module.0)), None,
            )
        };
        let Ok(edit) = edit else { return self.set_notice(hwnd, "글상자를 열 수 없습니다.") };
        let font = ui_font((12.0 * memo_boxes::painted_zoom() * dpi(hwnd) as f32 / 96.0).round() as i32);
        let shown = wide(&text.replace('\n', "\r\n"));
        unsafe {
            SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0)));
            let _ = SetWindowTextW(edit, PCWSTR(shown.as_ptr()));
            let _ = SetWindowSubclass(edit, Some(edit_proc), 1, 0);
            // EM_SETSEL: the caret after the text, or the found words; EM_SCROLLCARET shows them.
            let marked = found.unwrap_or(shown.len() - 1..shown.len() - 1);
            SendMessageW(edit, 0x00B1, Some(WPARAM(marked.start)), Some(LPARAM(marked.end as isize)));
            SendMessageW(edit, 0x00B7, None, None);
        }
        if let Typed::Memo(field) = &typed {
            marks::set_typed_memo(Some(*field));
        }
        EDITOR.set(Some(BoxEditor { edit, font, typed, original: text.to_owned() }));
        invalidate(hwnd);
    }

    /// 찾기 stopped in a memo: its box opens with the words found marked, and takes the keys with
    /// `focus`, when the search has ended. False when the memo's box is not on the page.
    pub(super) fn show_found_memo(&self, hwnd: HWND, memo: &MemoView, found: std::ops::Range<usize>, focus: bool) -> bool {
        if !self.active_document_allows_cell_edit() {
            return false;
        }
        let open = EDITOR.with_borrow(|editor| editor.as_ref().filter(|editor| editor.typed == Typed::Memo(memo.field_id)).map(|editor| editor.edit));
        let edit = open.or_else(|| {
            let bounds = self.painted_memo_box(hwnd, memo.field_id)?;
            self.open_box_editor_at(hwnd, Typed::Memo(memo.field_id), &memo.text, room_to_type(bounds), Some(found));
            EDITOR.with_borrow(|editor| editor.as_ref().map(|editor| editor.edit))
        });
        if let Some(edit) = edit.filter(|_| focus) {
            let _ = unsafe { SetFocus(Some(edit)) };
        }
        edit.is_some()
    }

    /// Where the box of a memo is drawn, memos shown and the page painted for it.
    fn painted_memo_box(&self, hwnd: HWND, field: u32) -> Option<WindowBox> {
        if !crate::hangul_chrome::view_flag("메모") {
            crate::hangul_chrome::toggle_view_flag("메모");
            self.refresh_chrome();
        }
        marks::set_typed_memo(Some(field));
        invalidate(hwnd);
        let _ = unsafe { UpdateWindow(hwnd) };
        let found = memo_boxes::memo_box(field);
        if found.is_none() {
            marks::set_typed_memo(None);
        }
        found
    }

    /// Takes what was typed in the open box into the document and closes the box.
    pub(super) fn finish_box_editor(&self, hwnd: HWND) {
        let Some(editor) = EDITOR.take() else { return };
        marks::set_typed_memo(None);
        let text = box_text(editor.edit);
        let focused = unsafe { GetFocus() } == editor.edit;
        unsafe {
            let _ = DestroyWindow(editor.edit);
            let _ = DeleteObject(editor.font.into());
        }
        if focused {
            let _ = unsafe { SetFocus(Some(hwnd)) };
        }
        if text != editor.original {
            let result = match &editor.typed {
                Typed::Memo(field) => self.preview.borrow_mut().set_memo_text(*field, &text).map(|_| ()),
                Typed::Form(place) => self.type_form_text(place, &text),
            };
            self.after_annotation(hwnd, result, "입력한 글을 문서에 넣을 수 없습니다.");
        }
        invalidate(hwnd);
    }

    /// The typed box follows its place when the page moves or zooms; called after a paint.
    pub(super) fn place_box_editor(&self, hwnd: HWND) {
        let Some((edit, typed)) = EDITOR.with_borrow(|editor| editor.as_ref().map(|editor| (editor.edit, editor.typed.clone()))) else { return };
        let bounds = match &typed {
            Typed::Memo(field) => memo_boxes::memo_box(*field).map(room_to_type),
            Typed::Form(place) => self.preview.try_borrow().ok()
                .and_then(|preview| preview.shown_annotations().forms.iter().find(|(other, _)| other == place).map(|(_, bounds)| *bounds))
                .map(memo_boxes::window_box),
        };
        let Some(bounds) = bounds else { return };
        let area = pixels(hwnd, bounds);
        let mut now = RECT::default();
        let mut client = windows::Win32::Foundation::POINT::default();
        unsafe {
            let _ = GetWindowRect(edit, &mut now);
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut client);
        }
        let current = (now.left - client.x, now.top - client.y, now.right - now.left, now.bottom - now.top);
        let wanted = (area.left, area.top, (area.right - area.left).max(40), (area.bottom - area.top).max(18));
        if current != wanted {
            let _ = unsafe { SetWindowPos(edit, None, wanted.0, wanted.1, wanted.2, wanted.3, SWP_NOACTIVATE | SWP_NOZORDER) };
        }
    }

    /// WM_COMMAND from the typed box.
    pub(super) fn box_editor_command(&self, hwnd: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        if word.0 & 0xffff == EDIT_ID && parameter.0 != 0 {
            if word.0 >> 16 == EN_KILLFOCUS {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(EDIT_DONE), parameter) };
            }
            return true;
        }
        if word.0 != EDIT_DONE {
            return false;
        }
        let same = EDITOR.with_borrow(|editor| editor.as_ref().is_some_and(|editor| editor.edit.0 as isize == parameter.0));
        if same && unsafe { GetFocus() }.0 as isize != parameter.0 {
            self.finish_box_editor(hwnd);
        }
        true
    }

    pub(super) fn after_annotation(&self, hwnd: HWND, result: std::result::Result<(), DocumentError>, refusal: &str) {
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                invalidate(hwnd);
            }
            Err(_) => self.set_notice(hwnd, refusal),
        }
    }

    /// Shows the place the caret was just put at.
    fn show_caret_place(&self, hwnd: HWND) {
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        let bounds = self.preview.borrow().annotation_caret_rect();
        if let Some(bounds) = bounds {
            self.reveal_search_match(hwnd, bounds.page_index, [bounds; 2]);
        }
        self.refresh_file_view(hwnd);
        invalidate(hwnd);
    }

    // ---- memos ------------------------------------------------------------------------------------

    /// Types the memo's text in its box.
    pub(super) fn type_memo(&self, hwnd: HWND, memo: &MemoView) {
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 메모를 고칠 수 없습니다.");
        }
        let Some(bounds) = self.painted_memo_box(hwnd, memo.field_id) else {
            return self.set_notice(hwnd, "메모 상자가 있는 쪽을 열고 다시 고치세요.");
        };
        self.open_box_editor(hwnd, Typed::Memo(memo.field_id), &memo.text, room_to_type(bounds));
    }

    /// 새 메모: over the block or the word at the caret, then typed in its box.
    pub(super) fn add_memo_box(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에는 메모를 넣을 수 없습니다.");
        }
        self.finish_box_editor(hwnd);
        let result = self.preview.borrow_mut().add_memo("");
        match result {
            Ok(memo) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.type_memo(hwnd, &memo);
            }
            Err(_) => self.set_notice(hwnd, "이 자리에는 메모를 넣을 수 없습니다. 낱말이나 블록을 고르세요."),
        }
    }

    pub(super) fn edit_body_memo(&self, hwnd: HWND) {
        let memo = self.preview.borrow().memo_at_caret();
        match memo {
            Some(memo) => self.type_memo(hwnd, &memo),
            None => self.set_notice(hwnd, "고칠 메모가 달린 글에 커서를 놓으세요."),
        }
    }

    pub(super) fn delete_body_memo(&self, hwnd: HWND) {
        self.finish_box_editor(hwnd);
        let memo = self.preview.borrow().memo_at_caret();
        let Some(memo) = memo else { return self.set_notice(hwnd, "지울 메모가 달린 글에 커서를 놓으세요.") };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 메모를 지울 수 없습니다.");
        }
        let answer = unsafe {
            MessageBoxW(Some(hwnd), w!("메모를 지울까요?"), w!("메모 지우기"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
        };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if answer != IDYES {
            return;
        }
        let result = self.preview.borrow_mut().remove_memo(&memo);
        self.after_annotation(hwnd, result, "이 메모는 지울 수 없습니다.");
    }

    pub(super) fn find_body_memo(&self, hwnd: HWND) {
        self.finish_box_editor(hwnd);
        let query = crate::story_dialog::edit_single_line(hwnd, "메모 찾기", "메모 내용 또는 작성자에 포함된 텍스트", "");
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match query {
            Ok(Some(query)) if !query.trim().is_empty() => self.navigate_body_memo(hwnd, Some(&query), true),
            Ok(Some(_)) => self.set_notice(hwnd, "찾을 메모 내용이나 작성자를 입력하세요."),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "메모 찾기 창을 열 수 없습니다."),
        }
    }

    /// 이전/다음 메모 from anywhere, or the next one holding `query`.
    pub(super) fn navigate_body_memo(&self, hwnd: HWND, query: Option<&str>, forward: bool) {
        self.finish_box_editor(hwnd);
        let found = self.preview.borrow_mut().step_memo(query, forward);
        if found.is_some() {
            return self.show_caret_place(hwnd);
        }
        let none = self.preview.borrow().annotations().memos.is_empty();
        self.set_notice(hwnd, match query {
            _ if none => "문서에 메모가 없습니다.",
            Some(_) => "찾는 메모가 없습니다.",
            None if forward => "마지막 메모입니다.",
            None => "첫 메모입니다.",
        });
    }

    /// 메모 모양, opened with the look of the memo at the caret or of the document's first memo.
    pub(super) fn memo_shape_dialog(&self, hwnd: HWND) {
        let look = {
            let preview = self.preview.borrow();
            let shape = preview.memo_at_caret().and_then(|memo| memo.shape)
                .or_else(|| preview.annotations().memos.iter().find_map(|memo| memo.shape.clone()));
            shape.as_ref().and_then(crate::phrases::MemoLook::of_shape)
        };
        let Some((look, scope)) = crate::look_dialogs::show_memo_shape(hwnd, look) else { return };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if scope == crate::look_dialogs::MemoScope::NewSection {
            if !self.active_document_allows_cell_edit() {
                return self.set_notice(hwnd, "보호된 문서에서는 구역을 나눌 수 없습니다.");
            }
            let result = self.preview.borrow_mut().set_memo_shape_in_new_section(look.to_shape());
            return match result {
                Ok(()) => {
                    let mut view = self.view.get();
                    view.reset_scroll();
                    self.view.set(view);
                    self.after_annotation(hwnd, Ok(()), "");
                    self.set_notice(hwnd, "새 구역에 메모 모양을 적용했습니다.");
                }
                Err(_) => self.set_notice(hwnd, "현재 위치에서 구역을 나눌 수 없어 메모 모양을 적용하지 않았습니다."),
            };
        }
        let this_section = scope == crate::look_dialogs::MemoScope::Section;
        let none = self.preview.borrow().annotations().memos.is_empty();
        if none || !self.active_document_allows_cell_edit() {
            return invalidate(hwnd);
        }
        let result = self.preview.borrow_mut().set_memo_shape(look.to_shape(), this_section);
        self.after_annotation(hwnd, result, "이 문서의 메모 모양은 바꿀 수 없습니다.");
    }

    /// 모든 메모 표시, 메모 안내선 표시 or 메모 내용 보기.
    pub(super) fn toggle_memo_view(&self, hwnd: HWND, flag: &str) {
        self.finish_box_editor(hwnd);
        crate::hangul_chrome::toggle_view_flag(flag);
        self.memo_view_changed(hwnd);
        self.refresh_chrome();
        invalidate(hwnd);
    }

    /// Opens or closes 메모 내용 보기 among the 작업 창 as its view flag says.
    pub(super) fn memo_view_changed(&self, hwnd: HWND) {
        use super::window_task_panes::PaneKind;
        let wanted = crate::hangul_chrome::view_flag("메모 내용");
        match (wanted, self.task_pane_open(PaneKind::Memos)) {
            (true, false) => self.toggle_task_pane(hwnd, PaneKind::Memos),
            (false, true) => self.close_task_pane(hwnd, PaneKind::Memos),
            _ => {}
        }
    }

    /// A memo pressed in 메모 내용 보기: the caret goes to its text, or with `edit` its box opens.
    pub(super) fn open_listed_memo(&self, hwnd: HWND, field: u32, edit: bool) {
        self.finish_box_editor(hwnd);
        let found = self.preview.borrow_mut().go_to_memo(field);
        if !found {
            return;
        }
        self.show_caret_place(hwnd);
        let memo = self.preview.borrow().memo_of(field);
        if let (true, Some(memo)) = (edit, memo) {
            self.type_memo(hwnd, &memo);
        }
    }

    // ---- notes ------------------------------------------------------------------------------------

    /// 이전/다음 주석 from anywhere; `kind` keeps to 각주 or 미주.
    pub(super) fn step_note(&self, hwnd: HWND, kind: Option<BodyNoteKind>, forward: bool) {
        self.finish_box_editor(hwnd);
        if self.step_edited_note(hwnd, kind, forward) {
            return;
        }
        let found = self.preview.borrow_mut().step_note(kind, forward);
        let (name, particle) = match kind {
            Some(BodyNoteKind::Footnote) => ("각주", "가"),
            Some(BodyNoteKind::Endnote) => ("미주", "가"),
            None => ("주석", "이"),
        };
        if let Some(note) = found {
            self.show_caret_place(hwnd);
            return self.set_notice(hwnd, format!("{} {}", note.marker, note.text.lines().next().unwrap_or_default()));
        }
        let any = self.preview.borrow().annotations().notes.iter().any(|note| kind.is_none_or(|kind| note.kind == kind));
        self.set_notice(hwnd, match (any, forward) {
            (false, _) => format!("문서에 {name}{particle} 없습니다."),
            (true, true) => format!("마지막 {name}입니다."),
            (true, false) => format!("첫 {name}입니다."),
        });
    }

    fn note_here(&self, hwnd: HWND) -> Option<NoteView> {
        if self.edited_note().is_some() {
            return self.leave_edited_note(hwnd);
        }
        if !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "보호된 문서의 주석은 바꿀 수 없습니다.");
            return None;
        }
        let note = self.preview.borrow().note_at_caret();
        if note.is_none() {
            self.set_notice(hwnd, "주석 번호 앞에 커서를 놓으세요. 이전 주석·다음 주석으로 옮길 수 있습니다.");
        }
        note
    }

    pub(super) fn delete_note_here(&self, hwnd: HWND) {
        let Some(note) = self.note_here(hwnd) else { return };
        let result = self.preview.borrow_mut().remove_note(&note);
        self.after_annotation(hwnd, result, "이 주석은 지울 수 없습니다.");
    }

    pub(super) fn convert_note_here(&self, hwnd: HWND) {
        let inside = self.edited_note().is_some();
        let Some(note) = self.note_here(hwnd) else { return };
        let result = self.preview.borrow_mut().convert_note(&note);
        self.after_annotation(hwnd, result, "이 주석은 바꿀 수 없습니다.");
        if inside {
            self.open_note_screen(hwnd, &note.place, None);
        }
    }

    /// 각주/미주 변환 over the whole document.
    pub(super) fn convert_all_notes(&self, hwnd: HWND, footnotes: bool, endnotes: bool) {
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 주석은 바꿀 수 없습니다.");
        }
        let result = self.preview.borrow_mut().convert_notes(footnotes, endnotes);
        match result {
            Ok(0) => self.set_notice(hwnd, "바꿀 주석이 없습니다."),
            Ok(count) => {
                self.after_annotation(hwnd, Ok(()), "");
                self.set_notice(hwnd, format!("주석 {count}개를 바꿨습니다."));
            }
            Err(_) => self.set_notice(hwnd, "이 문서의 주석은 바꿀 수 없습니다."),
        }
    }

    pub(super) fn restore_note_number_here(&self, hwnd: HWND) {
        let inside = self.edited_note().is_some();
        let Some(note) = self.note_here(hwnd) else { return };
        let numbered = note.numbered;
        if !numbered {
            let result = self.preview.borrow_mut().restore_note_number(&note);
            self.after_annotation(hwnd, result, "이 주석에 번호를 다시 넣을 수 없습니다.");
        }
        if inside {
            self.open_note_screen(hwnd, &note.place, None);
        }
        if numbered {
            self.set_notice(hwnd, "이 주석에는 번호가 있습니다.");
        }
    }

    /// 주석 저장하기: every 각주 and 미주 with its number, as a text or Hangul file.
    pub(super) fn save_notes(&self, hwnd: HWND) {
        let all = self.preview.borrow().annotations();
        if all.notes.is_empty() {
            return self.set_notice(hwnd, "저장할 주석이 없습니다.");
        }
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        let mut lines: Vec<String> = Vec::new();
        for (kind, title) in [(BodyNoteKind::Footnote, "각주"), (BodyNoteKind::Endnote, "미주")] {
            let notes: Vec<&NoteView> = all.notes.iter().filter(|note| note.kind == kind).collect();
            if notes.is_empty() {
                continue;
            }
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push(title.to_owned());
            for note in notes {
                for (index, text) in note.text.split('\n').enumerate() {
                    lines.push(if index == 0 { format!("{} {text}", note.marker) } else { format!("    {text}") });
                }
            }
        }
        self.file_prompt.set(true);
        let chosen = crate::file_dialog::save_notes(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Ok(Some(path)) = chosen else { return };
        let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default();
        let bytes = match extension.as_str() {
            "hwp" => Preview::notes_document(&lines, jueony_editor_native::DocumentFormat::Hwp).ok(),
            "hwpx" => Preview::notes_document(&lines, jueony_editor_native::DocumentFormat::Hwpx).ok(),
            // Text with a byte order mark, as Windows programs read it.
            _ => Some(format!("\u{feff}{}\r\n", lines.join("\r\n")).into_bytes()),
        };
        // The save window does not ask before taking a name in use, so such a file is left alone.
        let saved = bytes.is_some_and(|bytes| {
            use std::io::Write;
            std::fs::OpenOptions::new().write(true).create_new(true).open(&path).is_ok_and(|mut file| file.write_all(&bytes).is_ok())
        });
        self.set_notice(hwnd, if saved { format!("주석을 저장했습니다: {}", path.display()) } else { "주석을 저장하지 못했습니다. 같은 이름의 파일이 있으면 다른 이름을 고르세요.".to_owned() });
    }
}

/// A memo box with room to type in, for an empty or short memo.
fn room_to_type([left, top, right, bottom]: WindowBox) -> WindowBox {
    [left, top, right, bottom.max(top + memo_boxes::TYPED_HEIGHT * memo_boxes::painted_zoom())]
}

