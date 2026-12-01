//! A016, A017 and N012 through their AI menus on an isolated desktop with the OpenAI
//! loopback. Each case runs in HWP and HWPX: the menu is driven, the strict request is
//! answered by the loopback, the structured review is declined once and approved once,
//! and the approved edit is applied once, saved, reopened and undone once.

use super::*;
use crate::window::window_test_state::{Restore, test_profile};
use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, ParagraphTabStop, ParagraphTabs,
    model_runtime::OPENAI_BOOKMARK_MODEL as MODEL,
};
use serde_json::{Value, json};

const TARGET: &str = "한🙂선택";
const TEXT: &str = "가한🙂선택끝";
const NEIGHBOR_TEXT: &str = "이웃";
const FILL: [u8; 3] = [22, 48, 80];
const NEIGHBOR_FILL: [u8; 3] = [90, 110, 130];
const LINE: [u8; 3] = [0x12, 0x34, 0x56];
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn a016_agent_window_clears_background_and_border_in_both_formats() {
    on_test_desktop("A016AgentWindow", |desktop| {
        exercise_paragraph(desktop, &[ParagraphCase::ClearBackground, ParagraphCase::ClearBorder]);
    });
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn a017_agent_window_proposes_a_whole_tab_list_in_both_formats() {
    on_test_desktop("A017AgentWindow", |desktop| exercise_paragraph(desktop, &[ParagraphCase::TabList]));
}

#[derive(Clone, Copy, Debug)]
enum ParagraphCase {
    ClearBackground,
    ClearBorder,
    TabList,
}

/// The window, profile, workspace, OpenAI preference and institution policy every case
/// uses, with the shared watchdog that cancels a dialog nothing answers. Bind the returned
/// values in order so they drop in reverse: the watchdog, the window, the profile and
/// then the scratch directory.
fn setup(desktop: usize, context: fn() -> String)
    -> (tempfile::TempDir, Restore, Window, crate::file_dialog::modal_test::ModalWatchdog)
{
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    use windows::Win32::Foundation::HANDLE;
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
    let scratch = tempfile::tempdir().unwrap();
    let profile_guard = test_profile(Some(scratch.path().to_owned()));
    let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
    let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
    WorkspaceStore::open(&workspace_path).unwrap()
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 현재 업무" }).unwrap();
    let window = Window::create().unwrap();
    let (state, owner) = (&window.state, window.hwnd);
    state.load_view_profile(profile);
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
    let policy = scratch.path().join("policy.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
        "uploads":["prompt"],
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    let watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, context);
    (scratch, profile_guard, window, watchdog)
}

fn teardown() {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    set_institutional_policy_fixture(None);
    FIXTURE.take();
}

/// Opens `bytes` in a new tab with the caret in the first paragraph.
fn open_case(window: &Window, path: &std::path::Path, bytes: &[u8]) -> DocumentVersion {
    std::fs::write(path, bytes).unwrap();
    assert!(window.state.create_document_tab(window.hwnd, Some(path.to_owned())));
    let mut preview = window.state.preview.borrow_mut();
    preview.find_body(TARGET, crate::find_dialog::FindDirection::Backward).unwrap();
    preview.move_horizontal(Left, false);
    preview.text_snapshot().unwrap().version
}

/// Drives one AI menu request through consent and the loopback reply, then answers the
/// structured review. Returns the request body, the review dialog's title, before and
/// after text, and the queued apply message when the review was approved.
fn review(window: &Window, invoke: impl FnOnce(), tool: &str, arguments: &str, approve: bool)
    -> (Value, [String; 3], Option<MSG>)
{
    let (state, owner) = (&window.state, window.hwnd);
    let reply = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":"nr11_agent_window","name":tool,"arguments":arguments,
    }]}).to_string();
    let (port, wire, server) = openai_server(reply.into_bytes(), false);
    OPENAI_WIRE.set(Some(port));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, invoke);
    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    server.join().unwrap();
    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
    assert_ne!(timer, 0);
    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
    assert!(REVIEW_ACTION.take().is_none(), "the structured review did not open: {:?}", state.preview.borrow().notice());
    let observed = OBSERVED.take().expect("structured review text");
    let mut message = MSG::default();
    let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    assert_eq!(queued, approve, "apply queued only after approval");
    (payload, observed, queued.then_some(message))
}

/// Applies a queued approval once (the second dispatch finds nothing to apply) and checks
/// that it is one edit. A declined review leaves the version as it was.
fn apply_queued(window: &Window, queued: Option<MSG>, before: DocumentVersion, label: &str) {
    let version = || window.state.preview.borrow().text_snapshot().unwrap().version;
    match queued {
        Some(message) => {
            unsafe { DispatchMessageW(&message); DispatchMessageW(&message); }
            assert_eq!(version().revision, before.revision + 1, "{label}: {:?}", window.state.preview.borrow().notice());
        }
        None => assert_eq!(version(), before, "{label}: a declined review must not edit"),
    }
}

