//! N011 and N013 Agent menus (2141, 2142, and the N013 style order and number key menus
//! 2143–2145) over a synthetic OpenAI loopback in both native formats:
//! the menu, the local choice, the one transmission consent, the strict tool request, the regular
//! review declined once and approved once, the applied result after a save and one Undo.
use super::*;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IDOK, SetDlgItemTextW, WM_CLOSE};
use windows::core::PCWSTR;

thread_local! {
    /// The answer of the N011 source dialog, taken when it is answered: a path, or `None` to
    /// cancel the dialog.
    static SOURCE_PATH: std::cell::RefCell<Option<Option<String>>> = const { std::cell::RefCell::new(None) };
}

const SOURCE_DIALOG: &str = "AI 스타일 가져오기 원본";

/// Answers the N011 source path dialog with [`SOURCE_PATH`]; other dialogs are left alone.
unsafe extern "system" fn answer_source_path(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 64];
    let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..length]) != SOURCE_DIALOG {
        return;
    }
    let Some(answer) = SOURCE_PATH.take() else { return };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        let Some(path) = answer else {
            SendMessageW(dialog, WM_CLOSE, None, None);
            return;
        };
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let _ = SetDlgItemTextW(dialog, 610, PCWSTR(wide.as_ptr()));
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

/// A local choice the user cancelled: the request ends with its notice, nothing is sent or
/// staged and the document is unchanged.
fn assert_cancelled(state: &WindowState, notice: &str, before: jueony_editor_native::DocumentVersion, label: &str) {
    assert_eq!(state.preview.borrow().notice(), Some(notice), "{label}");
    assert!(!state.model_session.has_request() && !state.model_session.has_review(), "{label}");
    assert_eq!(state.preview.borrow().document_version(), before, "{label}");
}

/// One strict function call in the Responses wire shape.
fn tool_reply(call: &str, name: &str, arguments: Value) -> Vec<u8> {
    json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":call,"name":name,"arguments":arguments.to_string(),
    }]}).to_string().into_bytes()
}

/// A window with document tabs, a synthetic OpenAI key and an institutional policy that allows
/// the prompt upload. Returns the window and its scratch folder.
fn transfer_window() -> (Window, tempfile::TempDir) {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    window.state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    window.state.last_provider.set(ProviderId::OpenAiResponses);
    window.state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("policy.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
        "uploads":["prompt"],
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    (window, scratch)
}

fn close_transfer_window() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    set_institutional_policy_fixture(None);
    FIXTURE.take();
}

