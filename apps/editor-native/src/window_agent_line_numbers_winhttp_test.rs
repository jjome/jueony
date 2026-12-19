use super::*;
use crate::model_dialog::{confirm_agent_edit, confirm_model_request, chat_model_win32_test::decline_network_review};
use jueony_editor_native::DocumentFormat;
use jueony_editor_native::model_runtime::{
    OPENAI_BOOKMARK_MODEL as MODEL, institutional_policy::{PolicyError, check_configured_request},
};
use serde_json::{Value, json};

const TOOL: &str = "set_section_line_numbers";
const PROMPT: &str = "로컬 슬롯의 줄 번호 설정 적용을 제안하세요.";

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn n029_master_line_approval_structure_hwp() {
    on_test_desktop("N029MasterLineHwp", |desktop| exercise_n029_master_line(desktop, DocumentFormat::Hwp, "hwp"));
}

#[test]
#[ignore = "requires an inactive Win32 desktop"]
fn n029_master_line_approval_structure_hwpx() {
    on_test_desktop("N029MasterLineHwpx", |desktop| exercise_n029_master_line(desktop, DocumentFormat::Hwpx, "hwpx"));
}

fn exercise_n029_master_line(desktop: usize, format: DocumentFormat, ext: &str) {
    use jueony_editor_native::{DocumentError, TextPosition};
    use windows::Win32::Foundation::HANDLE;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
    let window = Window::create().unwrap();
    let state = &window.state;
    let owner = window.hwnd;
    state.enable_document_tabs(owner).unwrap();
    let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(format!("n029-master.{ext}"));
    let mut fixture = jueony_editor_native::open();
    let blank = fixture.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph, byte: 0 };
    let body = fixture.paste_body(blank, at, at, "대상 본문이웃 본문").unwrap().version;
    let split = fixture.insert_section_break(body, TextPosition { paragraph, byte: "대상 본문".len() }).unwrap().version;
    let first = fixture.set_section_master_line(split, 0, Some("지울 바탕쪽")).unwrap();
    let seeded = fixture.set_section_master_line(first, 1, Some("보존할 이웃 바탕쪽")).unwrap();
    let original = fixture.encode_document(seeded, format).unwrap();
    std::fs::write(&path, &original).unwrap();
    state.open_document_path(owner, path.clone());
    window.draw_initial_frame().unwrap();
    let tab = state.active_document_tab().map(|id| id.get());
    let review = || state.preview.borrow().review_agent_master_line_deletion().unwrap();
    let before = state.preview.borrow().current_master_line().unwrap();

    let wrong_page = review();
    assert!(state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap());
    assert!(state.model_session.prepare_master_line(&state.preview.borrow(), tab, tab, wrong_page).is_err());
    assert!(state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap());
    let mut other = Preview::new().unwrap();
    other.open_file(path.clone()).unwrap();
    assert!(state.model_session.prepare_master_line(&other, tab, tab, review()).is_err());
    let previous_revision = other.current_master_line().unwrap().0.0.revision;
    let stale = other.review_agent_master_line_deletion().unwrap();
    assert!(other.committed_unit('x' as u16));
    assert_eq!(other.current_master_line().unwrap().0.0.revision, previous_revision + 1);
    assert!(state.model_session.prepare_master_line(&other, tab, tab, stale).is_err());
    assert_eq!(state.preview.borrow().current_master_line(), Ok(before.clone()));

    for (approved, move_before_apply) in [(false, false), (true, true), (true, false)] {
        let staged = state.model_session.prepare_master_line(&state.preview.borrow(), tab, tab, review());
        assert!(staged.is_ok());
        REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
        let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
        assert_ne!(timer, 0);
        state.confirm_staged_agent_review(owner, staged);
        let _ = unsafe { KillTimer(Some(owner), timer) };
        assert!(REVIEW_ACTION.take().is_none());
        let [_, old, new] = OBSERVED.take().unwrap();
        let scope = "1구역 바탕쪽 · 기준 1쪽 · 본문 1문단";
        assert!(old.contains(scope) && new.contains(scope), "{ext}: {old:?} {new:?}");
        assert!(old.contains("바탕쪽 문구 1개") && old.contains("지울 바탕쪽"));
        assert!(new.contains("바탕쪽 문구 없음") && !new.contains("지울 바탕쪽"));
        assert!(!old.contains("이웃 바탕쪽") && !new.contains("이웃 바탕쪽"));
        assert_eq!(state.preview.borrow().current_master_line(), Ok(before.clone()));
        let mut message = MSG::default();
        let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
        assert_eq!(queued, approved);
        if approved {
            if move_before_apply {
                assert!(state.preview.borrow_mut().browse_page(PageDirection::Next).unwrap());
            }
            unsafe { DispatchMessageW(&message); }
            if move_before_apply {
                assert!(state.preview.borrow_mut().browse_page(PageDirection::Previous).unwrap());
            }
        }
        if !approved || move_before_apply {
            assert_eq!(state.preview.borrow().current_master_line(), Ok(before.clone()));
            assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
        }
    }

    let after = state.preview.borrow().current_master_line().unwrap();
    assert_eq!(after.0.0.revision, before.0.0.revision + 1);
    assert_eq!(after.1, None);
    let output = scratch.path().join(format!("n029-result.{ext}"));
    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
    let reopened = fixture.open_file(output).unwrap();
    assert_eq!(fixture.section_master_line(reopened, 0), Ok(None));
    assert_eq!(fixture.section_master_line(reopened, 1).unwrap().as_deref(), Some("보존할 이웃 바탕쪽"));
    menu(owner, MenuCommand::Undo);
    assert_eq!(state.preview.borrow().current_master_line().unwrap().1, before.1);
    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(path).unwrap(), original);
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a043_line_numbers_winhttp() {
    on_test_desktop("OpenAiLineNumbers", |_| exercise_single_slot(false));
}