/// Saves the live document after the review and, when it was approved, again after one
/// Undo. `check` receives each reopened copy and whether the edit is in it.
fn save_reopen_and_undo(
    window: &Window, scratch: &std::path::Path, label: &str, ext: &str, approved: bool,
    check: impl Fn(&jueony_editor_native::Jueony, DocumentVersion, bool),
) {
    let phases: &[(&str, bool)] = if approved { &[("applied", true), ("undone", false)] } else { &[("declined", false)] };
    for &(phase, changed) in phases {
        if phase == "undone" {
            menu(window.hwnd, MenuCommand::Undo);
        }
        let output = scratch.join(format!("{label}-{phase}.{ext}"));
        window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
        let mut opened = jueony_editor_native::open();
        let saved = opened.open_file(output).unwrap();
        assert_eq!(opened.paragraph(saved, BODY), Ok(TEXT));
        check(&opened, saved, changed);
    }
    assert_eq!(window.state.preview.borrow_mut().test_read_loop_undo(), Err(DocumentError::HistoryUnavailable),
        "{label}: exactly one undo step");
}

fn close_case(window: &Window, home: crate::document_tabs::DocumentTabId) {
    assert!(!window.state.preview.borrow().has_unsaved_changes(), "case left a dirty tab");
    window.state.close_active_tab(window.hwnd);
    assert_eq!(window.state.active_document_tab(), Some(home));
}

fn exercise_paragraph(desktop: usize, cases: &[ParagraphCase]) {
    let (scratch, _profile, window, _watchdog) =
        setup(desktop, || "A016/A017 agent window: menu, consent, review and apply steps".to_owned());
    let state = &window.state;
    let neighbor = Paragraph { index: 1, ..BODY };
    let at = |byte| TextPosition { paragraph: BODY, byte };
    // Plain body text reopened from HWPX before any decoration, as in the A016/A017 fixtures.
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let plain = seed.paste_body(blank, at(0), at(0), &format!("{TEXT}\n{NEIGHBOR_TEXT}")).unwrap().version;
    let plain = seed.open_document(&seed.encode_document(plain, DocumentFormat::Hwpx).unwrap()).unwrap();
    let decorated = seed.set_paragraph_solid_background(plain, BODY, FILL).unwrap();
    let decorated = seed.set_paragraph_solid_background(decorated, neighbor, NEIGHBOR_FILL).unwrap();
    let decorated = seed.set_paragraph_solid_border(decorated, BODY, LINE).unwrap();
    let plain_tabs = seed.paragraph_tabs(plain, BODY).unwrap();
    let neighbor_tabs = seed.paragraph_tabs(plain, neighbor).unwrap();
    let wanted_tabs = ParagraphTabs {
        auto_left: false,
        auto_right: true,
        stops: vec![
            ParagraphTabStop { position: 7200, alignment: 0, leader: 0 },
            ParagraphTabStop { position: 14400, alignment: 1, leader: 1 },
        ],
    };
    let home = state.active_document_tab().expect("initial tab");

    for (format, ext) in FORMATS {
        for &case in cases {
            // The local input, the source and the end of the review's "after" text.
            let (input, source, after) = match case {
                ParagraphCase::ClearBackground => ("10 없음", decorated, "문단 배경 없음"),
                ParagraphCase::ClearBorder => ("12 없음", decorated, "문단 실선 테두리 없음"),
                ParagraphCase::TabList => (
                    "14 자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0; 14400:오른쪽:1", plain, "14400 HWPUNIT · 정렬 1 · 채움 1",
                ),
            };
            let bytes = seed.encode_document(source, format).unwrap();
            for approve in [false, true] {
                let label = format!("{case:?}-{approve}-{ext}");
                let path = scratch.path().join(format!("{label}.{ext}"));
                let before = open_case(&window, &path, &bytes);
                let invoke = || super::super::super::window_tabs_test::answer_single_line_dialog(
                    &window, MenuCommand::ModelBodyParagraphFormat, "본문 문단 서식", Some(input));
                let (payload, [_, old, new], queued) =
                    review(&window, invoke, "set_body_paragraph_format", "{\"slot\":0}", approve);
                assert_eq!(payload["input"], OpenAiResponses::BODY_PARAGRAPH_FORMAT_PROMPT);
                assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}));
                let sent = payload.to_string();
                for local in [TARGET, "없음", "7200", "14400"] {
                    assert!(!sent.contains(local), "{label}: {local} reached the model");
                }
                assert!(old.contains("구역 1 · 문단 1"), "{label}: {old}");
                assert!(new.ends_with(after), "{label}: {new}");
                apply_queued(&window, queued, before, &label);
                save_reopen_and_undo(&window, scratch.path(), &label, ext, approve, |opened, saved, changed| {
                    assert_eq!(opened.paragraph(saved, neighbor), Ok(NEIGHBOR_TEXT));
                    match case {
                        ParagraphCase::ClearBackground => {
                            assert_eq!(opened.paragraph_solid_background(saved, BODY), Ok((!changed).then_some(FILL)));
                            assert_eq!(opened.paragraph_solid_border(saved, BODY), Ok(Some(LINE)));
                        }
                        ParagraphCase::ClearBorder => {
                            assert_eq!(opened.paragraph_solid_border(saved, BODY), Ok((!changed).then_some(LINE)));
                            assert_eq!(opened.paragraph_solid_background(saved, BODY), Ok(Some(FILL)));
                        }
                        ParagraphCase::TabList => {
                            let expected = if changed { &wanted_tabs } else { &plain_tabs };
                            assert_eq!(opened.paragraph_tabs(saved, BODY).as_ref(), Ok(expected));
                            assert_eq!(opened.paragraph_tabs(saved, neighbor).as_ref(), Ok(&neighbor_tabs));
                        }
                    }
                    if !matches!(case, ParagraphCase::TabList) {
                        assert_eq!(opened.paragraph_solid_background(saved, neighbor), Ok(Some(NEIGHBOR_FILL)));
                    }
                });
                assert_eq!(std::fs::read(&path).unwrap(), bytes, "{label}: the source file changed");
                close_case(&window, home);
                println!("{label}: verified");
            }
        }
    }
    teardown();
}