/// Delivers the finished model turn, answers the regular review and returns what it showed.
/// The apply message is dispatched twice when approved; the second finds nothing to apply.
fn review_turn(owner: HWND, state: &WindowState, approve: bool, label: &str) -> [String; 3] {
    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    // The reply finds its request even while something holds the window's agent loop slot.
    {
        let _held = state.agent_loop.borrow_mut();
        assert!(state.is_agent_loop_turn(worker), "{label}: the reply lost its request");
    }
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
    assert_ne!(review_timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), review_timer);
    }
    assert!(REVIEW_ACTION.take().is_none(), "{label}: the review was not shown: {:?}", state.preview.borrow().notice());
    let shown = OBSERVED.take().unwrap();
    let mut msg = MSG::default();
    let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    assert_eq!(queued, approve, "{label}: apply queue");
    if queued {
        unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
    }
    assert!(!state.model_session.has_request() && !state.model_session.has_review(), "{label}");
    shown
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n011_agent_window_style_import_declines_once_applies_once_and_undoes_in_both_formats() {
    use crate::agent_review::style_import::tests::{SOURCE_STYLE, write_source};
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    on_test_desktop("N011AgentWindow", |_| {
        let (window, scratch) = transfer_window();
        let owner = window.hwnd;
        let state = &window.state;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, String::new);
        let styles = || state.preview.borrow().stored_body_styles().unwrap().1;
        let version = || state.preview.borrow().document_version();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let folder = scratch.path().join(ext);
            std::fs::create_dir(&folder).unwrap();
            let source = write_source(&folder, format);
            let mut seed = jueony_editor_native::open();
            let blank = seed.create_document().unwrap();
            let typed = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "가져올 대상🙂",
            }).unwrap();
            let bytes = seed.encode_document(typed, format).unwrap();
            let target = folder.join(format!("target.{ext}"));
            std::fs::write(&target, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(target.clone())));
            let before = version();
            let catalog = styles();

            // Cancelling the source dialog ends the request with a notice before anything is sent.
            SOURCE_PATH.set(Some(None));
            let timer = unsafe { SetTimer(Some(owner), 151, 25, Some(answer_source_path)) };
            assert_ne!(timer, 0);
            menu(owner, MenuCommand::ModelStyleImport);
            unsafe { let _ = KillTimer(Some(owner), timer); }
            assert!(SOURCE_PATH.take().is_none(), "{ext}: the source dialog was not cancelled");
            assert_cancelled(state, "문단 스타일 가져오기 제안 요청을 취소했습니다.", before, &format!("{ext}/cancel"));

            for approve in [false, true] {
                let label = format!("{ext}/{}", if approve { "approve" } else { "decline" });
                let name = format!("N011 창 제목 {}", u8::from(approve));
                let reply = tool_reply("n011-window", "import_paragraph_style", json!({"style": SOURCE_STYLE, "name": name}));
                let (port, wire, server) = openai_server(reply, false);
                OPENAI_WIRE.set(Some(port));
                SOURCE_PATH.set(Some(Some(source.display().to_string())));
                let timer = unsafe { SetTimer(Some(owner), 151, 25, Some(answer_source_path)) };
                assert_ne!(timer, 0);
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelStyleImport));
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(SOURCE_PATH.take().is_none(), "{label}: the source dialog was not answered");
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                // One strict call whose style list is the source's; no document text or file name.
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":"import_paragraph_style"}), "{label}");
                assert_eq!(payload["tools"][0]["strict"], json!(true), "{label}");
                assert!(payload["tools"][0]["parameters"]["properties"]["style"]["enum"].as_array().unwrap()
                    .contains(&json!(SOURCE_STYLE)), "{label}");
                let sent = payload.to_string();
                assert!(!sent.contains("가져올 대상") && !sent.contains("target.") && !sent.contains("source."), "{label}: {sent}");

                let [title, old, new] = review_turn(owner, state, approve, &label);
                assert_eq!(title, "AI 본문 변경 확인", "{label}");
                assert!(old.contains(SOURCE_STYLE), "{label}: {old}");
                assert!(new.contains(&format!("새 문단 스타일 {name}")), "{label}: {new}");
                if !approve {
                    assert_eq!(version(), before, "{label}: declined");
                    assert_eq!(styles(), catalog, "{label}");
                    continue;
                }
                assert_eq!(version().revision, before.revision + 1, "{label}: one edit");
                let added = styles();
                assert!(added.starts_with(&catalog) && added.len() == catalog.len() + 1, "{label}: {added:?}");
                assert_eq!(added.last().map(|(_, style)| style.as_str()), Some(name.as_str()), "{label}");
                let output = folder.join(format!("approved.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(output).unwrap();
                assert!(reader.paragraph_style_declarations(saved).unwrap().iter().any(|(_, style)| *style == name), "{label} saved");
                menu(owner, MenuCommand::Undo);
                assert_eq!(styles(), catalog, "{label}: one Undo");
            }
            assert_eq!(std::fs::read(&target).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            println!("N011 {ext}: menu, source dialog, consent, strict call, review declined and approved, save, Undo");
        }
        close_transfer_window();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n013_agent_window_gallery_import_declines_once_applies_once_and_undoes_in_both_formats() {
    use crate::agent_review::gallery_import::tests::{ENTRIES, write_gallery_profile};
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    on_test_desktop("N013AgentWindow", |_| {
        let (window, scratch) = transfer_window();
        let owner = window.hwnd;
        let state = &window.state;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, String::new);
        // The window's profile holds the active workspace the gallery profile is previewed against.
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        state.load_view_profile(profile);
        let styles = || state.preview.borrow().stored_body_styles().unwrap().1;
        let version = || state.preview.borrow().document_version();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let folder = scratch.path().join(ext);
            std::fs::create_dir(&folder).unwrap();
            let gallery = write_gallery_profile(&folder, format);
            let gallery_bytes = std::fs::read(&gallery).unwrap();
            let mut seed = jueony_editor_native::open();
            let blank = seed.create_document().unwrap();
            let typed = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "기관 양식 대상🙂",
            }).unwrap();
            let bytes = seed.encode_document(typed, format).unwrap();
            let target = folder.join(format!("target.{ext}"));
            std::fs::write(&target, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(target.clone())));
            let before = version();
            let catalog = styles();

            // Cancelling the profile choice ends the request with a notice before anything is sent.
            crate::file_dialog::STYLE_GALLERY_REQUEST.set(Some((gallery.clone(), true)));
            menu(owner, MenuCommand::ModelGalleryImport);
            assert!(crate::file_dialog::STYLE_GALLERY_REQUEST.take().is_none(), "{ext}: the profile picker was not opened");
            assert_cancelled(state, "기관 스타일마당 가져오기 제안 요청을 취소했습니다.", before, &format!("{ext}/cancel"));

            for (approve, (entry, style), (_, other)) in [(false, ENTRIES[0], ENTRIES[1]), (true, ENTRIES[1], ENTRIES[0])] {
                let label = format!("{ext}/{}", if approve { "approve" } else { "decline" });
                let reply = tool_reply("n013-window", "import_style_gallery_entry", json!({"entry": entry}));
                let (port, wire, server) = openai_server(reply, false);
                OPENAI_WIRE.set(Some(port));
                crate::file_dialog::STYLE_GALLERY_REQUEST.set(Some((gallery.clone(), false)));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelGalleryImport));
                assert!(crate::file_dialog::STYLE_GALLERY_REQUEST.take().is_none(), "{label}: the profile picker was not opened");
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                // One strict call whose entries are the profile's; no document text or file name.
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":"import_style_gallery_entry"}), "{label}");
                assert_eq!(payload["tools"][0]["strict"], json!(true), "{label}");
                assert_eq!(payload["tools"][0]["parameters"]["properties"]["entry"]["enum"],
                    json!(ENTRIES.map(|(id, _)| id)), "{label}");
                let sent = payload.to_string();
                assert!(!sent.contains("기관 양식 대상") && !sent.contains("target.") && !sent.contains("gallery.json"), "{label}: {sent}");

                let [title, old, new] = review_turn(owner, state, approve, &label);
                assert_eq!(title, "AI 본문 변경 확인", "{label}");
                assert!(old.contains("합성 기관 · 합성 기관 보고서"), "{label}: {old}");
                assert!(new.contains(&format!("새 문단 스타일 {style}")) && !new.contains(other), "{label}: {new}");
                if !approve {
                    assert_eq!(version(), before, "{label}: declined");
                    assert_eq!(styles(), catalog, "{label}");
                    continue;
                }
                assert_eq!(version().revision, before.revision + 1, "{label}: one edit");
                let added = styles();
                assert!(added.starts_with(&catalog), "{label}: {added:?}");
                assert!(added.iter().any(|(_, name)| name == style), "{label}: {added:?}");
                assert!(!added.iter().any(|(_, name)| name == other), "{label}: only the chosen entry");
                let output = folder.join(format!("approved.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(output).unwrap();
                assert!(reader.paragraph_style_declarations(saved).unwrap().iter().any(|(_, name)| name == style), "{label} saved");
                menu(owner, MenuCommand::Undo);
                assert_eq!(styles(), catalog, "{label}: one Undo");
            }
            assert_eq!(std::fs::read(&target).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            assert_eq!(std::fs::read(&gallery).unwrap(), gallery_bytes, "{ext}: the profile is not rewritten");
            println!("N013 {ext}: menu, profile picker, consent, strict call, review declined and approved, save, Undo");
        }
        close_transfer_window();
    });
}

