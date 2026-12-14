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
    let x = ((f64::from(view.left) + (rect.x + 1.0) * f64::from(view.zoom)) * scale).round() as u16
        + window.state.document_client_left(window.hwnd) as u16;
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
        key(&window, VK_LEFT.0, false, true);
        let second = snapshot(&window);
        let staging = || window.state.tsf.borrow().as_ref().unwrap().staging_view();
        let second_projection = staging();
        assert_eq!(second.selection, (3, Some(7)));
        assert_eq!(second_projection.1.start, 1);
        assert_eq!(second_projection.1.end, 3);
        assert_eq!(second_projection.1.active, ActiveEnd::Start);
        // The two editors can reach the same revision, but document IDs are unique across tabs.
        assert_eq!(first.version.revision, second.version.revision);
        assert_ne!(first.version.document, second.version.document);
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
        assert_eq!(staging(), second_projection);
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

#[test]
fn g019_agent_approval_does_not_apply_during_tsf_composition() {
    use crate::{agent_review::AddBookmarkCall, profile_directory::MACRO_TEST_PROFILE};
    use jueony_editor_native::{TablePageBreak, TablePagination};
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetWindow,
        IDOK, PostQuitMessage};

    thread_local! {
        static APPROVAL: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    unsafe extern "system" fn approve(owner: HWND, _: u32, timer: usize, _: u32) {
        let button = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }.filter(|dialog| *dialog != owner)
            .and_then(|dialog| unsafe { GetDlgItem(Some(dialog), IDOK.0).ok() });
        if let Some(button) = button {
            APPROVAL.set(None);
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(button, BM_CLICK, None, None);
            }
        } else if APPROVAL.get().is_some_and(|deadline| Instant::now() >= deadline) {
            unsafe { PostQuitMessage(1) };
        }
    }

    window_tabs_test::on_worker_desktop("g019_agent_approval_does_not_apply_during_tsf_composition", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = show_window();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let mut engine = open();
        let body = Paragraph { section: 0, index: 0 };
        let blank = engine.create_document().unwrap();
        let source = engine.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "원문",
        }).unwrap();
        let source = engine.insert_table(source, TextPosition { paragraph: body, byte: "원문".len() }, 2, 2).unwrap();
        let table = engine.tables(source, Paragraph { index: 1, ..body }).unwrap()[0];
        let left = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { column: 1, ..left };
        let mut source = source;
        for (paragraph, replacement) in [(left, "원문"), (right, "옆 셀")] {
            source = engine.replace_cell_text(ReplaceCellText {
                version: source, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let source = engine.set_table_pagination(source, table, TablePagination {
            page_break: TablePageBreak::Row, header_rows: 1, repeat_header: false,
        }).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = engine.encode_document(source, format).unwrap();
            let opened = engine.open_document(&bytes).unwrap();
            let caret = |paragraph| engine.cell_caret_rect(opened, CellTextPosition { paragraph, byte: 0 }).unwrap();
            for in_cell in [false, true] {
                let path = scratch.path().join(format!("agent-{in_cell}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(path.clone())));
                let tab = state.active_document_tab().unwrap();
                if in_cell { click_caret(&window, caret(left)); }
                let before = snapshot(&window);
                assert_eq!(before.text, "원문");
                let stage = || {
                    let preview = state.preview.borrow();
                    if in_cell {
                        let target = preview.capture_agent_repeat_titles(tab.get()).unwrap();
                        state.model_session.prepare_repeat_titles(&preview, tab.get(), target)
                    } else {
                        let target = preview.capture_agent_bookmark().unwrap();
                        state.model_session.prepare_bookmark_review(&preview, target, vec![AddBookmarkCall {
                            slot: 0, name: "합성 확인".into(),
                        }])
                    }
                };
                let approved_message = || {
                    let staged = stage().unwrap();
                    APPROVAL.set(Some(Instant::now() + Duration::from_secs(8)));
                    let timer = unsafe { SetTimer(Some(hwnd), 0x519, 20, Some(approve)) };
                    assert_ne!(timer, 0);
                    state.confirm_staged_agent_review(hwnd, Ok(staged));
                    assert!(APPROVAL.get().is_none(), "approval modal not accepted");
                    let mut result = MSG::default();
                    assert!(unsafe { PeekMessageW(&mut result, Some(hwnd), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
                    result
                };
                let approved = approved_message();
                assert_eq!(snapshot(&window), before);
                let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                assert!(service.start().unwrap());
                service.set_text(0, 1, "ㅎ").unwrap();
                service.set_text(0, 1, "하").unwrap();
                service.set_text(0, 1, "한").unwrap();
                let staging = state.tsf.borrow().as_ref().unwrap().staging_view();

                let command = if in_cell { MenuCommand::ModelRepeatTitles } else { MenuCommand::ModelBookmark };
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
                assert!(state.preview.borrow().notice().unwrap_or_default().contains("한글 입력 조합"));
                assert!(!state.model_session.has_request());
                assert!(state.model_session.has_review());
                // The same visible cell/tab must remain the owner until TSF releases its composition.
                if in_cell { click_caret(&window, caret(right)); } else { key(&window, VK_TAB.0, true, false); }
                assert_eq!(state.active_document_tab(), Some(tab));
                unsafe { DispatchMessageW(&approved); }
                assert!(!state.model_session.has_review());
                assert!(state.preview.borrow().notice().unwrap_or_default().contains("적용을 취소"));
                assert!(state.tsf_is_composing());
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view(), staging);
                assert_eq!(snapshot(&window), before);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);

                service.end().unwrap();
                assert!(dispatch_tsf_updates(&window) > 0);
                let committed = snapshot(&window);
                assert_eq!(committed.text, "한문");
                assert_eq!(committed.version.revision, before.version.revision + 1);
                unsafe { DispatchMessageW(&approved); }
                assert_eq!(snapshot(&window), committed);

                // Undo removes the only committed edit, with no entry for the cancelled approval.
                key(&window, b'Z' as u16, true, false);
                if in_cell { click_caret(&window, caret(left)); }
                assert_eq!(snapshot(&window).text, "원문");
                let undone = snapshot(&window);
                key(&window, b'Z' as u16, true, false);
                assert_eq!(snapshot(&window).version, undone.version);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);

                let pending_commit = approved_message();
                assert!(service.start().unwrap());
                service.set_text(0, 1, "한").unwrap();
                service.end().unwrap();
                assert!(!state.tsf_is_composing());
                assert!(!state.tsf.borrow().as_ref().unwrap().document_change_ready());
                let staging = state.tsf.borrow().as_ref().unwrap().staging_view();
                assert_eq!(snapshot(&window), undone);
                unsafe { DispatchMessageW(&pending_commit); }
                assert_eq!(snapshot(&window), undone, "Agent must not overtake the queued TSF commit: {:?}",
                    state.preview.borrow().notice());
                assert!(!state.model_session.has_review());
                assert!(state.preview.borrow().notice().unwrap_or_default().contains("적용을 취소"));
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view(), staging);
                assert!(dispatch_tsf_updates(&window) > 0);
                assert_eq!(snapshot(&window).text, "한문");
                assert_eq!(snapshot(&window).version.revision, undone.version.revision + 1);
                key(&window, b'Z' as u16, true, false);
                assert_eq!(snapshot(&window).text, "원문");
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{ext}/{} request blocked, queued approval consumed; TSF and Undo verified", if in_cell { "cell" } else { "body" });
            }
        }
    });
}

