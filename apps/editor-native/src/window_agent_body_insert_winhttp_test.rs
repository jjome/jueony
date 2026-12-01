use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::{
    CharacterFormat, DocumentFormat, FontSlant, FontWeight, FormatBodyText, Paragraph, TextPosition,
    TextRange, model_runtime::OPENAI_BOOKMARK_MODEL as MODEL,
};
use serde_json::{Value, json};
use std::cell::Cell;

const ORIGINAL: &str = "로컬앞🧩로컬뒤";
const PREFIX: &str = "로컬앞🧩";
const INSERTION: &str = "비공개하나\r\n비공개🧪둘\r\n비공개셋";
const TOOL: &str = "insert_body_paragraphs";

thread_local! {
    static LOCAL_ACCEPT: Cell<bool> = const { Cell::new(true) };
    static LOCAL_INPUT: Cell<&'static str> = const { Cell::new(INSERTION) };
}

unsafe extern "system" fn drive_body_insert_input(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    let input: Vec<_> = LOCAL_INPUT.get().encode_utf16().chain([0]).collect();
    if unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(input.as_ptr())) }.is_err() { return; }
    let command = if LOCAL_ACCEPT.get() { IDOK } else { IDCANCEL };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
    }
}

fn paragraph(index: usize) -> Paragraph {
    Paragraph { section: 0, index }
}

fn at(index: usize, byte: usize) -> TextPosition {
    TextPosition { paragraph: paragraph(index), byte }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a002_body_paragraph_insert_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    on_test_desktop("OpenAiA002BodyParagraphInsert", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspace_path).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 본문 삽입" }).unwrap()
        else { panic!("workspace") };
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(profile);
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
            "uploads":["prompt"]
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));

        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let base = seed.paste_body(blank, at(0, 0), at(0, 0), ORIGINAL).unwrap().version;
        let styled = seed.set_body_character_format(FormatBodyText {
            version: base, range: TextRange { paragraph: paragraph(0), bytes: 0..ORIGINAL.len() },
            format: CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
        }).unwrap();
        let shape = seed.body_character_format_at(styled, at(0, 0)).unwrap();
        let command = MenuCommand::ModelBodyParagraphInsert;
        assert_eq!(command as u32, 1664);
        let main_menu = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenu(owner) };
        use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, MF_BYCOMMAND};
        assert_ne!(unsafe { GetMenuState(main_menu, command as u32, MF_BYCOMMAND) }, u32::MAX);

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(styled, format).unwrap();
            for scenario in ["input-cancel", "send-cancel", "apply-cancel", "wrong-slot", "stale-tab", "stale-revision",
                "stale-workspace", "composition", "apply-two", "apply"] {
                let source = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&source, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(source.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                {
                    use crate::selection::Direction;
                    let mut preview = state.preview.borrow_mut();
                    for _ in ORIGINAL.chars() { preview.move_horizontal(Direction::Left, false); }
                    for _ in PREFIX.chars() { preview.move_horizontal(Direction::Right, false); }
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!(snapshot.text, ORIGINAL);
                    assert_eq!(snapshot.caret, PREFIX.len());
                    assert!(snapshot.anchor.is_none());
                }
                let before = version();
                let two = scenario == "apply-two";
                LOCAL_INPUT.set(if two { "비공개하나\r\n비공개🧪둘" } else { INSERTION });
                LOCAL_ACCEPT.set(scenario != "input-cancel");
                let input_timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_body_insert_input)) };
                assert_ne!(input_timer, 0);
                let invoke = || menu(owner, command);
                if matches!(scenario, "input-cancel" | "send-cancel") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if scenario == "input-cancel" { invoke(); }
                    else { decline_network_review(owner, provider, MODEL, invoke); }
                    unsafe { let _ = KillTimer(Some(owner), input_timer); }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_request());
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(version(), before);
                    assert_eq!(std::fs::read(&source).unwrap(), bytes);
                    println!("{format:?} {scenario}: verified");
                    continue;
                }

                let slot = u8::from(scenario == "wrong-slot");
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"a002",
                    "name":TOOL,"arguments":json!({"slot":slot}).to_string(),
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), input_timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::BODY_PARAGRAPH_INSERT_PROMPT);
                assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
                assert_eq!(payload["tool_choice"], json!({"type":"function","name":TOOL}));
                assert_eq!(payload["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                assert!(!payload.to_string().contains("로컬앞"));
                assert!(!payload.to_string().contains("로컬뒤"));
                assert!(!payload.to_string().contains("비공개"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                let review = matches!(scenario, "apply-cancel" | "stale-revision" | "stale-workspace" | "composition" | "apply-two" | "apply");
                REVIEW_ACTION.set(Some((scenario != "apply-cancel" && review, Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                    let _ = KillTimer(Some(owner), review_timer);
                }
                assert_eq!(REVIEW_ACTION.take().is_none(), review);
                if review {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("대상 문단 수: 1"));
                    assert!(new.contains(if two { "대상 문단 수: 2" } else { "대상 문단 수: 3" }));
                    assert!(new.contains("문단 1: 로컬앞🧩비공개하나"));
                    assert!(new.contains("문단 2: 비공개🧪둘"));
                    assert_eq!(new.contains("문단 3: "), !two);
                    assert!(old.contains(ORIGINAL));
                    assert!(new.contains("비공개🧪둘"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(scenario, "apply-two" | "apply" | "stale-revision" | "stale-workspace" | "composition"));
                if scenario == "stale-workspace" {
                    let mut store = WorkspaceStore::open(&workspace_path).unwrap();
                    store.apply(WorkspaceCommand::RenameWorkspace { workspace, name: &format!("다른 세대 {ext}") }).unwrap();
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(version(), before);
                } else if scenario == "composition" {
                    state.attach_tsf(owner);
                    let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                    assert!(service.start().unwrap());
                    unsafe { DispatchMessageW(&msg); }
                    assert_eq!(version(), before);
                    assert!(state.tsf_is_composing());
                    service.end().unwrap();
                    assert_eq!(version(), before);
                } else if scenario == "stale-revision" {
                    assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                    let changed = version();
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version(), changed);
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, ORIGINAL);
                } else if matches!(scenario, "apply-two" | "apply") {
                    assert_eq!(version(), before);
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    let copy = scratch.path().join(format!("approved-{scenario}.{ext}"));
                    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let saved = reopened.open_file(copy).unwrap();
                    let expected: &[&str] = if two {
                        &["로컬앞🧩비공개하나", "비공개🧪둘로컬뒤"]
                    } else {
                        &["로컬앞🧩비공개하나", "비공개🧪둘", "비공개셋로컬뒤"]
                    };
                    for (i, &expected) in expected.iter().enumerate() {
                        assert_eq!(reopened.paragraph(saved, paragraph(i)), Ok(expected));
                        for (byte, _) in expected.char_indices() {
                            assert_eq!(reopened.body_character_format_at(saved, at(i, byte)), Ok(shape));
                        }
                    }
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, ORIGINAL);
                } else if scenario != "stale-tab" {
                    assert_eq!(version(), before);
                }
                let last = version();
                menu(owner, MenuCommand::Undo);
                assert_eq!(version(), last);
                assert_eq!(std::fs::read(source).unwrap(), bytes);
                println!("{format:?} {scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
