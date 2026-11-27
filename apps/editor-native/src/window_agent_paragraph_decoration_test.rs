use super::{MenuCommand, Window, on_test_desktop, window_agent_review::AGENT_APPLY_MESSAGE};
use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, TextPosition, open};
use crate::agent_review::paragraph_decoration::ParagraphDecoration;
use jueony_editor_native::view_preferences::StoredBodySelection;
use std::{cell::{Cell, RefCell}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, WPARAM},
        UI::WindowsAndMessaging::{
            DispatchMessageW, GW_ENABLEDPOPUP, GW_OWNER, GetDlgItemTextW, GetWindow,
            GetWindowTextW, IDCANCEL, IDOK, KillTimer, MSG, PM_REMOVE, PeekMessageW,
            PostQuitMessage, SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW, SetTimer,
            ShowWindow, WM_CLOSE, WM_COMMAND,
        },
    },
    core::{BOOL, w},
};

const INPUT: &str = "문단 단색 배경 검토";
const BORDER_INPUT: &str = "문단 실선 테두리 검토";
const APPROVAL: &str = "AI 본문 변경 확인";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action { CancelInput, InvalidInput, CancelApproval, ApproveThenMove, Approve }

thread_local! {
    static DRIVE: Cell<Option<(Action, Instant)>> = const { Cell::new(None) };
    static OBSERVED: RefCell<Vec<(String, String, String)>> = const { RefCell::new(Vec::new()) };
}

fn text(dialog: HWND, control: i32) -> String {
    let mut units = [0u16; 512];
    let length = unsafe { GetDlgItemTextW(dialog, control, &mut units) } as usize;
    String::from_utf16_lossy(&units[..length])
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((action, deadline)) = DRIVE.get() else { return };
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| {
        popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner)
    });
    if let Some(dialog) = popup {
        let mut title = [0u16; 96];
        let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
        let title = String::from_utf16_lossy(&title[..length]);
        if title == INPUT || title == BORDER_INPUT {
            OBSERVED.with_borrow_mut(|seen| seen.push((title, text(dialog, 610), String::new())));
            if action == Action::CancelInput {
                unsafe { let _ = KillTimer(Some(owner), timer); }
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
            } else {
                let color = if action == Action::InvalidInput { w!("#12345G") } else { w!("#123456") };
                if unsafe { SetDlgItemTextW(dialog, 610, color) }.is_ok() {
                    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
                }
            }
            return;
        }
        if title == APPROVAL {
            OBSERVED.with_borrow_mut(|seen| seen.push((title, text(dialog, 108), text(dialog, 109))));
            let command = if matches!(action, Action::Approve | Action::ApproveThenMove) { IDOK } else { IDCANCEL };
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
            }
            return;
        }
    }
    if Instant::now() >= deadline {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(dialog) = popup {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
    }
}

