//! Memos typed in their boxes beside the page, 메모 내용 보기 and the 주석 commands. 양식 개체 are
//! in `window_forms.rs`; its edit boxes are typed in here too.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, RECT};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, GetStockObject, HBRUSH, HFONT, LOGFONTW, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetParent, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, HMENU, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT,
    MoveWindow, PostMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos, SetWindowTextW,
    ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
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

struct MemoPane {
    window: HWND,
    list: HWND,
    fields: Vec<u32>,
    shown: Option<jueony_editor_native::DocumentVersion>,
}

thread_local! {
    static EDITOR: RefCell<Option<BoxEditor>> = const { RefCell::new(None) };
    static PANE: RefCell<Option<MemoPane>> = const { RefCell::new(None) };
    static PANE_FONT: Cell<HFONT> = const { Cell::new(HFONT(std::ptr::null_mut())) };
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
    if message == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(window, Some(edit_proc), id) };
    }
    unsafe { DefSubclassProc(window, message, word, parameter) }
}

impl WindowState {
    // ---- the box text is typed in ---------------------------------------------------------------

    pub(super) fn open_box_editor(&self, hwnd: HWND, typed: Typed, text: &str, bounds: WindowBox) {
        self.finish_box_editor(hwnd);
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else { return };
        let one_line = match &typed {
            Typed::Memo(_) => false,
            Typed::Form(place) => !self.preview.borrow().form_at(place).is_some_and(|form| form.data.number("MultiLine", 0) != 0),
        };
        // ES_AUTOHSCROLL, or ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN.
        let style = if one_line { 0x0080 } else { 0x0004 | 0x0040 | 0x1000 };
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
            // EM_SETSEL: the caret after the text.
            SendMessageW(edit, 0x00B1, Some(WPARAM(shown.len() - 1)), Some(LPARAM(shown.len() as isize - 1)));
        }
        if let Typed::Memo(field) = &typed {
            marks::set_typed_memo(Some(*field));
        }
        EDITOR.set(Some(BoxEditor { edit, font, typed, original: text.to_owned() }));
        let _ = unsafe { SetFocus(Some(edit)) };
        invalidate(hwnd);
    }

    /// Takes what was typed in the open box into the document and closes the box.
    pub(super) fn finish_box_editor(&self, hwnd: HWND) {
        let Some(editor) = EDITOR.take() else { return };
        marks::set_typed_memo(None);
        let length = unsafe { GetWindowTextLengthW(editor.edit) }.max(0) as usize;
        let mut buffer = vec![0_u16; length + 1];
        let length = unsafe { GetWindowTextW(editor.edit, &mut buffer) }.max(0) as usize;
        let text = String::from_utf16_lossy(&buffer[..length]).replace("\r\n", "\n");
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
        if !crate::hangul_chrome::view_flag("메모") {
            crate::hangul_chrome::toggle_view_flag("메모");
            self.refresh_chrome();
        }
        marks::set_typed_memo(Some(memo.field_id));
        invalidate(hwnd);
        let _ = unsafe { UpdateWindow(hwnd) };
        let Some(bounds) = memo_boxes::memo_box(memo.field_id) else {
            marks::set_typed_memo(None);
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
        let Some((look, this_section)) = crate::look_dialogs::show_memo_shape(hwnd, look) else { return };
        let _ = unsafe { SetFocus(Some(hwnd)) };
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

    /// Opens or closes the list of memos under the document as its view flag says.
    pub(super) fn memo_view_changed(&self, hwnd: HWND) {
        let wanted = crate::hangul_chrome::view_flag("메모 내용");
        let open = PANE.with_borrow(|pane| pane.as_ref().map(|pane| pane.window));
        match (wanted, open) {
            (true, None) => self.open_memo_pane(hwnd),
            (false, Some(window)) => {
                let _ = unsafe { DestroyWindow(window) };
            }
            _ => {}
        }
    }

    fn open_memo_pane(&self, hwnd: HWND) {
        let Ok(module) = (unsafe { GetModuleHandleW(None) }) else { return };
        let instance = HINSTANCE(module.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(pane_proc), hInstance: instance, lpszClassName: w!("JueonyMemoPane"),
            hbrBackground: HBRUSH(unsafe { GetStockObject(WHITE_BRUSH) }.0), ..Default::default()
        };
        unsafe { RegisterClassW(&class) };
        let mut owner = RECT::default();
        let _ = unsafe { GetWindowRect(hwnd, &mut owner) };
        let height = 180 * dpi(hwnd) as i32 / 96;
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW, w!("JueonyMemoPane"), w!("메모 내용 보기"),
                WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN,
                owner.left + 16, owner.bottom - height - 40, (owner.right - owner.left - 32).max(300), height, Some(hwnd), None, Some(instance), None,
            )
        };
        let Ok(window) = window else { return };
        // LBS_NOTIFY | LBS_NOINTEGRALHEIGHT.
        let list = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(), w!("LISTBOX"), None, WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE(0x0001 | 0x0100),
                0, 0, 0, 0, Some(window), Some(HMENU(std::ptr::without_provenance_mut(1))), Some(instance), None,
            )
        };
        let Ok(list) = list else {
            let _ = unsafe { DestroyWindow(window) };
            return;
        };
        let font = ui_font(13 * dpi(hwnd) as i32 / 96);
        PANE_FONT.set(font);
        unsafe { SendMessageW(list, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0))) };
        PANE.set(Some(MemoPane { window, list, fields: Vec::new(), shown: None }));
        let mut area = RECT::default();
        unsafe {
            let _ = GetClientRect(window, &mut area);
            let _ = MoveWindow(list, 0, 0, area.right, area.bottom, true);
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        self.sync_memo_pane();
    }

    /// Lists the document's memos in 메모 내용 보기 when they may have changed; called after a paint.
    pub(super) fn sync_memo_pane(&self) {
        let Some((list, shown)) = PANE.with_borrow(|pane| pane.as_ref().map(|pane| (pane.list, pane.shown))) else { return };
        let Ok(preview) = self.preview.try_borrow() else { return };
        let version = preview.document_version();
        if shown == Some(version) {
            return;
        }
        let all = preview.annotations();
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for (index, memo) in all.memos.iter().enumerate() {
            let line = wide(&format!("{}. {}: {}", index + 1, memo.author, memo.text.replace('\n', " ")));
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(line.as_ptr() as isize))) };
        }
        PANE.with_borrow_mut(|pane| if let Some(pane) = pane {
            pane.fields = all.memos.iter().map(|memo| memo.field_id).collect();
            pane.shown = Some(version);
        });
    }

    fn open_listed_memo(&self, hwnd: HWND, field: u32, edit: bool) {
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
        let Some(note) = self.note_here(hwnd) else { return };
        let result = self.preview.borrow_mut().convert_note(&note);
        self.after_annotation(hwnd, result, "이 주석은 바꿀 수 없습니다.");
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
        let Some(note) = self.note_here(hwnd) else { return };
        if note.numbered {
            return self.set_notice(hwnd, "이 주석에는 번호가 있습니다.");
        }
        let result = self.preview.borrow_mut().restore_note_number(&note);
        self.after_annotation(hwnd, result, "이 주석에 번호를 다시 넣을 수 없습니다.");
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
    [left, top, right, bottom.max(top + 72.0 * memo_boxes::painted_zoom())]
}

