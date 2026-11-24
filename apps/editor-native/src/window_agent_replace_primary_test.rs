use super::*;
use crate::agent_review::{ReplacePrimaryCall, split_primary_fixture};
use crate::window::window_tabs_test::click_table_cell;
use jueony_editor_native::CellParagraph;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_replace_primary_wire_test.rs"]
mod wire_test;

#[test]
fn native_agent_replace_primary_roundtrip() {
    window_tabs_test::on_worker_desktop("native_agent_replace_primary_roundtrip", || {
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
            for case in ["wrong-slot", "batch", "control", "same", "unconfirmed", "decline", "stale", "stale-tab", "apply"] {
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                click_table_cell(&window, 1, 0, false);
                assert!(state.preview.borrow().capture_agent_replace_primary(1, 0..3).is_err());
                click_table_cell(&window, 0, 0, true);
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let original = stamp();
                assert!(state.preview.borrow().capture_agent_replace_primary(1, 1..3).is_err());
                assert!(state.preview.borrow().capture_agent_replace_primary(2, 0..3).is_err());
                let target = state.preview.borrow().capture_agent_replace_primary(1, 0..3).unwrap();
                let call = |slot, replacement: &str| ReplacePrimaryCall { slot, replacement: replacement.into() };
                let calls = match case {
                    "wrong-slot" => vec![call(1, "첫")],
                    "batch" => vec![call(0, "첫"), call(0, "셋")],
                    "control" => vec![call(0, "첫\n줄")],
                    "same" => vec![call(0, "둘")],
                    _ => vec![call(0, "첫")],
                };
                if case == "unconfirmed" {
                    let (id, _) = state.model_session.prepare_replace_primary(&state.preview.borrow(), target, &calls).unwrap();
                    unsafe { SendMessageW(owner, AGENT_APPLY_MESSAGE, Some(WPARAM(id)), None); }
                    assert_eq!(stamp(), original);
                    state.cancel_agent_review();
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    continue;
                }
                let visible = matches!(case, "decline" | "stale" | "stale-tab" | "apply");
                REVIEW_ACTION.set(Some((case != "decline", Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                state.review_agent_replace_primary(owner, target, &calls);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), visible);
                if visible {
                    let [_, before, after] = OBSERVED.take().unwrap();
                    let location = "1쪽 · 1행 1열 · 병합 주 셀 2번째 문단 · UTF-8 0–3";
                    assert_eq!(before, format!("{location}\r\n둘"));
                    assert_eq!(after, format!("{location}\r\n첫"));
                }
                assert_eq!(stamp(), original);
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(case, "stale" | "stale-tab" | "apply"));
                if case == "stale" { click_table_cell(&window, 1, 0, false); }
                if case == "stale-tab" {
                    let original_tab = state.active_document_tab();
                    let other = scratch.path().join(format!("other-tab.{ext}"));
                    std::fs::write(&other, &bytes).unwrap();
                    assert!(state.create_document_tab(owner, Some(other.clone())));
                    assert_ne!(state.active_document_tab(), original_tab);
                    // Recreate the same visible merged-cell selection in the new document.
                    click_table_cell(&window, 0, 0, true);
                    let other_version = stamp();
                    unsafe { DispatchMessageW(&msg); }
                    assert!(!state.model_session.has_review());
                    assert_eq!(stamp(), other_version);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), other_version);
                    assert_eq!(std::fs::read(&other).unwrap(), bytes);
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    println!("{ext}/{case}: verified");
                    continue;
                }
                if queued { unsafe { DispatchMessageW(&msg); } }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                if case == "apply" {
                    assert_eq!(stamp().revision, original.revision + 1);
                    let output = scratch.path().join(format!("edited.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let saved = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.merged_primary_paragraph(saved, primary), Ok("주 셀"));
                    assert_eq!(reopened.merged_primary_paragraph(saved, CellParagraph { paragraph: 1, ..primary }), Ok("첫째"));
                    assert_eq!(reopened.cell_paragraph(saved, CellParagraph { row: 1, ..primary }), Ok("이웃"));
                    assert_eq!(reopened.page_layout(saved, 0..1).unwrap().pages[0].merged_cells.len(), 1);
                    menu(owner, MenuCommand::Undo);
                    let restored = scratch.path().join(format!("undo.{ext}"));
                    state.preview.borrow_mut().save_new_file(restored.clone()).unwrap();
                    let saved = reopened.open_file(restored).unwrap();
                    assert_eq!(reopened.merged_primary_paragraph(saved, CellParagraph { paragraph: 1, ..primary }), Ok("둘째"));
                    let undone = stamp();
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), undone);
                } else {
                    assert_eq!(stamp(), original);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(stamp(), original);
                }
                println!("{ext}/{case}: verified");
            }
        }
    });
}
