use super::*;
use crate::agent_review::RenameBookmarkCall;

const NEW: &str = "새 이름";
const OTHER: &str = "다른 책갈피";

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_bookmark_rename_wire_test.rs"]
mod wire_test;

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_agent_point_bookmark_rename_approval() {
    on_test_desktop("AgentBookmarkRename", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut source = jueony_editor_native::open();
        let blank = source.create_document().unwrap();
        let body = source.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT,
        }).unwrap();
        let split = source.split_paragraph(body, TextPosition { paragraph: BODY, byte: BODY_TEXT.len() }).unwrap();
        let next = Paragraph { section: 0, index: 1 };
        let body = source.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: next, bytes: 0..0 }, replacement: "별도 문단",
        }).unwrap();
        let first = source.add_body_bookmark(body, AT, NAME).unwrap();
        let authored = source.add_body_bookmark(first.version, TextPosition { paragraph: next, byte: 0 }, OTHER).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = source.encode_document(authored.version, format).unwrap();
            for scenario in ["same", "duplicate", "slot", "miss", "cancel", "caret", "tab", "old-name", "apply"] {
                let input = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&input, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                if scenario == "miss" {
                    assert!(state.preview.borrow().capture_agent_bookmark_rename().is_err());
                    continue;
                }
                state.preview.borrow_mut().move_horizontal(Right, false);
                let (version, previous) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                assert_eq!((previous.position, previous.name.as_str()), (AT, NAME));
                let target = state.preview.borrow().capture_agent_bookmark_rename().unwrap();
                let name = match scenario { "same" => NAME, "duplicate" => OTHER, _ => NEW };
                let visible = !matches!(scenario, "same" | "duplicate" | "slot");
                REVIEW_ACTION.set(Some((visible && scenario != "cancel", Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                state.review_agent_bookmark_rename(owner, target, vec![RenameBookmarkCall {
                    slot: usize::from(scenario == "slot"), name: name.into(),
                }]);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                if visible {
                    let [title, before, after] = OBSERVED.take().unwrap();
                    let location = "본문 · 구역 1 · 문단 1 · UTF-8 위치 3";
                    assert_eq!(title, "AI 본문 변경 확인");
                    assert_eq!(before, format!("{location}\r\n기존 점 책갈피: {NAME}"));
                    assert_eq!(after, format!("{location}\r\n점 책갈피 이름 변경: {NEW}"));
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut msg = MSG::default();
                let queued = unsafe {
                    PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool();
                assert_eq!(queued, visible && scenario != "cancel");
                match scenario {
                    "caret" => state.preview.borrow_mut().move_horizontal(Left, false),
                    "tab" => {
                        let other = scratch.path().join(format!("other.{ext}"));
                        std::fs::write(&other, &original).unwrap();
                        assert!(state.create_document_tab(owner, Some(other)));
                        state.preview.borrow_mut().move_horizontal(Right, false);
                    }
                    "old-name" => {
                        let mut preview = state.preview.borrow_mut();
                        let owner = preview.bookmark_navigation_owner();
                        assert!(preview.rename_body_bookmark(owner, previous.clone(), "수동 이름").unwrap());
                    }
                    _ => {}
                }
                if queued { unsafe { DispatchMessageW(&msg); } }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&input).unwrap(), original);
                if scenario == "apply" {
                    assert_eq!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                    let (updated, renamed) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                    assert_eq!(updated.revision, version.revision + 1);
                    assert_eq!((renamed.position, renamed.address, renamed.name.as_str()), (AT, previous.address, NEW));
                    menu(owner, MenuCommand::Save);
                    let mut saved = jueony_editor_native::open();
                    let saved_version = saved.open_document(&std::fs::read(&input).unwrap()).unwrap();
                    let bookmarks = saved.body_bookmarks(saved_version).unwrap();
                    assert_eq!(bookmarks[0], renamed);
                    assert_eq!(bookmarks[1].name, OTHER);
                    assert_eq!(saved.paragraph(saved_version, BODY).unwrap(), BODY_TEXT);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                    let undone = state.preview.borrow().text_snapshot().unwrap().version;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone));
                    menu(owner, MenuCommand::Save);
                    let saved_version = saved.open_document(&std::fs::read(&input).unwrap()).unwrap();
                    assert_eq!(saved.body_bookmarks(saved_version).unwrap()[0], previous);
                } else {
                    assert_ne!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                    match scenario {
                        "old-name" => {
                            assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1.name, "수동 이름");
                            menu(owner, MenuCommand::Undo);
                        }
                        "tab" => {
                            assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                            state.cycle_document_tab(owner, true);
                        }
                        "caret" => state.preview.borrow_mut().move_horizontal(Right, false),
                        _ => assert!(state.preview.borrow().is_current_version(version)),
                    }
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                }
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}