unsafe extern "system" fn pane_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> LRESULT {
    let (list, field) = PANE.with_borrow(|pane| pane.as_ref().filter(|pane| pane.window == window).map_or((None, None), |pane| {
        let row = unsafe { SendMessageW(pane.list, LB_GETCURSEL, None, None) }.0;
        (Some(pane.list), usize::try_from(row).ok().and_then(|row| pane.fields.get(row)).copied())
    }));
    match message {
        WM_SIZE => {
            if let Some(list) = list {
                let _ = unsafe { MoveWindow(list, 0, 0, (parameter.0 & 0xffff) as i32, (parameter.0 >> 16 & 0xffff) as i32, true) };
            }
            return LRESULT(0);
        }
        // LBN_SELCHANGE goes to the memo; LBN_DBLCLK types it.
        WM_COMMAND if matches!(word.0 >> 16, 1 | 2) => {
            let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindow(window, windows::Win32::UI::WindowsAndMessaging::GW_OWNER) };
            if let (Ok(owner), Some(field)) = (owner, field) {
                let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
                if let Some(state) = state {
                    state.open_listed_memo(owner, field, word.0 >> 16 == 2);
                }
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            PANE.set(None);
            let font = PANE_FONT.replace(HFONT(std::ptr::null_mut()));
            if !font.is_invalid() {
                let _ = unsafe { DeleteObject(font.into()) };
            }
            // Closed by its own button: the view's check mark goes too.
            if crate::hangul_chrome::view_flag("메모 내용") {
                crate::hangul_chrome::toggle_view_flag("메모 내용");
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, word, parameter) }
}