/// The ID `name` has in `styles`.
fn style_id(styles: &[(u8, String)], name: &str) -> u8 {
    styles.iter().find(|(_, style)| style == name).map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("{name} is not declared: {styles:?}"))
}

/// 149 "기관 스타일 항목과 묶음 가져오기·바로 적용" through the Agent menu (2142): the model picks the
/// linked bundle and its middle style; one approval imports the three linked styles and applies
/// the one to the caret paragraph as two edits, kept by a save and taken back by two Undo steps.
#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n013_agent_window_gallery_bundle_imports_and_applies_one_style_with_two_undo_steps_in_both_formats() {
    use crate::agent_review::gallery_import::tests::{BUNDLE, PARAGRAPH, write_bundle_profile};
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use jueony_editor_native::{DocumentFormat, ReplaceText, TextRange};
    on_test_desktop("N013AgentWindowBundle", |_| {
        let (window, scratch) = transfer_window();
        let owner = window.hwnd;
        let state = &window.state;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, String::new);
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        state.load_view_profile(profile);
        let styles = || state.preview.borrow().stored_body_styles().unwrap().1;
        let version = || state.preview.borrow().document_version();
        let current = || state.preview.borrow().current_body_style_id();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let folder = scratch.path().join(format!("bundle-{ext}"));
            std::fs::create_dir(&folder).unwrap();
            let gallery = write_bundle_profile(&folder, format);
            let gallery_bytes = std::fs::read(&gallery).unwrap();
            let mut seed = jueony_editor_native::open();
            let blank = seed.create_document().unwrap();
            let typed = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: PARAGRAPH, bytes: 0..0 }, replacement: "기관 묶음 대상🙂",
            }).unwrap();
            let bytes = seed.encode_document(typed, format).unwrap();
            let target = folder.join(format!("target.{ext}"));
            std::fs::write(&target, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(target.clone())));
            let before = version();
            let catalog = styles();
            let original = current().unwrap_or_else(|| panic!("{ext}: the caret is not in a body paragraph"));

            let label = format!("{ext}/bundle");
            let reply = tool_reply("n013-bundle", "import_style_gallery_entry", json!({"entry": "bundle", "apply": BUNDLE[1]}));
            let (port, wire, server) = openai_server(reply, false);
            OPENAI_WIRE.set(Some(port));
            crate::file_dialog::STYLE_GALLERY_REQUEST.set(Some((gallery.clone(), false)));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                || menu(owner, MenuCommand::ModelGalleryImport));
            assert!(crate::file_dialog::STYLE_GALLERY_REQUEST.take().is_none(), "{label}: the profile picker was not opened");
            let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            server.join().unwrap();
            // The entries and the paragraph style names they bring are sent; no document text or file name.
            let parameters = &payload["tools"][0]["parameters"]["properties"];
            assert_eq!(parameters["entry"]["enum"], json!(["single", "bundle"]), "{label}");
            let apply = parameters["apply"]["enum"].as_array().unwrap();
            assert!(BUNDLE.iter().all(|name| apply.contains(&json!(name))) && apply.contains(&Value::Null), "{label}: {apply:?}");
            let sent = payload.to_string();
            assert!(!sent.contains("기관 묶음 대상") && !sent.contains("target.") && !sent.contains("gallery-bundle"), "{label}: {sent}");

            let [title, _, new] = review_turn(owner, state, true, &label);
            assert_eq!(title, "AI 본문 변경 확인", "{label}");
            assert!(BUNDLE.iter().all(|name| new.contains(&format!("새 문단 스타일 {name}"))), "{label}: {new}");
            assert!(new.contains("가져온 뒤 바로 적용"), "{label}: {new}");
            assert_eq!(version().revision, before.revision + 2, "{label}: import and application are two edits");
            let added = styles();
            assert!(added.starts_with(&catalog), "{label}: {added:?}");
            let applied = style_id(&added, BUNDLE[1]);
            assert_eq!(current(), Some(applied), "{label}: the caret paragraph takes the chosen style");

            let output = folder.join(format!("approved.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(output).unwrap();
            let declared = reader.paragraph_style_declarations(saved).unwrap();
            let ids: Vec<_> = BUNDLE.iter().map(|name| style_id(&declared, name)).collect();
            assert_eq!(reader.paragraph_style(saved, PARAGRAPH), Ok(ids[1]), "{label} saved");
            assert_eq!(reader.next_paragraph_style(saved, ids[0]), Ok(Some(ids[1])), "{label} saved links");
            assert_eq!(reader.next_paragraph_style(saved, ids[1]), Ok(Some(ids[2])), "{label} saved links");
            assert_eq!(reader.paragraph(saved, PARAGRAPH), Ok("기관 묶음 대상🙂"), "{label} saved text");

            menu(owner, MenuCommand::Undo);
            assert_eq!((styles(), current()), (added.clone(), Some(original)), "{label}: the first Undo takes back the application");
            menu(owner, MenuCommand::Undo);
            assert_eq!(styles(), catalog, "{label}: the second Undo takes back the import");
            assert_eq!(std::fs::read(&target).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            assert_eq!(std::fs::read(&gallery).unwrap(), gallery_bytes, "{ext}: the profile is not rewritten");
            println!("N013 {ext}: bundle import and direct application, save, two Undo steps");
        }
        close_transfer_window();
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n013_agent_window_style_order_declines_once_applies_once_and_undoes_in_both_formats() {
    use crate::agent_review::style_order::tests::{BACK, FRONT, PARAGRAPH, order_target};
    use jueony_editor_native::DocumentFormat;
    on_test_desktop("N013AgentWindowOrder", |_| {
        let (window, scratch) = transfer_window();
        let owner = window.hwnd;
        let state = &window.state;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, String::new);
        let styles = || state.preview.borrow().stored_body_styles().unwrap().1;
        let version = || state.preview.borrow().document_version();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let folder = scratch.path().join(format!("order-{ext}"));
            std::fs::create_dir(&folder).unwrap();
            let (_, _, front, back) = order_target(&folder, format);
            let target = folder.join(format!("order.{ext}"));
            let bytes = std::fs::read(&target).unwrap();
            assert!(state.create_document_tab(owner, Some(target.clone())));
            let before = version();
            let catalog = styles();

            for approve in [false, true] {
                let label = format!("{ext}/{}", if approve { "approve" } else { "decline" });
                let reply = tool_reply("n013-order", "move_paragraph_style", json!({"style": FRONT, "direction": "down"}));
                let (port, wire, server) = openai_server(reply, false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelStyleOrder));
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                // One strict call whose styles are this document's movable ones; no text or file name.
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":"move_paragraph_style"}), "{label}");
                assert_eq!(payload["tools"][0]["strict"], json!(true), "{label}");
                let names = payload["tools"][0]["parameters"]["properties"]["style"]["enum"].as_array().unwrap().clone();
                assert!(names.contains(&json!(FRONT)) && names.contains(&json!(BACK)), "{label}: {names:?}");
                let sent = payload.to_string();
                assert!(!sent.contains("순서 대상") && !sent.contains("order."), "{label}: {sent}");

                let [title, old, new] = review_turn(owner, state, approve, &label);
                assert_eq!(title, "AI 본문 변경 확인", "{label}");
                assert!(old.contains(&format!("순서 #{front}")) && new.contains(&format!("순서 #{back}")), "{label}: {old} / {new}");
                if !approve {
                    assert_eq!((version(), styles()), (before, catalog.clone()), "{label}: declined");
                    continue;
                }
                assert_eq!(version().revision, before.revision + 1, "{label}: one edit");
                let moved = styles();
                assert!(moved.contains(&(back, FRONT.to_owned())) && moved.contains(&(front, BACK.to_owned())), "{label}: {moved:?}");
                let output = folder.join(format!("approved.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(output).unwrap();
                assert_eq!(reader.paragraph_style_declarations(saved).unwrap(), moved, "{label} saved");
                assert_eq!(reader.paragraph_style(saved, PARAGRAPH), Ok(back), "{label}: the paragraph follows its style");
                menu(owner, MenuCommand::Undo);
                assert_eq!(styles(), catalog, "{label}: one Undo");
            }
            assert_eq!(std::fs::read(&target).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            println!("N013 {ext}: style order menu, consent, strict call, review declined and approved, save, Undo");
        }
        close_transfer_window();
    });
}

/// Menu 2144 reassigns one number key through the regular review; the keys are a copy until the
/// approval, the saved record follows the approval, and menu 2145 reverses it once.
#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n013_agent_window_style_shortcut_declines_once_applies_once_and_reverses_in_both_formats() {
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    const TITLE: &str = "N013 번호 제목";
    on_test_desktop("N013AgentWindowShortcut", |_| {
        let (window, scratch) = transfer_window();
        let owner = window.hwnd;
        let state = &window.state;
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, String::new);
        // The window's profile holds the active workspace the keys belong to.
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let mut store = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        state.load_view_profile(profile);
        let version = || state.preview.borrow().document_version();
        let slots = || state.agent_style_shortcut_state().unwrap().slots;
        let notice = || state.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let folder = scratch.path().join(format!("keys-{ext}"));
            std::fs::create_dir(&folder).unwrap();
            let mut seed = jueony_editor_native::open();
            let blank = seed.create_document().unwrap();
            let (styled, title) = seed.create_paragraph_style(blank, 0, TITLE).unwrap();
            let (styled, _) = seed.create_paragraph_style(styled, 0, "N013 번호 본문").unwrap();
            let typed = seed.replace_text(ReplaceText {
                version: styled, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "번호 대상🙂",
            }).unwrap();
            let bytes = seed.encode_document(typed, format).unwrap();
            let target = folder.join(format!("keys.{ext}"));
            std::fs::write(&target, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(target.clone())));
            let before = version();
            let empty = slots();
            assert!(empty.iter().all(Option::is_none), "{ext}: {empty:?}");

            for approve in [false, true] {
                let label = format!("{ext}/{}", if approve { "approve" } else { "decline" });
                let reply = tool_reply("n013-keys", "assign_style_number_key", json!({"digit": 2, "style": TITLE}));
                let (port, wire, server) = openai_server(reply, false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
                    || menu(owner, MenuCommand::ModelStyleShortcut));
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                // One strict call with the numberable names and the digits; no text or file name.
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":"assign_style_number_key"}), "{label}");
                assert_eq!(payload["tools"][0]["strict"], json!(true), "{label}");
                let parameters = &payload["tools"][0]["parameters"]["properties"];
                assert_eq!(parameters["digit"]["enum"], json!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]), "{label}");
                assert!(parameters["style"]["enum"].as_array().unwrap().contains(&json!(TITLE)), "{label}");
                let sent = payload.to_string();
                assert!(!sent.contains("번호 대상") && !sent.contains("keys."), "{label}: {sent}");

                let [title_text, old, new] = review_turn(owner, state, approve, &label);
                assert_eq!(title_text, "AI 본문 변경 확인", "{label}");
                assert!(old.contains("Ctrl+2: 기본 동작"), "{label}: {old}");
                assert!(new.contains(&format!("Ctrl+2: [{title}] {TITLE}")), "{label}: {new}");
                assert_eq!(version(), before, "{label}: number keys are not document edits");
                if !approve {
                    assert_eq!(slots(), empty, "{label}: declined");
                    continue;
                }
                assert!(notice().starts_with("AI 번호 배정을 적용했습니다."), "{label}: {}", notice());
                // Read back from the record saved with the clean document, not from the session.
                let assigned = slots();
                assert_eq!(assigned[2].as_ref().map(|choice| (choice.id, choice.name.as_str())), Some((title, TITLE)), "{label}");
                assert!(assigned.iter().enumerate().all(|(digit, slot)| digit == 2 || slot.is_none()), "{label}: {assigned:?}");

                // The document's Undo does not reach number keys; the reverse menu does, once.
                menu(owner, MenuCommand::ModelStyleShortcutUndo);
                assert_eq!(notice(), "AI 번호 배정을 되돌렸습니다.", "{label}");
                assert_eq!(slots(), empty, "{label}: reversed");
                menu(owner, MenuCommand::ModelStyleShortcutUndo);
                assert_eq!(notice(), "되돌릴 AI 번호 배정이 없습니다.", "{label}: once");
                assert_eq!(version(), before, "{label}");
            }
            assert_eq!(std::fs::read(&target).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            println!("N013 {ext}: number key menu, consent, strict call, review declined and approved, reverse once");
        }
        close_transfer_window();
    });
}
