use super::*;

#[test]
fn a021_regular_ai_menu_reviews_local_story_creation() {
    window_tabs_test::on_worker_desktop("a021_regular_ai_menu_reviews_local_story_creation", || {
        use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument};
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let start = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: rhwp_wrap::TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecond",
        }).unwrap();
        seed.insert_section_break(rhwp_wrap::TextPosition { paragraph: start, byte: 5 }).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
        for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            for (kind, command) in [(HeaderFooterKind::Header, MenuCommand::AgentCreateHeader),
                (HeaderFooterKind::Footer, MenuCommand::AgentCreateFooter)] {
                let path = scratch.path().join(format!("source-{kind:?}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(owner, path.clone());
                unsafe {
                    let _ = SetActiveWindow(owner);
                    let _ = SetFocus(Some(owner));
                }
                state.navigate_document_page(owner, PageDirection::Next);
                {
                    let mut preview = state.preview.borrow_mut();
                    preview.return_from_story(at);
                    state.sync_active_tsf(&mut preview);
                }
                let (before, _) = state.preview.borrow().body_insertion().unwrap();
                for case in ["cancel", "stale", "apply"] {
                    REVIEW_ACTION.set(Some((case != "cancel", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                    assert_ne!(timer, 0);
                    menu(owner, command);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(REVIEW_ACTION.take().is_none());
                    assert!(!state.model_session.has_request());
                    assert_eq!(unsafe { GetFocus() }, owner);
                    assert!(state.preview.borrow().is_current_version(before));
                    let mut queued = MSG::default();
                    let has_apply = unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                    assert_eq!(has_apply, case != "cancel");
                    if case == "stale" { state.navigate_document_page(owner, PageDirection::Previous); }
                    if has_apply { unsafe { DispatchMessageW(&queued); } }
                    if case == "stale" { state.navigate_document_page(owner, PageDirection::Next); }
                    let (version, caret) = state.preview.borrow().body_insertion().unwrap();
                    assert_eq!(version.revision, before.revision + u64::from(case == "apply"));
                    assert_eq!(caret, at);
                }
                let copy = scratch.path().join(format!("copy-{kind:?}.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(copy).unwrap();
                let created = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
                assert_eq!(created.anchor.section, 1);
                assert_eq!(reader.header_footer_text(saved, created), Ok(""));
                assert!(reader.header_footers(saved, 0).unwrap().is_empty());
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().header_footer_for_edit(kind).unwrap().is_none());
                let (undone, _) = state.preview.borrow().body_insertion().unwrap();
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(undone));
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
    });
}
