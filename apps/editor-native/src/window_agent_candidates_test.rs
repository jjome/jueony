use super::*;
use windows::{Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW}, core::w};

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_candidates_wire_test.rs"]
mod wire_test;

thread_local! {
    static CASE: Cell<&'static str> = const { Cell::new("") };
    static STEPS: Cell<usize> = const { Cell::new(0) };
    static DISPLAYED: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn drive_candidates(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title[..len]);
    let case = CASE.get();
    if title.starts_with("AI 본문 후보 검토 ") || title == "AI 본문 변경 확인" {
        let mut text = vec![0; 32768];
        let length = unsafe { GetDlgItemTextW(dialog, 109, &mut text) } as usize;
        DISPLAYED.with_borrow_mut(|seen| seen.push((title.clone(), String::from_utf16_lossy(&text[..length]))));
    }
    let command = if title.starts_with("AI 본문 후보 검토 ") {
        STEPS.set(STEPS.get() + 1);
        if case == "cancel" { IDCANCEL } else { IDOK }
    } else if title == "AI 본문 후보 선택" {
        if unsafe { SetDlgItemTextW(dialog, 610, w!("2")) }.is_err() { return; }
        IDOK
    } else if title == "AI 본문 변경 확인" {
        STEPS.set(STEPS.get() + 10);
        if matches!(case, "decline" | "converge-decline") { IDCANCEL } else { IDOK }
    } else {
        return;
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None); }
}

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn native_agent_local_candidate_review() {
    on_test_desktop("LocalAgentCandidates", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "ABCD",
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            for case in ["duplicate", "cancel", "decline", "stale", "foreign", "apply-two", "apply-three"] {
                let input = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                select_fixture_body(state);
                let snapshot = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                let mut candidates = vec!["첫 후보".into(), "둘째 후보".into()];
                if case == "apply-three" { candidates.push("한🙂".repeat(2048) + "끝"); }
                if case == "duplicate" { candidates[1] = candidates[0].clone(); }
                CASE.set(case);
                STEPS.set(0);
                DISPLAYED.with_borrow_mut(Vec::clear);
                let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_candidates)) };
                assert_ne!(timer, 0);
                state.review_local_body_candidates(owner, &candidates);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let apply = case.starts_with("apply");
                let inspected = match case { "duplicate" => 0, "cancel" => 1, _ => candidates.len() };
                assert_eq!(STEPS.get(), if inspected == candidates.len() { inspected + 10 } else { inspected });
                let displays = DISPLAYED.take();
                for (index, (title, text)) in displays.iter().take(inspected).enumerate() {
                    assert_eq!(title, &format!("AI 본문 후보 검토 {}/{}", index + 1, candidates.len()));
                    assert!(text.ends_with(&format!("\r\n{}", candidates[index])));
                }
                if inspected == candidates.len() {
                    assert!(displays.last().unwrap().1.ends_with("\r\n둘째 후보"));
                }
                if case == "duplicate" {
                    assert_eq!(state.preview.borrow().notice(), Some("같은 문구의 후보가 둘 이상 있습니다."));
                }
                assert_eq!(snapshot(), "ABCD");
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, apply || matches!(case, "stale" | "foreign"));
                if case == "foreign" {
                    let other = scratch.path().join(format!("other.{ext}"));
                    std::fs::write(&other, &bytes).unwrap();
                    assert!(state.create_document_tab(owner, Some(other.clone())));
                    select_fixture_body(state);
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(snapshot(), "ABCD");
                    assert_eq!(std::fs::read(other).unwrap(), bytes);
                    state.cycle_document_tab(owner, true);
                } else if case == "stale" {
                    unsafe {
                        SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1)));
                        DispatchMessageW(&msg);
                    }
                    assert_eq!(snapshot(), "X");
                } else if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(snapshot(), "둘째 후보");
                    let output = scratch.path().join(format!("saved-{case}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut saved = jueony_editor_native::open();
                    let version = saved.open_file(output).unwrap();
                    assert_eq!(saved.paragraph(version, paragraph), Ok("둘째 후보"));
                }
                if apply || case == "stale" { menu(owner, MenuCommand::Undo); }
                assert_eq!(snapshot(), "ABCD");
                let undone = state.preview.borrow().text_snapshot().unwrap().version;
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(undone));
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }
            let mut protected = jueony_editor_native::open();
            let base = protected.open_document(&bytes).unwrap();
            let table = protected.insert_table(base, jueony_editor_native::TextPosition { paragraph, byte: 0 }, 2, 2).unwrap();
            let protected_bytes = protected.encode_document(table, format).unwrap();
            let path = scratch.path().join(format!("protected.{ext}"));
            std::fs::write(&path, &protected_bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            crate::window::window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert!(state.preview.borrow().capture_agent_tool_review(None).is_err());
            let version = state.preview.borrow().page_with_version().unwrap().0;
            state.review_local_body_candidates(owner, &["하나".into(), "둘".into()]);
            assert!(!state.model_session.has_review());
            assert!(state.preview.borrow().is_current_version(version));
            assert_eq!(std::fs::read(path).unwrap(), protected_bytes);
        }
    });
}
