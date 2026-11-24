use super::*;
use crate::agent_review::DeleteBookmarkCall;

#[path = "window_agent_replace_primary_test.rs"]
mod replace_primary_test;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_split_primary_wire_test.rs"]
mod split_wire_test;

#[test]
fn native_agent_split_primary_approval_preserves_both_formats() {
    use crate::agent_review::{SplitPrimaryCall, split_primary_fixture};
    use crate::window::window_tabs_test::click_table_cell;
    use jueony_editor_native::CellParagraph;

    window_tabs_test::on_worker_desktop("native_agent_split_primary_approval_preserves_both_formats", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (source, merged, primary) = split_primary_fixture();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = source.encode_document(merged, format).unwrap();
            for scenario in ["slot", "batch", "unconfirmed", "cancel", "selection", "tab", "revision", "source", "apply"] {
                let input = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                click_table_cell(&window, 1, 0, false);
                assert!(state.preview.borrow().capture_agent_split_primary().is_err());
                click_table_cell(&window, 0, 0, true);
                let version = stamp();
                let target = state.preview.borrow().capture_agent_split_primary().unwrap();
                let single = [SplitPrimaryCall { slot: 0 }];
                if scenario == "unconfirmed" {
                    let (id, _) = state.model_session.prepare_split_primary(&state.preview.borrow(), target, &single).unwrap();
                    unsafe { SendMessageW(owner, AGENT_APPLY_MESSAGE, Some(WPARAM(id)), None); }
                    assert!(state.model_session.is_review(id));
                    assert_eq!(stamp(), version);
                    state.cancel_agent_review();
                    continue;
                }
                let multiple = [SplitPrimaryCall { slot: 0 }, SplitPrimaryCall { slot: 0 }];
                let wrong = [SplitPrimaryCall { slot: 1 }];
                let calls: &[SplitPrimaryCall] = match scenario { "slot" => &wrong, "batch" => &multiple, _ => &single };
                let visible = !matches!(scenario, "slot" | "batch");
                REVIEW_ACTION.set(Some((scenario != "cancel", Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                state.review_agent_split_primary(owner, target, calls);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                if visible {
                    let [title, before, after] = OBSERVED.take().unwrap();
                    assert_eq!(title, "AI 본문 변경 확인");
                    assert!(before.contains("1행 1열"));
                    assert!(after.contains("주 셀"));
                }
                assert_eq!(stamp(), version);
                let mut message = MSG::default();
                let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, visible && scenario != "cancel");
                let mut expected_disk = bytes.clone();
                match scenario {
                    "selection" => click_table_cell(&window, 1, 0, false),
                    "tab" => {
                        let other = scratch.path().join(format!("other.{ext}"));
                        std::fs::write(&other, &bytes).unwrap();
                        assert!(state.create_document_tab(owner, Some(other)));
                        click_table_cell(&window, 0, 0, true);
                    }
                    "revision" => state.preview.borrow_mut().edit_table_span(true),
                    "source" => {
                        expected_disk.push(0);
                        std::fs::write(&input, &expected_disk).unwrap();
                    }
                    _ => {}
                }
                let before_apply = stamp();
                if queued { unsafe { DispatchMessageW(&message); } }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&input).unwrap(), expected_disk);
                if scenario != "apply" {
                    assert_eq!(stamp(), before_apply);
                    continue;
                }
                assert_eq!(stamp().revision, version.revision + 1, "{:?}", state.preview.borrow().notice());
                assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 4);
                let output = scratch.path().join(format!("split.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reopened = jueony_editor_native::open();
                let saved = reopened.open_file(output).unwrap();
                assert_eq!(reopened.cell_paragraph(saved, primary), Ok("주 셀"));
                assert_eq!(reopened.cell_paragraph(saved, CellParagraph { paragraph: 1, ..primary }), Ok("둘째"));
                assert_eq!(reopened.cell_paragraph(saved, CellParagraph { row: 1, ..primary }), Ok("이웃"));
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().page().unwrap().merged_cells.len(), 1);
                let undone = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
            }
        }
    });
}

const NEXT: Paragraph = Paragraph { section: 0, index: 1 };
const OTHER_AT: TextPosition = TextPosition { paragraph: NEXT, byte: 3 };
const OTHER_NAME: &str = "이웃 책갈피";
const NEXT_TEXT: &str = "옆😀문단";

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_bookmark_delete_wire_test.rs"]
mod wire_test;