unsafe extern "system" fn choose_alignment_story(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, IDNO, IDYES};
    let Some(dialog) = owned_popup(owner) else { return };
    let command = if timer == 151 { IDYES } else { IDNO };
    let Ok(button) = (unsafe { GetDlgItem(Some(dialog), command.0) }) else { return };
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), Some(LPARAM(button.0 as isize)));
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a023_header_footer_alignment_menu() {
    on_test_desktop("OpenAiStoryAlignment", |desktop| exercise_header_footer_format_wire(desktop, StoryEdit::Center));
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a024_header_footer_bold_menu() {
    on_test_desktop("OpenAiStoryBold", |desktop| exercise_header_footer_format_wire(desktop, StoryEdit::Bold));
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a025_header_footer_text_menu() {
    on_test_desktop("OpenAiStoryText", |desktop| exercise_header_footer_format_wire(desktop, StoryEdit::Replace));
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a025_rejects_same_bytes_source_replacement_after_approval() {
    on_test_desktop("OpenAiStoryTextSource", |desktop| {
        exercise_header_footer_format_wire_cases(desktop, StoryEdit::Replace, true);
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StoryEdit { Center, Bold, Replace }

fn mixed_story_zip(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut source = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        if entry.name() != "Contents/section0.xml" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        let run = |text: &str| {
            let at = xml.find(text).unwrap();
            let start = xml[..at].rfind("<hp:run ").unwrap();
            let end = at + xml[at..].find("</hp:run>").unwrap() + "</hp:run>".len();
            &xml[start..end]
        };
        let header = run("LOCAL_HEADER");
        let footer = run("LOCAL_FOOTER");
        let header_mixed = format!("{header}{}", footer.replace("LOCAL_FOOTER", " MIXED_HEADER"));
        let footer_mixed = format!("{footer}{}", header.replace("LOCAL_HEADER", " MIXED_FOOTER"));
        let section = xml.replace(header, &header_mixed).replace(footer, &footer_mixed);
        output.start_file(entry.name(), zip::write::SimpleFileOptions::default()).unwrap();
        output.write_all(section.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

unsafe extern "system" fn enter_story_replacement(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    let value = if timer == 154 { "Wrap ".repeat(180) } else { "LOCAL_REPLACEMENT".into() };
    let value: Vec<_> = value.encode_utf16().chain([0]).collect();
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::PCWSTR(value.as_ptr())) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

fn exercise_header_footer_format_wire(desktop: usize, operation: StoryEdit) {
    exercise_header_footer_format_wire_cases(desktop, operation, false);
}

fn exercise_header_footer_format_wire_cases(desktop: usize, operation: StoryEdit, source_replacement: bool) {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, HeaderFooterKind, HeaderFooterPages, ParagraphAlignment};
    let (task, command, tool, prompt) = match operation {
        StoryEdit::Bold => ("A024", MenuCommand::ModelHeaderFooterBold, "bold_header_footer_line", OpenAiResponses::HEADER_FOOTER_BOLD_PROMPT),
        StoryEdit::Center => ("A023", MenuCommand::ModelHeaderFooterAlignment, "center_header_footer_paragraph", OpenAiResponses::HEADER_FOOTER_ALIGNMENT_PROMPT),
        StoryEdit::Replace => ("A025", MenuCommand::ModelHeaderFooterText, "replace_header_footer_line", OpenAiResponses::HEADER_FOOTER_TEXT_PROMPT),
    };
    let bold = operation == StoryEdit::Bold;
    let replace = operation == StoryEdit::Replace;
    use windows::Win32::Foundation::HANDLE;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let window = Window::create().unwrap();
    let state = &window.state;
    let owner = window.hwnd;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("policy.json");
    let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    let mut fixture = jueony_editor_native::open();
    let blank = fixture.create_document().unwrap();
    let header = fixture.create_header_footer(blank, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
    let footer = fixture.create_header_footer(header.version, 0, HeaderFooterKind::Footer, HeaderFooterPages::All).unwrap();
    let version = fixture.replace_header_footer_text(jueony_editor_native::ReplaceHeaderFooterText {
        version: footer.version, address: header.address, bytes: 0..0, replacement: "LOCAL_HEADER",
    }).unwrap();
    let original = fixture.replace_header_footer_text(jueony_editor_native::ReplaceHeaderFooterText {
        version, address: footer.address, bytes: 0..0, replacement: "LOCAL_FOOTER",
    }).unwrap();

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode_document(original, format).unwrap();
        if replace && !source_replacement {
            let mut mixed = jueony_editor_native::open();
            let version = mixed.open_document(&fixture.encode_document(original, DocumentFormat::Hwpx).unwrap()).unwrap();
            let footer = mixed.direct_page_header_footer(version, 0, HeaderFooterKind::Footer).unwrap().unwrap();
            let version = mixed.bold_header_footer(version, footer).unwrap();
            let mixed_zip = mixed_story_zip(&mixed.encode_document(version, DocumentFormat::Hwpx).unwrap());
            let version = mixed.open_document(&mixed_zip).unwrap();
            let mixed_bytes = mixed.encode_document(version, format).unwrap();
            let path = scratch.path().join(format!("mixed.{ext}"));
            std::fs::write(&path, &mixed_bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                assert!(state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap().2.contains("MIXED_"));
                assert!(matches!(state.preview.borrow().capture_header_footer_text_target(kind), Err(jueony_editor_native::DocumentError::Unsupported)));
            }
            menu(owner, command);
            assert!(!state.model_session.has_request());
            assert_eq!(std::fs::read(path).unwrap(), mixed_bytes);
            println!("{task} {ext} mixed styles: verified");
        }
        let scenarios: &[_] = if source_replacement {
            &["same-bytes-source"]
        } else {
            &["deny-send", "wrong-value", "wrong-slot", "decline", "stale-revision", "stale-tab", "wrap", "apply-header", "apply-footer"]
        };
        for &scenario in scenarios {
            if !replace && scenario == "wrap" { continue; }
            let path = scratch.path().join(format!("{scenario}.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let kind = if scenario == "apply-footer" { HeaderFooterKind::Footer } else { HeaderFooterKind::Header };
            let before = state.preview.borrow().review_header_footer_alignment(kind).unwrap().comparison();
            let check_bold_review = || {
                let tab = state.active_document_tab().unwrap();
                assert_eq!(state.preview.borrow().review_header_footer_bold(tab, kind).unwrap().comparison(), (false, true));
            };
            if bold { check_bold_review(); }
            let revision = state.preview.borrow().body_insertion().unwrap().0.revision;
            let timer_id = if kind == HeaderFooterKind::Header { 151 } else { 152 };
            assert_ne!(unsafe { SetTimer(Some(owner), timer_id, 20, Some(choose_alignment_story)) }, 0);
            if replace {
                let id = if scenario == "wrap" { 154 } else { 153 };
                assert_ne!(unsafe { SetTimer(Some(owner), id, 20, Some(enter_story_replacement)) }, 0);
            }
            let invoke = || menu(owner, command);
            if scenario == "deny-send" {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let port = listener.local_addr().unwrap().port();
                OPENAI_WIRE.set(Some(port));
                decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                assert_eq!(OPENAI_WIRE.take(), Some(port));
                assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                assert!(!state.model_session.has_request());
                assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, revision);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{task} {ext} {scenario}: verified");
                continue;
            }
            let args = match scenario {
                "wrong-value" if replace => json!({"slot":0,"text":"injected","section":1}),
                "wrong-value" if bold => json!({"slot":0,"bold":false,"section":1}),
                "wrong-value" => json!({"slot":0,"alignment":"right","section":1}),
                "wrong-slot" => json!({"slot":1}),
                _ => json!({"slot":0}),
            };
            let response = json!({"status":"completed","output":[{
                "type":"function_call","status":"completed","call_id":"story-format","name":tool,"arguments":args.to_string(),
            }]}).to_string();
            let (port, wire, server) = openai_server(response.into_bytes(), false);
            OPENAI_WIRE.set(Some(port));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
            let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(payload["input"], prompt);
            assert_eq!(payload["tools"][0]["name"], tool);
            assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
            assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
            assert!(!payload.to_string().contains("LOCAL_"));
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            if scenario == "stale-revision" {
                let (version, address, original) = state.preview.borrow().header_footer_for_edit(kind).unwrap().unwrap();
                assert_eq!(state.preview.borrow_mut().apply_header_footer_text(version, address, &original, "Changed header"), Ok(true));
            } else if scenario == "stale-tab" {
                let twin = scratch.path().join(format!("twin.{ext}"));
                std::fs::write(&twin, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(twin)));
            }
            let apply = scenario.starts_with("apply-");
            let accept = apply || matches!(scenario, "wrap" | "same-bytes-source");
            REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
            let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
            let should_review = accept || scenario == "decline";
            assert_eq!(REVIEW_ACTION.take().is_none(), should_review);
            if should_review {
                let [_, old, new] = OBSERVED.take().unwrap();
                let story = if kind == HeaderFooterKind::Header { "머리말" } else { "꼬리말" };
                let expected = match operation {
                    StoryEdit::Bold => "굵게",
                    StoryEdit::Center => "가운데 정렬",
                    StoryEdit::Replace if scenario == "wrap" => "Wrap Wrap",
                    StoryEdit::Replace => "LOCAL_REPLACEMENT",
                };
                assert!(old.contains(story) && !old.contains(expected));
                assert!(new.contains(story) && new.contains(expected));
                if bold { assert!(old.contains("보통")); }
                if replace { assert!(old.contains(if kind == HeaderFooterKind::Header { "LOCAL_HEADER" } else { "LOCAL_FOOTER" })); }
            }
            let mut msg = MSG::default();
            let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
            assert_eq!(queued, accept);
            if scenario == "same-bytes-source" {
                let old_path = path.with_extension("old");
                let twin = scratch.path().join(format!("replacement.{ext}"));
                std::fs::write(&twin, &bytes).unwrap();
                std::fs::rename(&path, &old_path).unwrap();
                std::fs::rename(twin, &path).unwrap();
                assert_eq!(std::fs::read(&old_path).unwrap(), bytes);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                assert!(state.preview.borrow().view_source().is_err());
            }
            if queued {
                unsafe { DispatchMessageW(&msg); }
            }
            if scenario == "same-bytes-source" {
                let mut preview = state.preview.borrow_mut();
                assert_eq!(preview.body_insertion().unwrap().0.revision, revision, "{ext}: replaced source accepted");
                assert_eq!(preview.header_footer_for_edit(kind).unwrap().unwrap().2, "LOCAL_HEADER");
                assert_eq!(preview.header_footer_for_edit(HeaderFooterKind::Footer).unwrap().unwrap().2, "LOCAL_FOOTER");
                assert_eq!(preview.test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                assert!(!state.model_session.has_review());
            }
            if apply {
                assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, revision + 1);
                let output = scratch.path().join(format!("{scenario}-saved.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let version = fixture.open_file(output).unwrap();
                for (story, text) in [(HeaderFooterKind::Header, "LOCAL_HEADER"), (HeaderFooterKind::Footer, "LOCAL_FOOTER")] {
                    let address = fixture.direct_page_header_footer(version, 0, story).unwrap().unwrap();
                    let expected = if operation == StoryEdit::Center && story == kind { ParagraphAlignment::Center } else { before.0 };
                    assert_eq!(fixture.header_footer_alignment(version, address), Ok(expected));
                    assert_eq!(fixture.header_footer_bold(version, address), Ok(bold && story == kind));
                    let expected_text = if replace && story == kind { "LOCAL_REPLACEMENT" } else { text };
                    assert_eq!(fixture.header_footer_text(version, address), Ok(expected_text));
                }
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().review_header_footer_alignment(kind).unwrap().comparison(), before);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
            } else {
                assert_eq!(state.preview.borrow().review_header_footer_alignment(kind).unwrap().comparison(), before);
            }
            if scenario == "wrap" {
                assert_eq!(state.preview.borrow().body_insertion().unwrap().0.revision, revision);
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
            }
            if bold { check_bold_review(); }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            println!("{task} {ext} {scenario}: verified");
        }
    }
    set_institutional_policy_fixture(None);
    FIXTURE.take();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a009_style_rename_winhttp() {
    on_test_desktop("OpenAiStyleRename", |_| exercise_single_slot(true));
}

fn exercise_single_slot(rename: bool) {
        let (tool, prompt) = if rename {
            ("rename_paragraph_style", "로컬 슬롯의 문단 스타일 이름 변경을 제안하세요.")
        } else {
            (TOOL, PROMPT)
        };
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let scratch = tempfile::tempdir().unwrap();
        let selection = ModelSelection::openai(MODEL.into()).unwrap();
        let policy = scratch.path().join("allow-prompt.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":selection.destination(),"uploads":["prompt"],
        }]}).to_string()).unwrap();

        let dialog = || confirm_model_request(owner, ProviderId::OpenAiResponses, Some(MODEL), crate::model_dialog::RequestCredential::ApiKey, Some(prompt)).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        assert!(decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, dialog).is_none());
        let approved = with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, dialog).unwrap();
        assert!(approved.replacement_key.is_none());
        let request = || GenerationRequest { selection: &approved.selection, prompt: &approved.prompt, consent: Some(&approved.consent) };
        let key = ApiKey::new("synthetic-only".into()).unwrap();
        let send = |port, policy: &std::path::Path| {
            let authorized = request();
            check_configured_request(Some(policy), &authorized, false, false)?;
            let generate = if rename { OpenAiResponses::generate_style_rename_loopback }
                else { OpenAiResponses::generate_line_numbers_loopback };
            Ok::<_, PolicyError>(generate(port, authorized, &key, &Cancellation::default(), Duration::from_secs(5)))
        };
        assert_eq!(send(listener.local_addr().unwrap().port(), &scratch.path().join("missing.json")),
            Err(PolicyError::Read));
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

        let exchange = |arguments: Value, duplicate: bool| {
            let call = json!({"type":"function_call","status":"completed","call_id":"local_slot","name":tool,
                "arguments":arguments.to_string()});
            let output = if duplicate { vec![call.clone(), call] } else { vec![call] };
            let response = json!({"status":"completed","output":output}).to_string();
            let (port, wire, server) = openai_server(response.into_bytes(), false);
            let result = send(port, &policy).unwrap();
            let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            server.join().unwrap();
            assert_eq!(payload["input"], prompt);
            assert_eq!(payload["tool_choice"], json!({"type":"function","name":tool}));
            assert_eq!(payload["tools"].as_array().unwrap().len(), 1);
            assert_eq!(payload["tools"][0]["parameters"], json!({
                "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                "required":["slot"],"additionalProperties":false,
            }));
            assert_eq!(payload["tools"][0]["strict"], true);
            assert_eq!(payload["parallel_tool_calls"], false);
            result
        };
        for args in [json!({"slot":1}), json!({"slot":"0"}), json!({"slot":0,"section":1}),
            json!({"slot":0,"start":99}), json!({"slot":0,"document":"other.hwpx"})]
        {
            assert_eq!(exchange(args, false), Err(ModelFailure::InvalidResponse));
        }
        assert_eq!(exchange(json!({"slot":0}), true), Err(ModelFailure::InvalidResponse));
        if rename {
            for args in [json!({"slot":0,"name":"모델 지정"}), json!({"slot":0,"style_id":2})] {
                assert_eq!(exchange(args, false), Err(ModelFailure::InvalidResponse));
            }
            crate::agent_review::exercise_style_rename(Some(owner), || exchange(json!({"slot":0}), false).unwrap());
            return;
        }
        crate::agent_review::exercise_line_number_wire_with(
            || exchange(json!({"slot":0}), false).unwrap(),
            |review, accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                let accepted = confirm_agent_edit(owner, &review.before, &review.after).unwrap();
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let [_, before, after] = OBSERVED.take().unwrap();
                assert_eq!(before, review.before);
                assert_eq!(after, review.after);
                accepted
            },
        );
}

thread_local! {
    /// 줄 번호 제안 설정 창에 넣을 값: 표시, 재시작(쪽=1/구역=2), 시작 번호, 주기, 거리.
    static LINE_NUMBER_INPUT: std::cell::Cell<windows::core::PCWSTR> =
        const { std::cell::Cell::new(windows::core::w!("1, 2, 7, 1, 450")) };
}

unsafe extern "system" fn drive_line_number_settings(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, LINE_NUMBER_INPUT.get()) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a043_release_menu() {
    on_test_desktop("OpenAiLineNumbersRelease", |desktop| {
        exercise_line_number_release_menu(desktop, jueony_editor_native::LineNumberRestart::Section);
    });
}

/// G058: AI 메뉴 1639로 HWPX 줄 번호(쪽마다 재시작)를 요청하고, 루프백 모델 응답을 검토해 한 번 거절·한 번
/// 승인한 뒤 결과·재열기·한 번의 되돌리기를 확인한다. HWP는 같은 메뉴에서 전송 없이 거절한다.
#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn g058_agent_window_menu_1639_applies_hwpx_page_restart_line_numbers_with_decline_approve_and_undo() {
    on_test_desktop("G058LineNumbersRelease", |desktop| {
        exercise_line_number_release_menu(desktop, jueony_editor_native::LineNumberRestart::Page);
    });
}

/// 메뉴 1639의 줄 번호 제안: HWP 거절, 전송 거절·정책·오래된 편집과 탭, 승인한 적용·재열기·되돌리기.
fn exercise_line_number_release_menu(desktop: usize, restart: jueony_editor_native::LineNumberRestart) {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};
    LINE_NUMBER_INPUT.set(match restart {
        jueony_editor_native::LineNumberRestart::Page => windows::core::w!("1, 1, 7, 1, 450"),
        jueony_editor_native::LineNumberRestart::Section => windows::core::w!("1, 2, 7, 1, 450"),
        jueony_editor_native::LineNumberRestart::Continue => windows::core::w!("1, 3, 7, 1, 450"),
    });
    {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        // 20초 동안 아무도 답하지 않는 대화상자·메뉴는 닫고 시험을 실패시킨다(멈추지 않게).
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "line number agent window steps".to_owned());
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
        }]}).to_string()).unwrap();
        let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        fixture.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째",
        }).unwrap();
        fixture.insert_section_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
        let bytes = fixture.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
        let hwp_bytes = fixture.encode(rhwp_wrap::DocumentFormat::Hwp).unwrap();
        let hwp = scratch.path().join("unsupported.hwp");
        std::fs::write(&hwp, &hwp_bytes).unwrap();
        assert!(state.create_document_tab(owner, Some(hwp.clone())));
        let unsupported = state.preview.borrow().text_snapshot().unwrap().version;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        OPENAI_WIRE.set(Some(port));
        menu(owner, MenuCommand::ModelLineNumbers);
        assert_eq!(OPENAI_WIRE.take(), Some(port));
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        assert!(!state.model_session.has_request() && !state.model_session.has_review());
        assert_eq!(state.preview.borrow().notice(), Some("지원되는 HWPX 일반 본문 구역에 캐럿을 놓으세요."));
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, unsupported);
        assert_eq!(std::fs::read(hwp).unwrap(), hwp_bytes);
        println!("A043 HWP: rejected without changes or dispatch");

        for scenario in ["deny-send", "policy", "decline", "stale-edit", "stale-tab", "apply"] {
            let path = scratch.path().join(format!("{scenario}.hwpx"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let before = state.preview.borrow().current_section_line_numbers().unwrap();
            assert_eq!(before.1, 0);
            set_institutional_policy_fixture(Some(if scenario == "policy" {
                scratch.path().join("missing.json").into_os_string()
            } else {
                policy.clone().into_os_string()
            }));
            let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_line_number_settings)) };
            assert_ne!(timer, 0);
            let invoke = || menu(owner, MenuCommand::ModelLineNumbers);
            if matches!(scenario, "deny-send" | "policy") {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let port = listener.local_addr().unwrap().port();
                OPENAI_WIRE.set(Some(port));
                if scenario == "deny-send" {
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                } else {
                    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                }
                assert_eq!(OPENAI_WIRE.take(), Some(port));
                assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                assert!(!state.model_session.has_request());
                assert_eq!(state.preview.borrow().current_section_line_numbers(), Ok(before));
                unsafe { let _ = KillTimer(Some(owner), timer); }
                continue;
            }
            let reply = json!({"status":"completed","output":[{
                "type":"function_call","status":"completed","call_id":"release_line_numbers","name":TOOL,
                "arguments":"{\"slot\":0}",
            }]}).to_string();
            let (port, wire, server) = openai_server(reply.into_bytes(), false);
            OPENAI_WIRE.set(Some(port));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
            unsafe { let _ = KillTimer(Some(owner), timer); }
            let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(payload["input"], PROMPT);
            assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            if scenario == "stale-edit" {
                state.preview.borrow_mut().committed_unit('x' as u16);
            } else if scenario == "stale-tab" {
                assert!(state.create_document_tab(owner, None));
            }
            REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
            let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
            assert_ne!(review_timer, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
            let stale = scenario.starts_with("stale");
            assert_eq!(REVIEW_ACTION.take().is_some(), stale);
            if !stale {
                let [_, old, new] = OBSERVED.take().unwrap();
                assert!(old.contains("1구역"));
                assert!(new.contains("시작 7"));
            }
            let mut msg = MSG::default();
            let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
            assert_eq!(queued, scenario == "apply");
            if queued {
                unsafe { DispatchMessageW(&msg); }
                let updated = state.preview.borrow().current_section_line_numbers().unwrap();
                assert_eq!(updated.0.revision, before.0.revision + 1);
                assert_eq!(updated.2.start, 7);
                assert_eq!(updated.2.restart, restart, "the chosen page or section restart is applied");
                let output = scratch.path().join("saved.hwpx");
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reopened = jueony_editor_native::open();
                let version = reopened.open_file(output).unwrap();
                assert_eq!(reopened.section_line_numbers(version, 0), Ok(updated.2));
                assert_eq!(reopened.section_line_numbers(version, 1), Ok(Default::default()));
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().current_section_line_numbers().unwrap().2, before.2);
                let undo_path = scratch.path().join("undo.hwpx");
                state.preview.borrow_mut().save_new_file(undo_path.clone()).unwrap();
                let restored = reopened.open_file(undo_path).unwrap();
                let original = reopened.open_file(path.clone()).unwrap();
                assert_eq!(reopened.encode_document(restored, DocumentFormat::Hwpx).unwrap(),
                    reopened.encode_document(original, DocumentFormat::Hwpx).unwrap());
            } else if scenario != "stale-tab" {
                assert_eq!(state.preview.borrow().current_section_line_numbers().unwrap().2, before.2);
            }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            println!("{restart:?}/{scenario}: verified");
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    }
    LINE_NUMBER_INPUT.set(windows::core::w!("1, 2, 7, 1, 450"));
}

