use super::*;

#[test]
fn a022_regular_ai_menu_deletes_only_the_confirmed_direct_story() {
    window_tabs_test::on_worker_desktop("a022_regular_ai_menu_deletes_only_the_confirmed_direct_story", || exercise_deletion(false));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn native_openai_a022_deletes_only_direct_header_or_footer_both_formats() {
    window_tabs_test::on_worker_desktop("native_openai_a022_deletes_only_direct_header_or_footer_both_formats", || exercise_deletion(true));
}

fn exercise_deletion(provider: bool) {
        let fixture = include_bytes!("../tests/fixtures/inherited-story.hwpx");
        let mut reader = jueony_editor_native::open();
        let seed = reader.open_document(fixture).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        #[cfg(feature = "model-loopback-tests")]
        if provider { crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned())); }
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        #[cfg(feature = "model-loopback-tests")]
        if provider { setup_story_provider(state, scratch.path()); }
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = reader.encode_document(seed, format).unwrap();
            let source = reader.open_document(&bytes).unwrap();
            for (kind, other, command) in [
                (HeaderFooterKind::Header, HeaderFooterKind::Footer, MenuCommand::AgentDeleteHeader),
                (HeaderFooterKind::Footer, HeaderFooterKind::Header, MenuCommand::AgentDeleteFooter),
            ] {
                let command = if provider {
                    match kind { HeaderFooterKind::Header => MenuCommand::ModelDeleteHeader, HeaderFooterKind::Footer => MenuCommand::ModelDeleteFooter }
                } else { command };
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
                if provider {
                    state.navigate_document_page(owner, PageDirection::Next);
                    menu(owner, command);
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert!(state.preview.borrow().is_current_version(before));
                    state.navigate_document_page(owner, PageDirection::Previous);
                    let mut preview = state.preview.borrow_mut();
                    preview.return_from_story(at);
                    state.sync_active_tsf(&mut preview);
                    drop(preview);
                    let permissions = std::fs::metadata(&path).unwrap().permissions();
                    let mut readonly = permissions.clone();
                    readonly.set_readonly(true);
                    std::fs::set_permissions(&path, readonly).unwrap();
                    menu(owner, command);
                    std::fs::set_permissions(&path, permissions).unwrap();
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert!(state.preview.borrow().is_current_version(before));
                }
                for case in ["cancel", "stale"].into_iter()
                    .chain(provider.then_some("file-replaced")).chain(["apply"])
                {
                    #[cfg(feature = "model-loopback-tests")]
                    let worker = provider.then(|| await_story_provider(state, owner, command, case,
                        "delete_direct_header_footer", "로컬에서 확인한 직접 선언 머리말 또는 꼬리말 삭제를 제안하세요."));
                    REVIEW_ACTION.set(Some((case != "cancel", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                    assert_ne!(timer, 0);
                    #[cfg(feature = "model-loopback-tests")]
                    if let Some(worker) = worker {
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    } else {
                        menu(owner, command);
                    }
                    #[cfg(not(feature = "model-loopback-tests"))]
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
                    if case == "file-replaced" {
                        let displaced = path.with_extension(format!("{ext}.displaced"));
                        std::fs::rename(&path, &displaced).unwrap();
                        std::fs::copy(&displaced, &path).unwrap();
                        assert!(has_apply);
                        unsafe { DispatchMessageW(&queued); }
                        assert_eq!(std::fs::read(&path).unwrap(), bytes);
                        std::fs::remove_file(&path).unwrap();
                        std::fs::rename(displaced, &path).unwrap();
                    } else if has_apply {
                        unsafe { DispatchMessageW(&queued); }
                    }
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
        #[cfg(feature = "model-loopback-tests")]
        if provider {
            FIXTURE.take();
            window_institution_policy_test::set_institutional_policy_fixture(None);
            crate::profile_directory::MACRO_TEST_PROFILE.take();
        }
}

/// A021 agent window: each published creation menu item asks the provider
/// through the loopback port; the local review is declined once, leaving the
/// document as it was, and approved once, which applies one empty direct
/// header or footer on the shown section that saves and reopens; one undo
/// then removes it. HWP and HWPX.
#[cfg(feature = "model-loopback-tests")]
#[test]
fn a021_agent_window_menu_declines_then_approves_and_undoes_one_creation_both_formats() {
    window_tabs_test::on_worker_desktop(
        "a021_agent_window_menu_declines_then_approves_and_undoes_one_creation_both_formats",
        exercise_window_creation,
    );
}

#[cfg(feature = "model-loopback-tests")]
fn exercise_window_creation() {
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument};
    let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let start = BodyParagraph { section: 0, paragraph: 0 };
    seed.apply(DocumentEdit::ReplaceText {
        range: rhwp_wrap::TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecond",
    }).unwrap();
    seed.insert_section_break(rhwp_wrap::TextPosition { paragraph: start, byte: 5 }).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let window = Window::create().unwrap();
    let (owner, state) = (window.hwnd, &window.state);
    setup_story_provider(state, scratch.path());
    // Any dialog nothing answers for 20 s is cancelled and fails the test instead of hanging it.
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "A021 agent window steps".to_owned());
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOW); }
    let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode(format).unwrap();
        for (kind, command) in [
            (HeaderFooterKind::Header, MenuCommand::ModelCreateHeader),
            (HeaderFooterKind::Footer, MenuCommand::ModelCreateFooter),
        ] {
            let path = scratch.path().join(format!("window-{kind:?}.{ext}"));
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
            assert!(state.preview.borrow().header_footer_for_edit(kind).unwrap().is_none(), "{ext}: no {kind:?} yet");
            for approve in [false, true] {
                let worker = await_story_provider(state, owner, command, if approve { "approve" } else { "decline" },
                    "create_empty_header_footer", "로컬에서 확인한 빈 머리말 또는 꼬리말 만들기를 제안하세요.");
                REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                unsafe { let _ = KillTimer(Some(owner), timer); }
                crate::window::window_tabs_test::fail_on_modal_hook_failure();
                assert!(REVIEW_ACTION.take().is_none(), "{ext}: the local review opened");
                assert!(!state.model_session.has_request());
                let mut queued = MSG::default();
                let has_apply = unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(has_apply, approve, "{ext}: only the approval queues an apply");
                if has_apply {
                    unsafe { DispatchMessageW(&queued); }
                }
                let (version, caret) = state.preview.borrow().body_insertion().unwrap();
                assert_eq!(version.revision, before.revision + u64::from(approve), "{ext}: one apply, or none");
                assert_eq!(caret, at);
                let shown = state.preview.borrow().header_footer_for_edit(kind).unwrap().map(|(_, _, text)| text);
                assert_eq!(shown, approve.then(String::new), "{ext}: {kind:?} after the review");
            }
            let copy = scratch.path().join(format!("window-copy-{kind:?}.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(copy).unwrap();
            let created = reader.direct_page_header_footer(saved, 1, kind).unwrap().unwrap();
            assert_eq!(created.anchor.section, 1);
            assert_eq!(reader.header_footer_text(saved, created), Ok(""));
            assert!(reader.header_footers(saved, 0).unwrap().is_empty());

            menu(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().header_footer_for_edit(kind).unwrap().is_none(), "{ext}: one undo removes it");
            assert_eq!(state.preview.borrow().body_insertion().unwrap().1, at);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }
    FIXTURE.take();
    window_institution_policy_test::set_institutional_policy_fixture(None);
    crate::profile_directory::MACRO_TEST_PROFILE.take();
}

#[cfg(feature = "model-loopback-tests")]
fn setup_story_provider(state: &WindowState, directory: &std::path::Path) {
    state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
    budget_cell_agent_fixture(state, directory, &directory.join("policy.json"), false);
}

#[cfg(feature = "model-loopback-tests")]
fn await_story_provider(state: &WindowState, owner: HWND, command: MenuCommand, case: &str, tool: &str, prompt: &str) -> usize {
    use serde_json::{Value, json};
    let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
    let payload = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":"edit_story","name":tool,"arguments":"{\"slot\":0}"
    }]}).to_string().into_bytes();
    let format = state.preview.borrow().preferred_format();
    eprintln!("story preflight: format={format:?} command={command:?} case={case}");
    let (port, wire, server) = openai_server(payload, false);
    OPENAI_WIRE.set(Some(port));
    let tab = state.active_document_tab();
    let tsf_ready = state.tsf.try_borrow().is_ok_and(|slot|
        slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready()));
    let workspace = state.month_fill_workspace();
    let protection = crate::window::window_tabs::document_protection(
        &state.tab_protection_store(), state.preview.borrow().file_path(),
    );
    let workspace_available = workspace.is_some();
    let prepared = tab.zip(workspace).map(|(tab, workspace)| {
        let preview = state.preview.borrow();
        match command {
            MenuCommand::ModelCreateHeader => preview.prepare_provider_header_footer_creation(tab, HeaderFooterKind::Header, workspace).map(|_| ()),
            MenuCommand::ModelCreateFooter => preview.prepare_provider_header_footer_creation(tab, HeaderFooterKind::Footer, workspace).map(|_| ()),
            MenuCommand::ModelDeleteHeader => preview.prepare_provider_header_footer_deletion(tab, HeaderFooterKind::Header, workspace).map(|_| ()),
            MenuCommand::ModelDeleteFooter => preview.prepare_provider_header_footer_deletion(tab, HeaderFooterKind::Footer, workspace).map(|_| ()),
            _ => unreachable!("expected a provider story command"),
        }.map_err(|error| error.to_string())
    });
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(model), None, None, || {
        // A021 creation and A022 deletion both enter through their published menu IDs.
        menu(owner, command);
        eprintln!(
            "story provider: tool={tool} tab={} tsf_ready={tsf_ready} protection={protection:?} workspace={workspace_available} prepared={prepared:?} worker={} notice={:?}",
            tab.is_some(), state.model_session.has_request(), state.preview.borrow().notice(),
        );
    });
    let sent: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    assert_eq!(sent["input"], prompt);
    assert_eq!(sent["tool_choice"], json!({"type":"function","name":tool}));
    assert_eq!(sent["tools"][0]["parameters"], json!({
        "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},"required":["slot"],"additionalProperties":false
    }));
    server.join().unwrap();
    wait_for_worker(state);
    state.model_session.test_worker().unwrap().id
}

