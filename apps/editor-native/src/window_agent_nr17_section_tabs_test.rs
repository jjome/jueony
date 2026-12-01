//! NR-17 agent window tests of the section default tab command ("OpenAI 현재 구역 기본 탭 간격
//! 제안…"): the menu opens the spacing dialog and the network review, the model answers over the
//! OpenAI loopback, and the change review is declined once and approved; the result is checked
//! and undone once, in HWP and HWPX. Each test runs in its own isolated desktop process under the
//! shared modal watchdog.

use super::*;
use jueony_editor_native::{PageLength, model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, OpenAiResponses}};
use serde_json::{Value, json};

/// The spacing typed into the dialog. It never leaves the computer: the model only confirms slot 0.
const SPACING: &str = "6500";
const GOAL: PageLength = PageLength(6500);
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

/// Types the proposed spacing into the section tab dialog and confirms it.
unsafe extern "system" fn drive_spacing(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    if unsafe { SetDlgItemTextW(dialog, 610, windows::core::w!("6500")) }.is_err() { return; }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}

/// The OpenAI preference, synthetic key and institutional policy the command needs.
fn model_fixture(state: &WindowState, directory: &std::path::Path) {
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: directory.to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = directory.join("policy.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
        "uploads":["prompt"],
    }]}).to_string()).unwrap();
    super::super::window_institution_policy_test::set_institutional_policy_fixture(Some(policy.into_os_string()));
}

fn clear_model_fixture() {
    super::super::window_institution_policy_test::set_institutional_policy_fixture(None);
    FIXTURE.take();
}

/// Two sections, the first with its own tab stop, as the A042 window test uses.
fn two_sections(format: DocumentFormat) -> Vec<u8> {
    use jueony_editor_native::{ParagraphTabStop, ParagraphTabs, TextPosition};
    let mut seed = jueony_editor_native::open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let blank = seed.create_document().unwrap();
    let body = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째이웃",
    }).unwrap();
    let split = seed.insert_section_break(body, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
    let stops = ParagraphTabs { stops: vec![ParagraphTabStop { position: 18000, alignment: 0, leader: 0 }], ..Default::default() };
    let fixture = seed.set_paragraph_tabs(split, paragraph, stops).unwrap();
    seed.encode_document(fixture, format).unwrap()
}

/// Runs the menu command once: the spacing dialog, the network review, the loopback answer and
/// the change review answered with `accept`. Returns the queued apply when it was approved.
fn propose(state: &WindowState, owner: HWND, before: PageLength, accept: bool) -> Option<MSG> {
    let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(drive_spacing)) };
    assert_ne!(timer, 0);
    let reply = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":"nr17_section_tabs",
        "name":"set_section_default_tabs","arguments":"{\"slot\":0}",
    }]}).to_string();
    let (port, wire, server) = openai_server(reply.into_bytes(), false);
    OPENAI_WIRE.set(Some(port));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
        || menu(owner, MenuCommand::ModelSectionTabs));
    unsafe { let _ = KillTimer(Some(owner), timer); }
    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    server.join().unwrap();
    assert_eq!(payload["input"], OpenAiResponses::SECTION_TABS_PROMPT);
    assert_eq!(payload["tools"][0]["name"], "set_section_default_tabs");
    assert!(!payload.to_string().contains(SPACING), "the proposed spacing stays local");
    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
    let review = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
    assert_ne!(review, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), review);
    }
    crate::window::window_tabs_test::fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "the change review opened and was answered");
    let [_, old, new] = OBSERVED.take().unwrap();
    assert!(old.contains("1구역") && old.contains(&format!("{} HWPUNIT", before.0)), "{old}");
    assert!(new.contains("1구역") && new.contains("6500 HWPUNIT"), "{new}");
    let mut queued = MSG::default();
    let found = unsafe {
        PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
    }.as_bool();
    assert_eq!(found, accept, "only an approved change is queued");
    assert!(accept || state.preview.borrow().notice() == Some("AI 제안 적용을 취소했습니다."));
    found.then_some(queued)
}

/// G068: an approved section tab change whose page fails to render after it was drawn is not
/// recorded; the page on screen stays the one from before and nothing can be undone. A second
/// approval applies once with its page, saves with the new spacing and is undone once.
#[test]
fn g068_agent_window_section_tabs_failed_render_keeps_the_page_then_applies_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "g068_agent_window_section_tabs_failed_render_keeps_the_page_then_applies_and_undoes_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let (state, owner) = (&window.state, window.hwnd);
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(
            owner, || "G068 agent section tab window steps".to_owned(),
        );
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        model_fixture(state, scratch.path());
        for (format, ext) in FORMATS {
            let bytes = two_sections(format);
            let path = scratch.path().join(format!("g068.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let (before, section, spacing) = state.preview.borrow().current_section_tabs().unwrap();
            assert_eq!(section, 0);
            let page = state.preview.borrow().page().cloned();
            assert!(page.is_some(), "{ext}: the first page is shown");

            // Declined once: nothing is queued or changed.
            assert!(propose(state, owner, spacing, false).is_none());
            assert_eq!(state.preview.borrow().current_section_tabs(), Ok((before, 0, spacing)));

            // Approved, but the page of the changed document fails to render.
            crate::preview::FAIL_NEXT_SECTION_TABS_RENDER.set(true);
            let queued = propose(state, owner, spacing, true).unwrap();
            unsafe { DispatchMessageW(&queued); }
            assert!(!crate::preview::FAIL_NEXT_SECTION_TABS_RENDER.get(), "{ext}: the failing render was reached");
            {
                let preview = state.preview.borrow();
                assert_eq!(preview.current_section_tabs(), Ok((before, 0, spacing)), "{ext}: nothing was recorded");
                assert_eq!(preview.page().cloned(), page, "{ext}: the page from before stays on screen");
                assert!(preview.notice().is_some_and(|notice| notice != "AI 제안을 본문에 적용했습니다."), "{ext}");
            }
            menu(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(before), "{ext}: the refused change left no Undo step");

            // Approved again: applied once with its page; the second delivery is ignored.
            let queued = propose(state, owner, spacing, true).unwrap();
            unsafe {
                DispatchMessageW(&queued);
                DispatchMessageW(&queued);
            }
            let (applied, _, current) = state.preview.borrow().current_section_tabs().unwrap();
            assert_eq!((applied.revision, current), (before.revision + 1, GOAL), "{ext}");
            assert!(state.preview.borrow().page().is_some());
            let copy = scratch.path().join(format!("g068-approved.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let saved = reader.open_file(copy).unwrap();
            assert_eq!(reader.section_default_tab_spacing(saved, 0), Ok(GOAL));

            // One Undo returns to the old spacing; saving it leaves nothing for the close to ask.
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, spacing, "{ext}");
            state.preview.borrow_mut().save_file().unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{ext}: the source was never written");
        }
        clear_model_fixture();
    });
}

