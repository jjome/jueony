use super::*;
use crate::text_store::{ActiveEnd, Selection};
use jueony_editor_native::{
    CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, DocumentSourceLocation,
    DocumentVersion, Paragraph, ReplaceCellText, ReplaceText, TextPosition, TextRange, open,
};
use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE, SendMessageW, WS_VISIBLE};

#[derive(Debug, Eq, PartialEq)]
struct Snapshot {
    version: DocumentVersion,
    location: DocumentSourceLocation,
    text: String,
    selection: (usize, Option<usize>),
}

fn snapshot(window: &Window) -> Snapshot {
    let preview = window.state.preview.borrow();
    let snapshot = preview.text_snapshot().unwrap();
    Snapshot {
        version: snapshot.version, location: snapshot.paragraph,
        text: snapshot.text.to_owned(), selection: (snapshot.caret, snapshot.anchor),
    }
}

fn show_window() -> Window {
    let window = Window::create().unwrap();
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    focus(window.hwnd);
    window.draw_initial_frame().unwrap();
    window
}

fn focus(hwnd: HWND) {
    let _ = unsafe { SetFocus(Some(hwnd)) };
    assert_eq!(unsafe { GetFocus() }, hwnd);
}

fn type_committed(window: &Window, text: &str) {
    for unit in text.encode_utf16() {
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
}

fn key(window: &Window, key: u16, ctrl: bool, shift: bool) {
    window_tabs_test::shortcut(&window.state, window.hwnd, key, ctrl, shift);
}

fn dispatch_tsf_updates(window: &Window) -> usize {
    let mut message = MSG::default();
    let mut count = 0;
    unsafe {
        while PeekMessageW(&mut message, Some(window.hwnd), TSF_UPDATE_MESSAGE, TSF_UPDATE_MESSAGE, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
            count += 1;
        }
    }
    count
}

struct PeerWindow(HWND);

impl Drop for PeerWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn g019_cancellation_after_window_focus_loss_preserves_reverse_selection() {
    on_test_desktop("G019Cancel", |_| {
        let window = show_window();
        type_committed(&window, "한🙂글");
        key(&window, VK_LEFT.0, false, false);
        key(&window, VK_LEFT.0, false, true);
        let before = snapshot(&window);
        assert_eq!(before.selection, (3, Some(7)));
        let service = window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
        assert!(service.start().unwrap());
        service.set_text(1, 3, "가").unwrap();
        assert_eq!(snapshot(&window), before);

        let peer = PeerWindow(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("G019 peer"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 200, 100, None, None, None, None)
        }.unwrap());
        focus(peer.0);
        assert!(window.state.tsf_is_composing());
        assert!(dispatch_tsf_updates(&window) > 0);
        assert_eq!(snapshot(&window), before);

        // A cancelling text service restores the original units before composition end.
        service.set_text(1, 2, "🙂").unwrap();
        service.end().unwrap();
        assert!(dispatch_tsf_updates(&window) > 0);
        focus(window.hwnd);
        assert!(!window.state.tsf_is_composing());
        assert_eq!(snapshot(&window), before);
        assert_eq!(window.state.tsf.borrow().as_ref().unwrap().staging_view(), (
            "한🙂글".encode_utf16().collect(),
            Selection { start: 1, end: 3, active: ActiveEnd::Start, interim: false },
        ));
        println!("WM_KILLFOCUS / WM_SETFOCUS: cancel preserves text, reverse UTF-8/ACP selection and document revision");
    });
}