fn menu(owner: HWND, command: MenuCommand) {
    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None); }
}

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn native_a016_paragraph_decoration_from_menu_to_undo() {
    on_test_desktop("A016ParagraphDecoration", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as _)) }.as_bool());
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        assert_eq!(MenuCommand::AgentParagraphBackground as usize, 1678);
        assert_eq!(MenuCommand::AgentParagraphBorder as usize, 1679);

        let first = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { index: 1, ..first };
        let caret = TextPosition { paragraph: first, byte: 0 };
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let fixture = seed.paste_body(blank, caret, caret, "첫 문단🙂\n이웃 문단").unwrap().version;
        let baseline = seed.encode_document(fixture, DocumentFormat::Hwpx).unwrap();
        let wanted = [0x12, 0x34, 0x56];
        let preserved = [22, 48, 80];
        let scratch = tempfile::tempdir().unwrap();
        for (command, kind, title) in [
            (MenuCommand::AgentParagraphBackground, ParagraphDecoration::Background, INPUT),
            (MenuCommand::AgentParagraphBorder, ParagraphDecoration::Border, BORDER_INPUT),
        ] {
            let border = matches!(kind, ParagraphDecoration::Border);
            let fixture = seed.open_document(&baseline).unwrap();
            let sample = if border {
                seed.set_paragraph_solid_background(fixture, first, preserved).unwrap()
            } else {
                seed.set_paragraph_solid_border(fixture, first, preserved).unwrap()
            };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let bytes = seed.encode_document(sample, format).unwrap();
                let path = scratch.path().join(format!("source-{}.{ext}",command as usize));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = || state.preview.borrow().document_version();
                let before = version();
                let old = state.preview.borrow().paragraph_decoration_target(border).unwrap().1;
                let neighbor_color = kind.read(&seed, sample, neighbor).unwrap();
                let mut queued_message = MSG::default();
                for action in [Action::CancelInput, Action::InvalidInput, Action::CancelApproval, Action::ApproveThenMove, Action::Approve] {
                    DRIVE.set(Some((action, Instant::now() + Duration::from_secs(4))));
                    let timer = unsafe { SetTimer(Some(owner), 1676, 25, Some(drive)) };
                    assert_ne!(timer, 0);
                    menu(owner, command);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    DRIVE.take();
                    let seen = OBSERVED.take();
                    assert_eq!(seen.first().map(|entry| entry.0.as_str()), Some(title), "{ext} {action:?}");
                    assert!(seen[0].1.is_empty());
                    let input_only = matches!(action, Action::CancelInput | Action::InvalidInput);
                    assert_eq!(seen.len(), if input_only { 1 } else { 2 });
                    if !input_only {
                        assert_eq!(seen[1].0, APPROVAL);
                        assert!(seen[1].1.contains("구역 1 · 문단 1") && seen[1].1.contains("없음"));
                        assert!(seen[1].2.contains("#123456"));
                    }
                    assert_eq!(version(), before);
                    let queued = unsafe { PeekMessageW(&mut queued_message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(queued, matches!(action, Action::Approve | Action::ApproveThenMove));
                    if action == Action::InvalidInput {
                        assert_eq!(state.preview.borrow().notice(), Some("색상을 #RRGGBB 형식으로 입력하세요."));
                        assert_eq!(state.preview.borrow().paragraph_decoration_target(border).unwrap(), (first, old));
                        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                    }
                    if action == Action::ApproveThenMove {
                        let (fingerprint, original_selection) = {
                            let mut preview = state.preview.borrow_mut();
                            let (_, fingerprint) = preview.view_source().unwrap();
                            let original = preview.capture_view_selection(fingerprint).unwrap();
                            let next = TextPosition { paragraph: neighbor, byte: 0 };
                            let selection = StoredBodySelection::capture(fingerprint, next, next,
                                |paragraph| seed.paragraph(sample, paragraph).ok()).unwrap();
                            preview.restore_view_selection(fingerprint, selection);
                            assert_eq!(preview.paragraph_decoration_target(border).unwrap(), (neighbor, neighbor_color));
                            (fingerprint, original)
                        };
                        unsafe { DispatchMessageW(&queued_message); }
                        assert_eq!(version(), before);
                        let mut preview = state.preview.borrow_mut();
                        assert_eq!(preview.paragraph_decoration_target(border).unwrap(), (neighbor, neighbor_color));
                        assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                        preview.restore_view_selection(fingerprint, original_selection);
                        assert_eq!(preview.paragraph_decoration_target(border).unwrap(), (first, old));
                    }
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
                unsafe { DispatchMessageW(&queued_message); DispatchMessageW(&queued_message); }
                assert_eq!(version().revision, before.revision + 1);
                assert_eq!(state.preview.borrow().paragraph_decoration_target(border).unwrap().1, Some(wanted));
                let output = scratch.path().join(format!("approved-{}.{ext}",command as usize));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reopen = open();
                let saved = reopen.open_file(output).unwrap();
                assert_eq!(kind.read(&reopen, saved, first), Ok(Some(wanted)));
                assert_eq!(kind.read(&reopen, saved, neighbor), Ok(neighbor_color));
                assert_eq!(kind.other().read(&reopen, saved, first), Ok(Some(preserved)));
                assert_eq!(reopen.paragraph(saved, first), Ok("첫 문단🙂"));
                assert_eq!(reopen.paragraph(saved, neighbor), Ok("이웃 문단"));
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().paragraph_decoration_target(border).unwrap().1, old);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(path).unwrap(), bytes);
                println!("{ext}: {} invalid color, cancel, stale target, fresh approval, save/reopen and one Undo", command as usize);
            }
        }
    });
}