#[test]
fn a021_regular_ai_menu_reviews_local_story_creation() {
    window_tabs_test::on_worker_desktop("a021_regular_ai_menu_reviews_local_story_creation", || exercise_creation(false));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn native_openai_a021_creates_empty_header_or_footer_both_formats() {
    window_tabs_test::on_worker_desktop("native_openai_a021_creates_empty_header_or_footer_both_formats", || exercise_creation(true));
}

/// A021 agent: the published AI menu item sends the provider request through
/// the loopback port, the local review shows the empty header or footer, an
/// approval rechecks the tab, page, revision and source file before one
/// undoable apply, and the result saves and reopens, in HWP and HWPX.
#[cfg(feature = "model-loopback-tests")]
#[test]
fn a021_agent_published_menu_proposes_reviews_and_applies_one_undoable_creation_both_formats() {
    window_tabs_test::on_worker_desktop(
        "a021_agent_published_menu_proposes_reviews_and_applies_one_undoable_creation_both_formats",
        || exercise_creation(true),
    );
}

#[test]
fn a021_scoped_review_copy_preserves_bound_file_and_rejects_stale_or_outside_scope() {
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument};
    let source = BodyParagraph { section: 0, paragraph: 0 };
    let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    seed.apply(DocumentEdit::ReplaceText {
        range: rhwp_wrap::TextRange { paragraph: source, bytes: 0..0 }, replacement: "FirstSecond",
    }).unwrap();
    seed.insert_section_break(rhwp_wrap::TextPosition { paragraph: source, byte: 5 }).unwrap();
    let bytes = seed.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("a021-source.hwpx");
    std::fs::write(&path, &bytes).unwrap();

    let mut editor = jueony_editor_native::open();
    let version = editor.open_file(path.clone()).unwrap();
    let verified = editor.verified_view_source(version).unwrap();
    let target = scratch.path().join("a021-review.hwpx");
    assert_eq!(editor.save_blank_story_review_copy(version, &verified, 0, HeaderFooterKind::Header, target.clone()), Ok(false));
    assert!(!target.exists());
    assert_eq!(editor.save_blank_story_review_copy(version, &verified, 1, HeaderFooterKind::Header, target.clone()), Ok(true));
    assert_eq!(editor.verified_view_source(version).unwrap(), verified);
    assert_eq!(editor.direct_page_header_footer(version, 1, HeaderFooterKind::Header), Ok(None));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);

    let mut copy = jueony_editor_native::open();
    let saved = copy.open_file(target).unwrap();
    let address = copy.direct_page_header_footer(saved, 1, HeaderFooterKind::Header).unwrap().unwrap();
    assert_eq!(address.anchor.section, 1);
    assert_eq!(copy.header_footer_text(saved, address), Ok(""));
    crate::agent_review::verify_copy(&editor, version, &copy, saved).unwrap();

    let rejected = scratch.path().join("a021-rejected.hwpx");
    let mut changed = bytes.clone();
    *changed.last_mut().unwrap() ^= 1;
    std::fs::write(&path, &changed).unwrap();
    assert!(editor.save_blank_story_review_copy(version, &verified, 1, HeaderFooterKind::Header, rejected.clone()).is_err());
    assert!(!rejected.exists());
    std::fs::write(&path, &bytes).unwrap();
    let moved = scratch.path().join("a021-old.hwpx");
    std::fs::rename(&path, &moved).unwrap();
    std::fs::copy(&moved, &path).unwrap();
    assert!(editor.save_blank_story_review_copy(version, &verified, 1, HeaderFooterKind::Header, rejected.clone()).is_err());
    assert!(!rejected.exists());

    seed.insert_section_break(rhwp_wrap::TextPosition {
        paragraph: BodyParagraph { section: 1, paragraph: 0 }, byte: 3,
    }).unwrap();
    let outside = scratch.path().join("a021-three-sections.hwpx");
    std::fs::write(&outside, seed.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap()).unwrap();
    let outside_version = editor.open_file(outside).unwrap();
    let outside_source = editor.verified_view_source(outside_version).unwrap();
    assert_eq!(editor.save_blank_story_review_copy(outside_version, &outside_source, 1, HeaderFooterKind::Header, rejected.clone()), Ok(false));
    assert!(!rejected.exists());
}

