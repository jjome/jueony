use super::*;
use windows::{Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW}, core::w};

thread_local! {
    static CASE: Cell<&'static str> = const { Cell::new("") };
    static STEPS: Cell<usize> = const { Cell::new(0) };
}

unsafe extern "system" fn drive_candidates(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title[..len]);
    let case = CASE.get();
    let command = if title.starts_with("AI 본문 후보 검토 ") {
        STEPS.set(STEPS.get() + 1);
        if case == "cancel" { IDCANCEL } else { IDOK }
    } else if title == "AI 본문 후보 선택" {
        if unsafe { SetDlgItemTextW(dialog, 610, w!("2")) }.is_err() { return; }
        IDOK
    } else if title == "AI 본문 변경 확인" {
        STEPS.set(STEPS.get() + 10);
        if case == "decline" { IDCANCEL } else { IDOK }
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
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "ABCD",
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            for case in ["cancel", "decline", "stale", "apply-two", "apply-three"] {
                let input = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                select_fixture_body(state);
                let snapshot = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                let mut candidates = vec!["첫 후보".into(), "둘째 후보".into()];
                if case == "apply-three" { candidates.push("셋째 후보".into()); }
                CASE.set(case);
                STEPS.set(0);
                let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_candidates)) };
                assert_ne!(timer, 0);
                state.review_local_body_candidates(owner, &candidates);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let apply = case.starts_with("apply");
                assert_eq!(STEPS.get(), if case == "cancel" { 1 } else { candidates.len() + 10 });
                assert_eq!(snapshot(), "ABCD");
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, apply || case == "stale");
                if case == "stale" {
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
        }
    });
}