fn click_caret(window: &Window, rect: BodyCaretRect) {
    let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
    let view = window.state.view.get().page(width, height, window.state.preview.borrow().sheet());
    let scale = f64::from(dpi(window.hwnd)) / 96.0;
    let x = ((f64::from(view.left) + (rect.x + 1.0) * f64::from(view.zoom)) * scale).round() as u16;
    let y = ((f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * scale)
        .round() as u16 + window.state.tab_height.get() as u16;
    let point = LPARAM(((y as isize) << 16) | x as isize);
    unsafe {
        SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

#[test]
fn g019_cell_focus_moves_only_after_the_original_cell_commit() {
    on_test_desktop("G019Cell", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let body = Paragraph { section: 0, index: 0 };
        let version = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "본문",
        }).unwrap();
        let at = TextPosition { paragraph: body, byte: "본문".len() };
        let mut version = editor.insert_table(version, at, 1, 2).unwrap();
        let table = editor.tables(version, Paragraph { index: 1, ..body }).unwrap()[0];
        let left = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { column: 1, ..left };
        for (paragraph, replacement) in [(left, "한🙂글"), (right, "이웃")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let file = scratch.path().join("g019-cells.hwpx");
        let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&file, &bytes).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let left_rect = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: left, byte: 0 }).unwrap();
        let right_rect = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: right, byte: 0 }).unwrap();

        let window = show_window();
        window.state.open_document_path(window.hwnd, file);
        click_caret(&window, left_rect);
        let before = snapshot(&window);
        assert_eq!(before.location, DocumentSourceLocation::Cell(left));
        let service = window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
        assert!(service.start().unwrap());
        service.set_text(0, 1, "가").unwrap();
        click_caret(&window, right_rect);
        assert!(window.state.tsf_is_composing());
        assert_eq!(snapshot(&window), before);

        service.end().unwrap();
        click_caret(&window, right_rect);
        let neighbor = snapshot(&window);
        assert_eq!(neighbor.location, DocumentSourceLocation::Cell(right));
        assert_eq!(neighbor.text, "이웃");
        assert_eq!(neighbor.version.revision, before.version.revision + 1);
        assert!(dispatch_tsf_updates(&window) > 0);
        assert_eq!(snapshot(&window), neighbor);
        assert_eq!(window.state.tsf.borrow().as_ref().unwrap().staging_view().0, "이웃".encode_utf16().collect::<Vec<_>>());
        click_caret(&window, left_rect);
        let committed = snapshot(&window);
        assert_eq!(committed.location, DocumentSourceLocation::Cell(left));
        assert_eq!(committed.text, "가🙂글");
        assert_eq!(committed.version, neighbor.version);
        key(&window, VK_RIGHT.0, false, false);
        key(&window, VK_RIGHT.0, false, false);
        key(&window, VK_LEFT.0, false, true);
        let selected = snapshot(&window);
        assert_eq!(selected.selection, (3, Some(7)));
        service.cancel_after_prior_write(4, "나", 1..3, "하", "🙂").unwrap();
        assert!(dispatch_tsf_updates(&window) > 0);
        let after = snapshot(&window);
        assert_eq!(after.text, "가🙂글나");
        assert_eq!(after.location, DocumentSourceLocation::Cell(left));
        assert_eq!(after.selection, selected.selection);
        assert_eq!(after.version.revision, selected.version.revision + 1);
        assert_eq!(window.state.tsf.borrow().as_ref().unwrap().staging_view().1, Selection {
            start: 1, end: 3, active: ActiveEnd::Start, interim: false,
        });
        key(&window, b'Z' as u16, true, false);
        assert_eq!(snapshot(&window).text, selected.text);
        click_caret(&window, right_rect);
        assert_eq!(snapshot(&window).text, "이웃");
        println!("Cell ownership and reverse selection preserved through cancellation; Undo removed only the prior write");
    });
}

#[test]
fn g019_tab_switch_drains_source_commit_and_late_updates_cannot_cross_documents() {
    on_test_desktop("G019Documents", |_| {
        let window = show_window();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        type_committed(&window, "한🙂");
        let first = snapshot(&window);
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::NewTab as usize)), None) };
        type_committed(&window, "둘🚀");
        let second = snapshot(&window);
        // Each tab owns a different editor; local document IDs and revisions can coincide.
        assert_eq!(first.version, second.version);
        assert_ne!(first.text, second.text);
        key(&window, VK_TAB.0, true, false);
        assert_eq!(snapshot(&window), first);

        let service = window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
        assert!(service.start().unwrap());
        service.set_text(0, 1, "가").unwrap();
        key(&window, VK_TAB.0, true, false);
        assert_eq!(snapshot(&window), first);
        assert!(window.state.tsf_is_composing());
        service.end().unwrap();
        assert_eq!(snapshot(&window), first);
        key(&window, VK_TAB.0, true, false);
        assert_eq!(snapshot(&window), second);
        assert!(dispatch_tsf_updates(&window) > 0);
        assert_eq!(snapshot(&window), second);
        key(&window, VK_TAB.0, true, false);
        let committed = snapshot(&window);
        assert_eq!(committed.text, "가🙂");
        assert_eq!(committed.version.document, first.version.document);
        assert_eq!(committed.version.revision, first.version.revision + 1);

        // Deliberately replace the canonical document before acknowledging the queued old update.
        assert!(service.start().unwrap());
        service.set_text(0, 1, "나").unwrap();
        service.end().unwrap();
        window.state.preview.borrow_mut().new_document().unwrap();
        let new = snapshot(&window);
        assert_ne!(new.version.document, committed.version.document);
        assert!(dispatch_tsf_updates(&window) > 0);
        assert_eq!(snapshot(&window), new);
        assert_eq!(window.state.tsf.borrow().as_ref().unwrap().staging_view(), (Vec::new(), Selection::caret(0)));
        println!("Ctrl+Tab drains old commit before rebinding; delayed stale-document callback cannot write to the new document");
    });
}