fn exercise_creation(provider: bool) {
        use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument};
        let mut seed = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let start = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(DocumentEdit::ReplaceText {
            range: rhwp_wrap::TextRange { paragraph: start, bytes: 0..0 }, replacement: "FirstSecond",
        }).unwrap();
        seed.insert_section_break(rhwp_wrap::TextPosition { paragraph: start, byte: 5 }).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        #[cfg(feature = "model-loopback-tests")]
        if provider { crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned())); }
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        #[cfg(feature = "model-loopback-tests")]
        if provider { setup_story_provider(state, scratch.path()); }
        // Any dialog nothing answers for 20 s is cancelled and fails the test instead of hanging it.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "A021 story creation steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
        for (format, ext) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode(format).unwrap();
            for (kind, command, delete) in [
                (HeaderFooterKind::Header, MenuCommand::AgentCreateHeader, MenuCommand::AgentDeleteHeader),
                (HeaderFooterKind::Footer, MenuCommand::AgentCreateFooter, MenuCommand::AgentDeleteFooter),
            ] {
                let command = if provider {
                    match kind { HeaderFooterKind::Header => MenuCommand::ModelCreateHeader, HeaderFooterKind::Footer => MenuCommand::ModelCreateFooter }
                } else { command };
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
                let cases: &[_] = if provider && format == rhwp_wrap::DocumentFormat::Hwpx {
                    &["cancel", "stale", "file-replaced", "hash-changed", "apply"]
                } else {
                    &["cancel", "stale", "apply"]
                };
                for &case in cases {
                    #[cfg(feature = "model-loopback-tests")]
                    let worker = provider.then(|| await_story_provider(state, owner, command, case,
                        "create_empty_header_footer", "로컬에서 확인한 빈 머리말 또는 꼬리말 만들기를 제안하세요."));
                    REVIEW_ACTION.set(Some((case != "cancel", Instant::now() + Duration::from_secs(5))));
                    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                    assert_ne!(timer, 0);
                    #[cfg(feature = "model-loopback-tests")]
                    if let Some(worker) = worker {
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    } else {
                        menu(owner, command);
                    }
                    #[cfg(not(feature = "model-loopback-tests"))]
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
                    if case == "file-replaced" {
                        let displaced = path.with_extension("hwpx.displaced");
                        std::fs::rename(&path, &displaced).unwrap();
                        std::fs::copy(&displaced, &path).unwrap();
                        assert!(has_apply);
                        unsafe { DispatchMessageW(&queued); }
                        assert_eq!(std::fs::read(&path).unwrap(), bytes);
                        std::fs::remove_file(&path).unwrap();
                        std::fs::rename(displaced, &path).unwrap();
                    } else if case == "hash-changed" {
                        let mut changed = bytes.clone();
                        *changed.last_mut().unwrap() ^= 1;
                        std::fs::write(&path, &changed).unwrap();
                        assert!(has_apply);
                        unsafe { DispatchMessageW(&queued); }
                        assert_eq!(std::fs::read(&path).unwrap(), changed);
                        std::fs::write(&path, &bytes).unwrap();
                    } else if has_apply {
                        unsafe { DispatchMessageW(&queued); }
                    }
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
                if provider {
                    let version = state.preview.borrow().document_version();
                    menu(owner, command);
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert!(state.preview.borrow().is_current_version(version));
                }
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
            if provider {
                let mut reader = jueony_editor_native::open();
                let fixture = reader.open_document(include_bytes!("../tests/fixtures/inherited-story.hwpx")).unwrap();
                let same_format = if ext == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
                let inherited = reader.encode_document(fixture, same_format).unwrap();
                let path = scratch.path().join(format!("inherited-create.{ext}"));
                std::fs::write(&path, &inherited).unwrap();
                state.open_document_path(owner, path.clone());
                state.navigate_document_page(owner, PageDirection::Next);
                let version = {
                    let mut preview = state.preview.borrow_mut();
                    preview.return_from_story(at);
                    state.sync_active_tsf(&mut preview);
                    assert_eq!(preview.body_insertion().unwrap().1, at);
                    preview.document_version()
                };
                for command in [MenuCommand::ModelCreateHeader, MenuCommand::ModelCreateFooter] {
                    // An inherited story is refused before any provider request.
                    menu(owner, command);
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert!(state.preview.borrow().is_current_version(version));
                }
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(version));
                assert_eq!(std::fs::read(path).unwrap(), inherited);
            }
        }
        #[cfg(feature = "model-loopback-tests")]
        if provider {
            FIXTURE.take();
            window_institution_policy_test::set_institutional_policy_fixture(None);
            crate::profile_directory::MACRO_TEST_PROFILE.take();
        }
}
