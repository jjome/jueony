//! N011 and N013 Agent menus (2141, 2142) over a synthetic OpenAI loopback in both native formats:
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