unsafe extern "system" fn drive_solid_background(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::w!("#AABBCC")) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a044_solid_background_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition};
    const TOOL: &str = "set_section_solid_background";
    const PROMPT: &str = OpenAiResponses::SOLID_BACKGROUND_PROMPT;
    on_test_desktop("OpenAiSolidBackground", |desktop| {
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("policy.json");
        let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let mut fixture = jueony_editor_native::open();
        let blank = fixture.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph, byte: 0 };
        let text = fixture.paste_body(blank, at, at, "첫째이웃").unwrap().version;
        let split = fixture.insert_section_break(text, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
        let neighbor = Some([0x44, 0x55, 0x66]);
        let original = fixture.set_section_solid_background(split, 0, Some([0x11, 0x22, 0x33])).unwrap();
        let original = fixture.set_section_solid_background(original, 1, neighbor).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = fixture.encode_document(original, format).unwrap();
            for scenario in ["deny-send", "wrong-args", "decline", "stale-edit", "stale-tab", "stale-source", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let before = state.preview.borrow().current_solid_background(None).unwrap();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_solid_background)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelSolidBackground);
                if scenario == "deny-send" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_request());
                    assert_eq!(state.preview.borrow().current_solid_background(None), Ok(before));
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                    continue;
                }
                let args = if scenario == "wrong-args" { json!({"slot":0,"rgb":"#000000","section":1}) } else { json!({"slot":0}) };
                let response = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"solid","name":TOOL,"arguments":args.to_string(),
                }]}).to_string();
                let (port, wire, server) = openai_server(response.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                assert_eq!(payload["input"], PROMPT);
                assert_eq!(payload["tools"][0]["name"], TOOL);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
                assert!(!payload.to_string().contains("AABBCC"));
                assert!(!payload.to_string().contains("112233"));
                server.join().unwrap();
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-edit" {
                    assert!(state.preview.borrow_mut().committed_unit('x' as u16));
                } else if scenario == "stale-tab" {
                    let twin = scratch.path().join(format!("twin.{ext}"));
                    std::fs::write(&twin, &bytes).unwrap();
                    assert!(state.create_document_tab(owner, Some(twin)));
                } else if scenario == "stale-source" {
                    std::fs::write(&path, b"synthetic disk replacement").unwrap();
                }
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
                let should_review = matches!(scenario, "decline" | "apply");
                assert_eq!(REVIEW_ACTION.take().is_none(), should_review);
                if should_review {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("#112233") && new.contains("#AABBCC"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                    let after = state.preview.borrow().current_solid_background(None).unwrap();
                    assert_eq!(after.0.0.revision, before.0.0.revision + 1);
                    assert_eq!(after.1, Some([0xAA, 0xBB, 0xCC]));
                    let output = scratch.path().join(format!("saved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut reopened = jueony_editor_native::open();
                    let version = reopened.open_file(output).unwrap();
                    assert_eq!(reopened.section_solid_background(version, 0).unwrap(), after.1);
                    assert_eq!(reopened.section_solid_background(version, 1).unwrap(), neighbor);
                    assert_eq!(reopened.paragraph(version, Paragraph { section: 1, index: 0 }), Ok("이웃"));
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(state.preview.borrow().current_solid_background(None).unwrap().1, before.1);
                    let undo = scratch.path().join(format!("background-undo.{ext}"));
                    state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
                    let restored = reopened.open_file(undo).unwrap();
                    assert_eq!(reopened.section_solid_background(restored, 0).unwrap(), before.1);
                    assert_eq!(reopened.section_solid_background(restored, 1).unwrap(), neighbor);
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                        Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if scenario != "stale-tab" {
                    assert_eq!(state.preview.borrow().current_solid_background(None).unwrap().1, before.1);
                }
                if scenario == "stale-source" {
                    assert_eq!(std::fs::read(&path).unwrap(), b"synthetic disk replacement");
                } else {
                    assert_eq!(std::fs::read(&path).unwrap(), bytes);
                }
                println!("A044 {ext} {scenario}: verified");
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}

unsafe extern "system" fn drive_master_line(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    let value = if timer == 150 { windows::core::w!("첫째\u{2028}둘째") } else { windows::core::w!("LOCAL_NEW_바탕쪽") };
    if unsafe { SetDlgItemTextW(dialog, 610, value) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a045_master_line_menu() {
    on_test_desktop("OpenAiMasterLine", |desktop| exercise_master_line_wire(desktop, false));
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a046_delete_master_line_menu() {
    on_test_desktop("OpenAiDeleteMasterLine", |desktop| exercise_master_line_wire(desktop, true));
}

fn exercise_master_line_wire(desktop: usize, delete: bool) {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, PageLength, Paragraph, TextPosition};
    let (task, command, tool, prompt, replacement) = if delete {
        ("A046", MenuCommand::ModelDeleteMasterLine, "delete_section_master_line", OpenAiResponses::DELETE_MASTER_LINE_PROMPT, None)
    } else {
        ("A045", MenuCommand::ModelMasterLine, "set_section_master_line", OpenAiResponses::MASTER_LINE_PROMPT, Some("LOCAL_NEW_바탕쪽"))
    };
    use windows::Win32::Foundation::HANDLE;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let window = Window::create().unwrap();
    let state = &window.state;
    let owner = window.hwnd;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.path().join("policy.json");
    let destination = ModelSelection::openai(MODEL.into()).unwrap().destination();
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":destination,"uploads":["prompt"],
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    let mut fixture = jueony_editor_native::open();
    let blank = fixture.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph, byte: 0 };
    let body = fixture.paste_body(blank, at, at, "대상 본문이웃 본문").unwrap().version;
    let split = fixture.insert_section_break(body, TextPosition { paragraph, byte: "대상 본문".len() }).unwrap().version;
    let original = fixture.set_section_master_line(split, 0, Some("LOCAL_OLD_바탕쪽")).unwrap();
    let original = fixture.set_section_master_position(original, 0, PageLength(4500)).unwrap();
    let original = fixture.set_section_master_line(original, 1, Some("LOCAL_NEIGHBOR_바탕쪽")).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = fixture.encode_document(original, format).unwrap();
        let mut complex = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
        complex.set_section_master_text(0, Some(&rhwp_wrap::MasterPageText {
            text: "첫 줄\n둘째 줄".into(),
            x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
            font_size: 1000, color: [0; 3], bold: false,
        })).unwrap();
        let complex_format = if ext == "hwp" { rhwp_wrap::DocumentFormat::Hwp } else { rhwp_wrap::DocumentFormat::Hwpx };
        let complex_bytes = complex.encode(complex_format).unwrap();
        let protected = scratch.path().join(format!("protected-master.{ext}"));
        std::fs::write(&protected, &complex_bytes).unwrap();
        assert!(state.create_document_tab(owner, Some(protected.clone())));
        assert_eq!(state.preview.borrow().current_master_line(), Err(jueony_editor_native::DocumentError::Unsupported));
        let version = state.preview.borrow().body_insertion().unwrap().0;
        menu(owner, command);
        assert!(!state.model_session.has_request());
        assert_eq!(state.preview.borrow().body_insertion().unwrap().0, version);
        assert_eq!(std::fs::read(protected).unwrap(), complex_bytes);
        println!("{task} {ext} protected-master: verified");
        if delete {
            let empty = scratch.path().join(format!("empty-master.{ext}"));
            let empty_version = fixture.create_document().unwrap();
            let empty_bytes = fixture.encode_document(empty_version, format).unwrap();
            std::fs::write(&empty, &empty_bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(empty.clone())));
            let before = state.preview.borrow().current_master_line().unwrap();
            assert_eq!(before.1, None);
            menu(owner, command);
            assert!(!state.model_session.has_request());
            assert_eq!(state.preview.borrow().current_master_line(), Ok(before));
            assert_eq!(std::fs::read(empty).unwrap(), empty_bytes);
            println!("{task} {ext} empty-master: verified");
        }
        for scenario in ["multiline", "deny-send", "wrong-args", "wrong-tool", "decline", "stale-edit", "stale-tab",
            "stale-source", "stale-after-approval", "apply"] {
            if delete && scenario == "multiline" { continue; }
            let path = scratch.path().join(format!("{scenario}.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let before = state.preview.borrow().current_master_line().unwrap();
            if !delete {
                let timer = unsafe { SetTimer(Some(owner), if scenario == "multiline" { 150 } else { 149 }, 25, Some(drive_master_line)) };
                assert_ne!(timer, 0);
            }
            let invoke = || menu(owner, command);
            if matches!(scenario, "multiline" | "deny-send") {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let port = listener.local_addr().unwrap().port();
                OPENAI_WIRE.set(Some(port));
                if scenario == "multiline" { invoke(); } else { decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke); }
                assert_eq!(OPENAI_WIRE.take(), Some(port));
                assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                assert!(!state.model_session.has_request());
                assert_eq!(state.preview.borrow().current_master_line(), Ok(before));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                println!("{task} {ext} {scenario}: verified");
                continue;
            }
            let args = if scenario == "wrong-args" { json!({"slot":0,"text":"provider injection","section":1}) } else { json!({"slot":0}) };
            let reply_tool = if scenario == "wrong-tool" {
                if delete { "set_section_master_line" } else { "delete_section_master_line" }
            } else { tool };
            let response = json!({"status":"completed","output":[{
                "type":"function_call","status":"completed","call_id":"solid","name":reply_tool,"arguments":args.to_string(),
            }]}).to_string();
            let (port, wire, server) = openai_server(response.into_bytes(), false);
            OPENAI_WIRE.set(Some(port));
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
            let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
            assert_eq!(payload["input"], prompt);
            assert_eq!(payload["tools"][0]["name"], tool);
            assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
            assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false);
            assert!(!payload.to_string().contains("LOCAL_NEW_"));
            assert!(!payload.to_string().contains("LOCAL_OLD_"));
            server.join().unwrap();
            wait_for_worker(state);
            let worker = state.model_session.test_worker().unwrap().id;
            if scenario == "stale-edit" {
                assert!(state.preview.borrow_mut().committed_unit('x' as u16));
            } else if scenario == "stale-tab" {
                let twin = scratch.path().join(format!("twin.{ext}"));
                std::fs::write(&twin, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(twin.clone())));
                assert_eq!(std::fs::read(twin).unwrap(), bytes);
            } else if scenario == "stale-source" {
                std::fs::write(&path, &complex_bytes).unwrap();
            }
            let approved = matches!(scenario, "apply" | "stale-after-approval");
            REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
            let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
            let should_review = scenario == "decline" || approved;
            assert_eq!(REVIEW_ACTION.take().is_none(), should_review);
            if should_review {
                let [_, old, new] = OBSERVED.take().unwrap();
                assert!(old.contains("LOCAL_OLD_바탕쪽") && new.contains(replacement.unwrap_or("바탕쪽 문구 없음")));
            }
            let mut msg = MSG::default();
            let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
            assert_eq!(queued, approved);
            if scenario == "stale-after-approval" {
                std::fs::write(&path, &complex_bytes).unwrap();
                unsafe { DispatchMessageW(&msg); }
                assert_eq!(state.preview.borrow().current_master_line(), Ok(before.clone()));
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                    Err(jueony_editor_native::DocumentError::HistoryUnavailable));
            } else if queued {
                unsafe { DispatchMessageW(&msg); }
                let after = state.preview.borrow().current_master_line().unwrap();
                assert_eq!(after.0.0.revision, before.0.0.revision + 1);
                assert_eq!(after.1.as_deref(), replacement);
                let output = scratch.path().join(format!("saved.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reopened = jueony_editor_native::open();
                let version = reopened.open_file(output).unwrap();
                assert_eq!(reopened.section_master_line(version, 0).unwrap(), after.1);
                if !delete {
                    assert_eq!(reopened.section_master_position(version, 0), Ok(PageLength(4500)));
                }
                assert_eq!(reopened.section_master_line(version, 1).unwrap().as_deref(), Some("LOCAL_NEIGHBOR_바탕쪽"));
                assert_eq!(reopened.paragraph(version, Paragraph { section: 1, index: 0 }), Ok("이웃 본문"));
                let source = reopened.open_file(path.clone()).unwrap();
                assert_eq!(reopened.page_layout(version, 1..2), reopened.page_layout(source, 1..2));
                menu(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().current_master_line().unwrap().1, before.1);
                let undo = scratch.path().join(format!("undo-master.{ext}"));
                state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
                let restored = reopened.open_file(undo).unwrap();
                assert_eq!(reopened.section_master_line(restored, 0).unwrap(), before.1);
                assert_eq!(reopened.section_master_position(restored, 0), Ok(PageLength(4500)));
                assert_eq!(reopened.page_layout(restored, 1..2), reopened.page_layout(source, 1..2));
                assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
                    Err(jueony_editor_native::DocumentError::HistoryUnavailable));
            } else if scenario != "stale-tab" {
                assert_eq!(state.preview.borrow().current_master_line().unwrap().1, before.1);
            }
            let expected = if matches!(scenario, "stale-source" | "stale-after-approval") { &complex_bytes } else { &bytes };
            assert_eq!(&std::fs::read(&path).unwrap(), expected);
            println!("{task} {ext} {scenario}: verified");
        }
    }
    set_institutional_policy_fixture(None);
    FIXTURE.take();
}

unsafe extern "system" fn drive_style_rename_name(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::w!("로컬 새 이름")) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_openai_a009_release_menu() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::{DocumentFormat, Paragraph};
    on_test_desktop("OpenAiStyleRenameRelease", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("policy.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
            "uploads":["prompt"],
        }]}).to_string()).unwrap();
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let canonical = seed.encode_document(blank, DocumentFormat::Hwpx).unwrap();
        let blank = seed.open_document(&canonical).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = jueony_editor_native::TextPosition { paragraph, byte: 0 };
        let text = seed.paste_body(blank, at, at, "로컬 원문").unwrap().version;
        let (styled, id) = seed.create_paragraph_style(text, 0, "로컬 원래 이름").unwrap();
        let source = seed.set_paragraph_style(styled, paragraph, id).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            for scenario in ["deny-send", "decline", "stale-tab", "apply"] {
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = || state.preview.borrow().text_snapshot().unwrap().version;
                let before = version();
                let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_style_rename_name)) };
                assert_ne!(timer, 0);
                let invoke = || menu(owner, MenuCommand::ModelStyleRename);
                if scenario == "deny-send" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, ProviderId::OpenAiResponses, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(version(), before);
                    continue;
                }
                let reply = json!({"status":"completed","output":[{
                    "type":"function_call","status":"completed","call_id":"release_style_rename",
                    "name":"rename_paragraph_style","arguments":"{\"slot\":0}",
                }]}).to_string();
                let (port, wire, server) = openai_server(reply.into_bytes(), false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(payload["input"], OpenAiResponses::STYLE_RENAME_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                assert!(!payload.to_string().contains("로컬 새 이름"));
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                if scenario == "stale-tab" {
                    assert!(state.create_document_tab(owner, None));
                }
                REVIEW_ACTION.set(Some((scenario == "apply", Instant::now() + Duration::from_secs(5))));
                let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(review_timer, 0);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), review_timer); }
                assert_eq!(REVIEW_ACTION.take().is_some(), scenario == "stale-tab");
                if scenario != "stale-tab" {
                    let [_, old, new] = OBSERVED.take().unwrap();
                    assert!(old.contains("로컬 원래 이름"));
                    assert!(new.contains("로컬 새 이름"));
                    assert!(new.contains(&format!("스타일 ID {id}")));
                    assert!(new.contains("구역 1 문단 1"));
                }
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, scenario == "apply");
                if queued {
                    unsafe { DispatchMessageW(&msg); DispatchMessageW(&msg); }
                    assert_eq!(version().revision, before.revision + 1);
                    let mut reopened = jueony_editor_native::open();
                    for (label, name) in [("approved", "로컬 새 이름"), ("undone", "로컬 원래 이름")] {
                        let output = scratch.path().join(format!("{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let revision = reopened.open_file(output).unwrap();
                        assert!(reopened.paragraph_style_declarations(revision).unwrap().contains(&(id, name.into())));
                        assert_eq!(reopened.paragraph_style(revision, paragraph), Ok(id));
                        assert_eq!(reopened.paragraph(revision, paragraph), Ok("로컬 원문"));
                        if label == "approved" { menu(owner, MenuCommand::Undo); }
                    }
                } else if scenario == "decline" {
                    assert_eq!(version(), before);
                }
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
        }
        set_institutional_policy_fixture(None);
        FIXTURE.take();
    });
}