#[test]
fn native_agent_point_bookmark_delete_approval() {
    window_tabs_test::on_worker_desktop("native_agent_point_bookmark_delete_approval", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let mut source = jueony_editor_native::open();
        let blank = source.create_document().unwrap();
        let body = source.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT,
        }).unwrap();
        let split = source.split_paragraph(body, TextPosition { paragraph: BODY, byte: BODY_TEXT.len() }).unwrap();
        let body = source.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: NEXT, bytes: 0..0 }, replacement: NEXT_TEXT,
        }).unwrap();
        let first = source.add_body_bookmark(body, AT, NAME).unwrap();
        let authored = source.add_body_bookmark(first.version, OTHER_AT, OTHER_NAME).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = source.encode_document(authored.version, format).unwrap();
            let original_path = scratch.path().join(format!("original.{ext}"));
            std::fs::write(&original_path, &original).unwrap();
            let mut reopener = jueony_editor_native::open();
            let original_version = reopener.open_file(original_path.clone()).unwrap();
            let expected = reopener.body_bookmarks(original_version).unwrap();
            for scenario in ["slot", "batch", "unconfirmed", "cancel", "other-target", "tab", "revision", "apply"] {
                let input = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::copy(&original_path, &input).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                assert!(state.preview.borrow().capture_agent_bookmark_delete().is_err());
                state.preview.borrow_mut().return_from_story(AT);
                let (version, previous) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                assert_eq!(previous, expected[0]);
                let target = state.preview.borrow().capture_agent_bookmark_delete().unwrap();
                if scenario == "unconfirmed" {
                    let (id, _) = state.model_session.prepare_bookmark_delete(
                        &state.preview.borrow(), target, vec![DeleteBookmarkCall { slot: 0 }],
                    ).unwrap();
                    unsafe { SendMessageW(owner, AGENT_APPLY_MESSAGE, Some(WPARAM(id)), None); }
                    assert!(state.model_session.is_review(id));
                    assert!(state.preview.borrow().is_current_version(version));
                    assert_eq!(std::fs::read(&input).unwrap(), original);
                    state.cancel_agent_review();
                    continue;
                }
                let calls = match scenario {
                    "slot" => vec![DeleteBookmarkCall { slot: 1 }],
                    "batch" => vec![DeleteBookmarkCall { slot: 0 }, DeleteBookmarkCall { slot: 0 }],
                    _ => vec![DeleteBookmarkCall { slot: 0 }],
                };
                let visible = !matches!(scenario, "slot" | "batch");
                REVIEW_ACTION.set(Some((visible && scenario != "cancel", Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                state.review_agent_bookmark_delete(owner, target, calls);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                if visible {
                    let [title, before, after] = OBSERVED.take().unwrap();
                    let location = "본문 · 구역 1 · 문단 1 · UTF-8 위치 3";
                    assert_eq!(title, "AI 본문 변경 확인");
                    assert_eq!(before, format!("{location}\r\n기존 점 책갈피: {NAME}"));
                    assert_eq!(after, format!("{location}\r\n점 책갈피 삭제: {NAME}"));
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut message = MSG::default();
                let queued = unsafe {
                    PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                }.as_bool();
                assert_eq!(queued, visible && scenario != "cancel");
                match scenario {
                    "other-target" => state.preview.borrow_mut().return_from_story(OTHER_AT),
                    "tab" => {
                        let other = scratch.path().join(format!("other.{ext}"));
                        std::fs::copy(&original_path, &other).unwrap();
                        assert!(state.create_document_tab(owner, Some(other)));
                        state.preview.borrow_mut().return_from_story(AT);
                    }
                    "revision" => {
                        let mut preview = state.preview.borrow_mut();
                        let owner = preview.bookmark_navigation_owner();
                        assert!(preview.rename_body_bookmark(owner, previous.clone(), "수동 변경").unwrap());
                    }
                    _ => {}
                }
                if queued { unsafe { DispatchMessageW(&message); } }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&input).unwrap(), original);
                if scenario == "apply" {
                    let preview = state.preview.borrow();
                    let (updated, caret) = preview.body_insertion().unwrap();
                    assert_eq!((updated.revision, caret), (version.revision + 1, AT));
                    assert!(preview.body_bookmark_at_caret().unwrap().is_none());
                    drop(preview);
                    menu(owner, MenuCommand::Save);
                    let saved = reopener.open_file(input.clone()).unwrap();
                    assert_eq!(reopener.body_bookmarks(saved).unwrap(), expected[1..]);
                    assert_eq!(reopener.paragraph(saved, BODY).unwrap(), BODY_TEXT);
                    assert_eq!(reopener.paragraph(saved, NEXT).unwrap(), NEXT_TEXT);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                    let undone = state.preview.borrow().body_insertion().unwrap().0;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone));
                    menu(owner, MenuCommand::Save);
                    let reopened = reopener.open_file(input).unwrap();
                    assert_eq!(reopener.body_bookmarks(reopened).unwrap(), expected);
                } else {
                    if scenario == "revision" {
                        assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1.name, "수동 변경");
                        menu(owner, MenuCommand::Undo);
                    }
                    if scenario == "other-target" {
                        assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, expected[1]);
                    }
                    state.preview.borrow_mut().return_from_story(AT);
                    assert_eq!(state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1, previous);
                }
                assert_eq!(std::fs::read(&original_path).unwrap(), original);
                println!("{ext}/{scenario}: verified");
            }
        }
    });
}