/// Two sections, the first with an unresolved tab, as the G069 storage test uses.
const UNRESOLVED_TAB: &[u8] = include_bytes!("../tests/fixtures/section-default-tabs.hwpx");

/// Checks each section's saved default tab (`tabStopVal` in HWPUNIT, `tabStop` twice that) and
/// that no unresolved tab keeps a line cache. Returns how many unresolved tabs were found.
fn hwpx_tabs(bytes: &[u8], expected: &[u32]) -> usize {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut unresolved = 0;
    for (index, spacing) in expected.iter().enumerate() {
        let mut xml = String::new();
        archive.by_name(&format!("Contents/section{index}.xml")).unwrap().read_to_string(&mut xml).unwrap();
        let section = roxmltree::Document::parse(&xml).unwrap();
        let definition = section.descendants().find(|node| node.has_tag_name("secPr")).unwrap();
        assert_eq!(definition.attribute("tabStopVal").unwrap().parse::<u32>().unwrap(), *spacing);
        assert_eq!(definition.attribute("tabStop").unwrap().parse::<u32>().unwrap(), 2 * spacing);
        assert_eq!(definition.attribute("tabStopUnit"), Some("HWPUNIT"));
        for tab in section.descendants().filter(|node| node.has_tag_name("tab")
            && node.attribute("width") == Some("0") && node.attribute("leader") == Some("0")
            && node.attribute("type") == Some("1"))
        {
            let paragraph = tab.ancestors().find(|node| node.has_tag_name("p")).unwrap();
            assert!(!paragraph.descendants().any(|node| node.has_tag_name("linesegarray")));
            unresolved += 1;
        }
    }
    unresolved
}

/// G069: an approved section tab change is saved to the bound file with the corrected tab
/// values, reopens with them, and one Undo saves and reopens with the old values again.
#[test]
fn g069_agent_window_section_tabs_save_corrected_tab_values_and_undo_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "g069_agent_window_section_tabs_save_corrected_tab_values_and_undo_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let (state, owner) = (&window.state, window.hwnd);
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(
            owner, || "G069 agent section tab window steps".to_owned(),
        );
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        model_fixture(state, scratch.path());
        for (format, ext) in FORMATS {
            let bytes = {
                let mut seed = jueony_editor_native::open();
                let fixture = seed.open_document(UNRESOLVED_TAB).unwrap();
                seed.encode_document(fixture, format).unwrap()
            };
            let path = scratch.path().join(format!("g069.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            let neighbor = {
                let mut reader = jueony_editor_native::open();
                let opened = reader.open_file(path.clone()).unwrap();
                reader.section_default_tab_spacing(opened, 1).unwrap()
            };
            assert!(state.create_document_tab(owner, Some(path.clone())));
            let (before, section, spacing) = state.preview.borrow().current_section_tabs().unwrap();
            assert_eq!(section, 0);
            assert_ne!(spacing, GOAL);

            // Declined once, then approved once and saved to the bound file.
            assert!(propose(state, owner, spacing, false).is_none());
            assert_eq!(state.preview.borrow().current_section_tabs(), Ok((before, 0, spacing)));
            let queued = propose(state, owner, spacing, true).unwrap();
            unsafe { DispatchMessageW(&queued); }
            let (applied, _, current) = state.preview.borrow().current_section_tabs().unwrap();
            assert_eq!((applied.revision, current), (before.revision + 1, GOAL), "{ext}");
            state.preview.borrow_mut().save_file().unwrap();
            let saved = std::fs::read(&path).unwrap();
            if format == DocumentFormat::Hwpx {
                assert!(hwpx_tabs(&saved, &[GOAL.0, neighbor.0]) > 0, "the fixture keeps its unresolved tab");
            }
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_file(path.clone()).unwrap();
            assert_eq!(reader.section_default_tab_spacing(reopened, 0), Ok(GOAL), "{ext}");
            assert_eq!(reader.section_default_tab_spacing(reopened, 1), Ok(neighbor), "{ext}");
            drop(reader);

            // One Undo returns to the old spacing, which saves and reopens as well.
            menu(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().current_section_tabs().unwrap().2, spacing, "{ext}");
            state.preview.borrow_mut().save_file().unwrap();
            let restored = std::fs::read(&path).unwrap();
            if format == DocumentFormat::Hwpx {
                hwpx_tabs(&restored, &[spacing.0, neighbor.0]);
            }
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_file(path.clone()).unwrap();
            assert_eq!(reader.section_default_tab_spacing(reopened, 0), Ok(spacing), "{ext}");
        }
        clear_model_fixture();
    });
}