#[test]
fn n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats() {
    window_tabs_test::on_worker_desktop("n021_ctrl_shift_edges_stay_in_direct_cell_in_both_formats", || {
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;
        let window = Window::create().unwrap();
        unsafe {
            let _ = ShowWindow(window.hwnd, SW_SHOW);
            let _ = SetActiveWindow(window.hwnd);
        }
        focus(window.hwnd);
        window.draw_initial_frame().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        type_committed(&window, "다른 탭🚀");
        let other = snapshot(&window);
        let other_tab = state.active_document_tab();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let body = Paragraph { section: 0, index: 0 };
        let blank = editor.create_document().unwrap();
        let body_edit = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "본문",
        }).unwrap();
        let version = editor.insert_table(body_edit, TextPosition { paragraph: body, byte: "본문".len() }, 1, 2).unwrap();
        let table = editor.tables(version, Paragraph { index: 1, ..body }).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let mut version = version;
        for (paragraph, replacement) in [(cell, "한🙂글"), (neighbor, "이웃")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            let path = scratch.path().join(format!("n021-cell.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            let reopened = editor.open_document(&bytes).unwrap();
            let pivot = "한🙂".len();
            let rect = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: cell, byte: pivot }).unwrap();
            window.draw_initial_frame().unwrap();
            click_caret(&window, rect);
            let before = snapshot(&window);
            assert_eq!(before.location, DocumentSourceLocation::Cell(cell));
            assert_eq!(before.selection, (pivot, None));
            key(&window, VK_END.0, false, false);
            assert_eq!(snapshot(&window), before, "plain body End must not move the direct cell caret");
            key(&window, VK_HOME.0, true, true);
            let reverse = snapshot(&window);
            assert_eq!(reverse.selection, (0, Some(pivot)));
            assert_eq!(reverse.location, before.location);
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            key(&window, VK_END.0, true, true);
            assert_eq!(snapshot(&window), reverse);
            service.end().unwrap();
            state.tsf_update(hwnd);
            assert!(!state.tsf_is_composing());
            key(&window, VK_END.0, true, true);
            let forward = snapshot(&window);
            assert_eq!(forward.selection, ("한🙂글".len(), Some(pivot)));
            assert_eq!(forward.location, before.location);
            assert_eq!(forward.version, before.version);
            assert_eq!(forward.text, before.text);
            assert!(!state.preview.borrow().has_body_span());
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(editor.paragraph(reopened, body), Ok("본문"));
            assert_eq!(editor.cell_paragraph(reopened, neighbor), Ok("이웃"));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            for _ in 0..3 {
                if state.active_document_tab() == other_tab { break; }
                key(&window, VK_TAB.0, true, true);
            }
            assert_eq!(state.active_document_tab(), other_tab);
            assert_eq!(snapshot(&window), other);
        }
    });
}