const CHARACTER_STYLE: &str = "합성 업무 강조";

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n012_agent_window_changes_a_character_style_definition_in_both_formats() {
    on_test_desktop("N012AgentWindow", exercise_character_style);
}

/// N012 through menu 2133: the style is chosen locally, one strict
/// `set_character_style_definition` turn returns the change over the loopback, and the
/// review lists the linked range before the definition changes once.
fn exercise_character_style(desktop: usize) {
    use jueony_editor_native::{FontWeight, TextRange};

    let (scratch, _profile, window, _watchdog) =
        setup(desktop, || "N012 agent window: menu, style name, consent, review and apply steps".to_owned());
    let state = &window.state;
    let at = |byte| TextPosition { paragraph: BODY, byte };
    let linked = TextRange { paragraph: BODY, bytes: "가".len().."가".len() + TARGET.len() };
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let plain = seed.paste_body(blank, at(0), at(0), &format!("{TEXT}\n{NEIGHBOR_TEXT}")).unwrap().version;
    let plain = seed.open_document(&seed.encode_document(plain, DocumentFormat::Hwpx).unwrap()).unwrap();
    let (styled, _) = seed.create_owned_body_character_style(plain, linked.clone(), CHARACTER_STYLE, true).unwrap();
    let arguments = json!({
        "style": CHARACTER_STYLE, "bold": true, "italic": null, "underline": null, "strikethrough": null,
        "size_pt": null, "color": null,
    }).to_string();
    let home = state.active_document_tab().expect("initial tab");

    for (format, ext) in FORMATS {
        let bytes = seed.encode_document(styled, format).unwrap();
        for approve in [false, true] {
            let label = format!("N012-{approve}-{ext}");
            let path = scratch.path().join(format!("{label}.{ext}"));
            let before = open_case(&window, &path, &bytes);
            let invoke = || super::super::super::window_tabs_test::answer_single_line_dialog(
                &window, MenuCommand::ModelCharacterStyleDefinition, "글자 스타일 정의 변경", Some(CHARACTER_STYLE));
            let (payload, [_, old, new], queued) =
                review(&window, invoke, "set_character_style_definition", &arguments, approve);
            assert_eq!(payload["tools"][0]["name"], "set_character_style_definition");
            assert_eq!(payload["tools"][0]["strict"], true);
            let sent = payload.to_string();
            assert!(sent.contains(CHARACTER_STYLE), "{label}: the chosen style name was not sent");
            for local in [TARGET, NEIGHBOR_TEXT] {
                assert!(!sent.contains(local), "{label}: body text {local} reached the model");
            }
            assert!(old.contains(&format!("본문 · 구역 1 문단 1: {TARGET}")), "{label}: {old}");
            assert!(new.ends_with("정의 변경: 굵게"), "{label}: {new}");
            apply_queued(&window, queued, before, &label);
            save_reopen_and_undo(&window, scratch.path(), &label, ext, approve, |opened, saved, changed| {
                let weight = |byte| opened.body_character_format_at(saved, at(byte)).unwrap().weight;
                let linked_weight = if changed { FontWeight::Bold } else { FontWeight::Regular };
                assert_eq!(weight(linked.bytes.start), linked_weight, "{label}");
                assert_eq!(weight(0), FontWeight::Regular, "{label}: text outside the linked range");
                let styles = opened.character_style_declarations(saved).unwrap();
                assert!(styles.iter().any(|(_, name)| name == CHARACTER_STYLE), "{label}");
            });
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{label}: the source file changed");
            close_case(&window, home);
            println!("{label}: verified");
        }
    }
    teardown();
}
