use super::*;
use crate::agent_review::AgentEditError;
use crate::selection::Direction::{Left, Right};
use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt, path::Path};

const ORIGINAL: &str = "ABCDkeep";
const APPLIED: &str = "AI 제안을 본문에 적용했습니다.";
const BODY: Paragraph = Paragraph { section: 0, index: 0 };

fn saved_body(path: &Path) -> String {
    let mut editor = jueony_editor_native::open();
    let version = editor.open_document(&std::fs::read(path).unwrap()).unwrap();
    editor.paragraph(version, BODY).unwrap().to_owned()
}

fn assert_view(state: &WindowState, expected: &str) {
    let preview = state.preview.borrow();
    let snapshot = preview.text_snapshot().unwrap();
    assert_eq!(snapshot.text, expected);
    assert!(expected.is_char_boundary(snapshot.caret));
    assert_eq!(snapshot.anchor, None);
}

fn assert_fresh_context(state: &WindowState, paragraph: &str, selected: &str) {
    let mut preview = state.preview.borrow_mut();
    for _ in paragraph.chars() { preview.move_horizontal(Left, false); }
    for _ in selected.chars() { preview.move_horizontal(Right, true); }
    let fresh = preview.capture_agent_tool_review(None).unwrap();
    assert_eq!(fresh.selected_text(), selected);
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_agent_receipt_history_and_save() {
    on_test_desktop("AgentReceiptHistory", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let authored = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: ORIGINAL,
        }).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(authored, format).unwrap();
            for scenario in ["single", "batch", "invalid-second", "apply-failure"] {
                let input = scratch.path().join(format!("{scenario}.{extension}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let single = scenario == "single";
                let version = {
                    let mut preview = state.preview.borrow_mut();
                    for _ in 0..4 { preview.move_horizontal(Right, true); }
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!((snapshot.text, snapshot.anchor, snapshot.caret), (ORIGINAL, Some(0), 4));
                    assert!(!preview.has_unsaved_changes());
                    snapshot.version
                };
                let slots = (!single).then(|| vec![
                    TextRange { paragraph: BODY, bytes: 0..2 },
                    TextRange { paragraph: BODY, bytes: 2..4 },
                ]);
                let review = state.preview.borrow().capture_agent_tool_review(slots).unwrap();
                assert_eq!(review.selected_text(), "ABCD");
                let call = |slot: usize, replacement: &str| AgentToolCall {
                    id: format!("receipt_{slot}"), name: REPLACE_BODY_TOOL.into(), slot, replacement: replacement.into(),
                };
                let calls = if single { vec![call(0, "승인")] }
                else { vec![call(0, "승인"), call(if scenario == "invalid-second" { 2 } else { 1 }, "적용")] };
                let confirm = scenario != "invalid-second";
                REVIEW_ACTION.set(Some((confirm, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                state.review_agent_tools(owner, review, calls);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), confirm);
                assert_eq!(state.model_session.has_review(), confirm);
                assert!(state.preview.borrow().is_current_version(version));
                assert_ne!(state.preview.borrow().notice(), Some(APPLIED));
                let mut message = MSG::default();
                let queued = unsafe {
                    PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool();
                assert_eq!(queued, confirm);
                if scenario == "apply-failure" {
                    let lock = OpenOptions::new().read(true).share_mode(0).open(&input).unwrap();
                    unsafe { DispatchMessageW(&message); }
                    let expected = AgentEditError::SourceUnavailable.to_string();
                    assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()));
                    drop(lock);
                }
                if matches!(scenario, "invalid-second" | "apply-failure") {
                    assert!(!state.model_session.has_review());
                    assert!(state.preview.borrow().is_current_version(version));
                    for action in [MenuCommand::Undo, MenuCommand::Redo] {
                        menu(owner, action);
                        assert!(state.preview.borrow().is_current_version(version));
                    }
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    assert_eq!(std::fs::read(&input).unwrap(), bytes);
                    println!("{extension}/{scenario}: rejected without receipt or history");
                    continue;
                }

                unsafe { DispatchMessageW(&message); }
                let changed = if single { "승인keep" } else { "승인적용keep" };
                assert_view(state, changed);
                assert_eq!(state.preview.borrow().notice(), Some(APPLIED));
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().version.revision, version.revision + 1);
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&input).unwrap(), bytes);

                menu(owner, MenuCommand::Undo);
                assert_view(state, ORIGINAL);
                assert_ne!(state.preview.borrow().notice(), Some(APPLIED));
                unsafe { DispatchMessageW(&message); }
                assert_view(state, ORIGINAL);
                assert_ne!(state.preview.borrow().notice(), Some(APPLIED));
                menu(owner, MenuCommand::Undo);
                assert_view(state, ORIGINAL);
                menu(owner, MenuCommand::Redo);
                assert_view(state, changed);
                assert_ne!(state.preview.borrow().notice(), Some(APPLIED));
                menu(owner, MenuCommand::Save);
                assert_eq!(saved_body(&input), changed);

                menu(owner, MenuCommand::Undo);
                assert_view(state, ORIGINAL);
                assert_eq!(saved_body(&input), changed);
                assert!(state.preview.borrow().has_unsaved_changes());
                menu(owner, MenuCommand::Save);
                assert_eq!(saved_body(&input), ORIGINAL);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_fresh_context(state, ORIGINAL, "ABCD");

                menu(owner, MenuCommand::Redo);
                assert_view(state, changed);
                assert_ne!(state.preview.borrow().notice(), Some(APPLIED));
                assert_eq!(saved_body(&input), ORIGINAL);
                assert!(state.preview.borrow().has_unsaved_changes());
                menu(owner, MenuCommand::Save);
                assert_eq!(saved_body(&input), changed);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_ne!(state.preview.borrow().notice(), Some(APPLIED));

                assert_fresh_context(state, changed, if single { "승인" } else { "승인적용" });
                println!("{extension}/{scenario}: one revision, undo, redo, save and fresh context");
            }
        }
        FIXTURE.take();
    });
}