#[test]
fn g019_cancellation_with_prior_write() {
    on_test_desktop("G019PriorWriteCancel", |_| {
        let window = show_window();
        type_committed(&window, "한🙂글");
        key(&window, VK_LEFT.0, false, false);
        key(&window, VK_LEFT.0, false, true);
        let before = snapshot(&window);
        assert_eq!(before.selection, (3, Some(7)));
        let service = window.state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
        service.cancel_after_prior_write(4, "나", 1..3, "가", "🙂").unwrap();

        let staging = || window.state.tsf.borrow().as_ref().unwrap().staging_view();
        // Composition end restored the reverse selection in the COM projection.
        assert_eq!(staging(), ("한🙂글나".encode_utf16().collect(), Selection {
            start: 1, end: 3, active: ActiveEnd::Start, interim: false,
        }));
        assert_eq!(snapshot(&window), before);
        assert!(dispatch_tsf_updates(&window) > 0);

        let applied = snapshot(&window);
        assert_eq!(applied.version.revision, before.version.revision + 1);
        assert_eq!(applied.location, before.location);
        assert_eq!(applied.text, "한🙂글나");
        assert_eq!(applied.selection, before.selection);
        assert_eq!(staging(), ("한🙂글나".encode_utf16().collect(), Selection {
            start: 1, end: 3, active: ActiveEnd::Start, interim: false,
        }));
        key(&window, b'Z' as u16, true, false);
        let undone = snapshot(&window);
        assert_eq!(undone.text, before.text);
        assert_eq!(undone.location, before.location);
        println!("Prior write applied once; reverse ACP selection survives HWND apply and Undo removes only the prior write");
    });
}

#[test]
fn g019_cancelled_native_modal_rebinds_input_to_the_active_tab() {
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetWindow, IDCANCEL, PostQuitMessage};

    thread_local! {
        static ATTEMPTS: Cell<u32> = const { Cell::new(0) };
        static OBSERVED: Cell<Option<(bool, bool, bool)>> = const { Cell::new(None) };
    }
    unsafe extern "system" fn cancel_modal(owner: HWND, _: u32, timer: usize, _: u32) {
        let cancel = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()
            .filter(|&dialog| dialog != owner)
            .and_then(|dialog| unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.ok());
        let Some(cancel) = cancel else {
            let attempts = ATTEMPTS.with(|attempts| { let n = attempts.get() + 1; attempts.set(n); n });
            if attempts >= 120 {
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    PostQuitMessage(1);
                }
            }
            return;
        };
        let Some(state) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() })
            else { return };
        let before = state.active_document_tab();
        state.change_tab_during_test_prompt(owner);
        let editor_message = MSG { hwnd: owner, message: WM_KEYDOWN, ..MSG::default() };
        let routes = state.tsf.borrow().as_ref().unwrap().owns_keyboard_message(&editor_message);
        OBSERVED.set(Some((before != state.active_document_tab(), unsafe { GetFocus() } != owner, routes)));
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(cancel, BM_CLICK, None, None);
        }
    }

    on_test_desktop("G019NativeModal", |_| {
        let window = show_window();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        type_committed(&window, "한🙂");
        let first = snapshot(&window);
        let first_tab = state.active_document_tab();
        assert!(state.create_document_tab(owner, None));
        type_committed(&window, "둘🚀");
        let second = snapshot(&window);
        let second_tab = state.active_document_tab();
        key(&window, VK_TAB.0, true, false);
        assert_eq!(state.active_document_tab(), first_tab);
        assert_eq!(snapshot(&window), first);

        OBSERVED.set(None);
        let timer = unsafe { SetTimer(Some(owner), 198, 25, Some(cancel_modal)) };
        assert_ne!(timer, 0);
        let edited = crate::story_dialog::edit_single_line(owner, "입력 확인", "취소 시 입력 위치", "합성").unwrap();
        unsafe { let _ = KillTimer(Some(owner), timer); }
        assert!(edited.is_none());
        assert_eq!(OBSERVED.take(), Some((true, true, false)));
        assert_eq!(unsafe { GetFocus() }, owner);
        assert_eq!(state.active_document_tab(), second_tab);
        assert_eq!(snapshot(&window), second);

        let editor_message = MSG { hwnd: owner, message: WM_KEYDOWN, ..MSG::default() };
        let service = {
            let tsf = state.tsf.borrow();
            let tsf = tsf.as_ref().unwrap();
            assert!(tsf.owns_keyboard_message(&editor_message));
            assert_eq!(tsf.staging_view().0, "둘🚀".encode_utf16().collect::<Vec<_>>());
            tsf.scripted_composition().unwrap()
        };
        assert!(service.start().unwrap());
        service.set_text(3, 3, "나").unwrap();
        service.end().unwrap();
        assert!(dispatch_tsf_updates(&window) > 0);
        assert_eq!(snapshot(&window).text, "둘🚀나");
        key(&window, VK_TAB.0, true, false);
        assert_eq!(state.active_document_tab(), first_tab);
        assert_eq!(snapshot(&window), first);
    });
}