#[test]
fn g083_read_menus_leave_pending_tsf_commit_to_update_in_both_formats() {
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetWindow, IDCANCEL, IDOK};

    thread_local! {
        static DIALOGS: Cell<usize> = const { Cell::new(0) };
        static INJECT_PENDING: Cell<bool> = const { Cell::new(false) };
        static CONSUMED_UPDATE: Cell<bool> = const { Cell::new(false) };
    }
    unsafe extern "system" fn cancel_read_dialog(owner: HWND, _: u32, _: usize, _: u32) {
        let Some(dialog) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }.filter(|dialog| *dialog != owner)
        else { return; };
        let inject = INJECT_PENDING.replace(false);
        if inject {
            let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
            let staged = state.is_some_and(|state| {
                let service = state.tsf.borrow().as_ref().and_then(|tsf| tsf.scripted_composition().ok());
                service.is_some_and(|service| service.cancel_after_prior_write(4, "나", 1..3, "가", "🙂").is_ok())
            });
            let mut update = MSG::default();
            let consumed = staged && unsafe {
                PeekMessageW(&mut update, Some(owner), TSF_UPDATE_MESSAGE, TSF_UPDATE_MESSAGE, PM_REMOVE).as_bool()
            };
            if consumed {
                unsafe { DispatchMessageW(&update); }
            }
            CONSUMED_UPDATE.set(consumed);
        }
        let button = if inject { IDOK } else { IDCANCEL };
        if let Ok(button) = unsafe { GetDlgItem(Some(dialog), button.0) } {
            DIALOGS.set(DIALOGS.get() + 1);
            unsafe { SendMessageW(button, BM_CLICK, None, None); }
        }
    }

    window_tabs_test::on_worker_desktop("g083_read_menus_leave_pending_tsf_commit_to_update_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = show_window();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let mut engine = open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let blank = engine.create_document().unwrap();
        let source = engine.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "한🙂글",
        }).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("read.{ext}"));
            let bytes = engine.encode_document(source, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            key(&window, VK_END.0, false, false);
            key(&window, VK_LEFT.0, false, false);
            key(&window, VK_LEFT.0, false, true);
            let before = snapshot(&window);
            assert_eq!(before.selection, (3, Some(7)));
            let encoded = || state.preview.borrow().serialize_for_page_approval_test(format);
            let before_bytes = encoded();
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            service.cancel_after_prior_write(4, "나", 1..3, "가", "🙂").unwrap();
            assert!(!state.tsf_is_composing());
            assert!(!state.document_read_input_ready());
            let staging = state.tsf.borrow().as_ref().unwrap().staging_view();

            DIALOGS.set(0);
            let timer = unsafe { SetTimer(Some(hwnd), 0x583, 20, Some(cancel_read_dialog)) };
            assert_ne!(timer, 0);
            for command in [MenuCommand::ReadSelection, MenuCommand::ModelReadSuggestion,
                MenuCommand::ModelLayoutAudit, MenuCommand::ModelCombinedLayoutAudit,
                MenuCommand::ModelReadSeed, MenuCommand::ModelReadParagraph, MenuCommand::ModelReviewReadParagraph]
            {
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
                assert_eq!(snapshot(&window), before);
                assert_eq!(encoded(), before_bytes);
                assert_eq!(state.active_document_tab(), tab);
                assert!(!state.model_session.has_request());
                assert!(!state.model_session.has_review());
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view(), staging);
                assert_eq!(DIALOGS.get(), 0);
            }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert!(dispatch_tsf_updates(&window) > 0);
            let committed = snapshot(&window);
            assert_eq!(committed.text, "한🙂글나");
            assert_eq!(committed.version.revision, before.version.revision + 1);
            assert_eq!(committed.selection, before.selection);
            assert_eq!(committed.location, before.location);
            assert!(state.document_read_input_ready());

            // Positive control for the modal counter and the idle selection.
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ReadSelection as usize)), None); }
            unsafe { let _ = KillTimer(Some(hwnd), timer); }
            assert_eq!(DIALOGS.get(), 1);
            assert_eq!(snapshot(&window), committed);
            dispatch_tsf_updates(&window);
            assert_eq!(snapshot(&window), committed);

            key(&window, b'Z' as u16, true, false);
            assert_eq!(snapshot(&window).text, before.text);
            assert_eq!(encoded(), before_bytes);
            let undone = snapshot(&window);
            key(&window, b'Z' as u16, true, false);
            assert_eq!(snapshot(&window).version, undone.version);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);

            key(&window, VK_END.0, false, false);
            key(&window, VK_LEFT.0, false, false);
            key(&window, VK_LEFT.0, false, true);
            let before_modal = snapshot(&window);
            assert_eq!(before_modal.selection, before.selection);
            dispatch_tsf_updates(&window);
            DIALOGS.set(0);
            INJECT_PENDING.set(true);
            CONSUMED_UPDATE.set(false);
            let timer = unsafe { SetTimer(Some(hwnd), 0x583, 20, Some(cancel_read_dialog)) };
            assert_ne!(timer, 0);
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ReadSelection as usize)), None); }
            unsafe { let _ = KillTimer(Some(hwnd), timer); }

            assert!(CONSUMED_UPDATE.get(), "the approval modal must consume the original TSF message");
            assert_eq!(DIALOGS.get(), 1, "pending input invalidates approval before result display");
            assert_eq!(snapshot(&window), before_modal);
            assert_eq!(encoded(), before_bytes);
            assert!(!state.document_read_input_ready());
            assert_eq!(dispatch_tsf_updates(&window), 1);
            let after_modal = snapshot(&window);
            assert_eq!(after_modal.text, "한🙂글나");
            assert_eq!(after_modal.selection, before_modal.selection);
            assert_eq!(after_modal.version.revision, before_modal.version.revision + 1);
            key(&window, b'Z' as u16, true, false);
            assert_eq!(encoded(), before_bytes);
            let undone = snapshot(&window);
            key(&window, b'Z' as u16, true, false);
            assert_eq!(snapshot(&window), undone);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    });
}
