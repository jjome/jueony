use super::*;

#[test]
fn a022_regular_ai_menu_deletes_only_the_confirmed_direct_story() {
    window_tabs_test::on_worker_desktop("a022_regular_ai_menu_deletes_only_the_confirmed_direct_story", || {
        let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(fixture).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = reader.encode_document(seed, format).unwrap();
            let source = reader.open_document(&bytes).unwrap();
            for (kind, other, command) in [
                (HeaderFooterKind::Header, HeaderFooterKind::Footer, MenuCommand::AgentDeleteHeader),
                (HeaderFooterKind::Footer, HeaderFooterKind::Header, MenuCommand::AgentDeleteFooter),
            ] {
                let path = scratch.path().join(format!("source-{kind:?}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(owner, path.clone());
                unsafe {
                    let _ = SetActiveWindow(owner);
                    let _ = SetFocus(Some(owner));
                }
                let tab = state.active_document_tab().unwrap();
                let target = reader.direct_page_header_footer(source, 0, kind).unwrap().unwrap();
                let neighbor = reader.direct_page_header_footer(source, 0, other).unwrap().unwrap();
                let original = reader.header_footer_text(source, target).unwrap().to_owned();
                let (_, review) = state.preview.borrow().prepare_header_footer_deletion(tab, kind).unwrap();
                assert!(review.before.ends_with(&original));
                assert!(review.after.contains("이 선언을 이어받는 쪽의 표시도 바뀔 수 있습니다."));
                let (before, at) = state.preview.borrow().body_insertion().unwrap();
                let other_section = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
                state.preview.borrow_mut().return_from_story(other_section);
                assert_eq!(state.preview.borrow().page().unwrap().index, 0);
                assert_eq!(state.preview.borrow().prepare_header_footer_deletion(tab, kind).err(), Some(DocumentError::StaleVersion));
                {
                    let mut preview = state.preview.borrow_mut();
                    preview.return_from_story(at);
                    state.sync_active_tsf(&mut preview);
                }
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
                    if case == "stale" {
                        state.navigate_document_page(owner, PageDirection::Next);
                        assert!(state.preview.borrow().prepare_header_footer_deletion(tab, kind).is_err());
                    }
                    if has_apply { unsafe { DispatchMessageW(&queued); } }
                    if case == "stale" { state.navigate_document_page(owner, PageDirection::Previous); }
                    let (version, caret) = state.preview.borrow().body_insertion().unwrap();
                    assert_eq!(version.revision, before.revision + u64::from(case == "apply"));
                    assert_eq!(caret, at);
                }
                let copy = scratch.path().join(format!("copy-{kind:?}.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = reader.open_file(copy).unwrap();
                for page in 0..2 {
                    assert_eq!(reader.page_header_footer(saved, page, kind), Ok(None));
                    let remaining = reader.page_header_footer(saved, page, other).unwrap().unwrap();
                    assert_eq!(reader.header_footer_text(saved, remaining), reader.header_footer_text(source, neighbor));
                }
                menu(owner, MenuCommand::Undo);
                let (undone, caret) = state.preview.borrow().body_insertion().unwrap();
                assert_eq!(caret, at);
                assert_eq!(state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap().2, original);
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(undone));
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        }
    });
}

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
            for (kind, command, delete) in [
                (HeaderFooterKind::Header, MenuCommand::AgentCreateHeader, MenuCommand::AgentDeleteHeader),
                (HeaderFooterKind::Footer, MenuCommand::AgentCreateFooter, MenuCommand::AgentDeleteFooter),
            ] {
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
                assert_eq!(reader.caret_rect(saved, at).err(), Some(DocumentError::Unsupported));
                assert!(reader.header_footers(saved, 0).unwrap().is_empty());
                let tab = state.active_document_tab().unwrap();
                let (_, review) = state.preview.borrow().prepare_header_footer_deletion(tab, kind).unwrap();
                assert!(review.before.ends_with("(빈 내용)"));
                assert_eq!(state.preview.borrow().body_insertion().unwrap().1, at);
                REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                menu(owner, delete);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(REVIEW_ACTION.take().is_none());
                let mut queued = MSG::default();
                assert!(unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
                unsafe { DispatchMessageW(&queued); }
                assert!(state.preview.borrow().header_footer_for_edit(kind).unwrap().is_none());
                assert_eq!(state.preview.borrow().body_insertion().unwrap().1, at);
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap().2, "");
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
