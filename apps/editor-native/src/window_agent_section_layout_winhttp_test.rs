//! NR-13 section layout model menus in an isolated window over the model loopback, in HWP and
//! HWPX. Each menu takes its values in local dialogs, sends only its fixed prompt and one-slot
//! tool after the network review, is declined once and approved once in the edit review, saves
//! the approved result, and one Undo restores the document.

use super::*;
use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL as MODEL, OpenAiResponses};
use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;

/// One local dialog answer.
#[derive(Clone, Copy)]
enum Answer {
    /// Text for the single-line field (control 610), then OK.
    Text(&'static str),
    /// The page setup dialog: 200 mm wide, landscape, 25.4 mm left margin, then apply.
    Paper,
}

thread_local! {
    /// The local dialogs still to answer, in order: the dialog title and its answer.
    static ANSWERS: RefCell<VecDeque<(&'static str, Answer)>> = const { RefCell::new(VecDeque::new()) };
}

/// One section layout menu and what its test expects.
struct Case {
    label: &'static str,
    command: MenuCommand,
    prompt: &'static str,
    tool: &'static str,
    seed: fn(&mut Jueony) -> DocumentVersion,
    answers: &'static [(&'static str, Answer)],
    /// Local values and body text that must not reach the model.
    local: &'static [&'static str],
    /// Text the edit review shows for the new value.
    shown: &'static str,
    /// What the menu changes, read from a document.
    read: fn(&Jueony, DocumentVersion) -> String,
    /// Checks the approved file against the original.
    check: fn(&Jueony, DocumentVersion, &Jueony, DocumentVersion),
}

unsafe extern "system" fn answer_local(owner: HWND, message: u32, timer: usize, tick: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};
    let Some((expected, answer)) = ANSWERS.with_borrow(|answers| answers.front().copied()) else {
        unsafe { let _ = KillTimer(Some(owner), timer); }
        return;
    };
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    if String::from_utf16_lossy(&title[..length]) != expected {
        return;
    }
    match answer {
        Answer::Text(text) => {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            if unsafe { SetDlgItemTextW(dialog, 610, windows::core::PCWSTR(wide.as_ptr())) }.is_err() {
                return;
            }
            ANSWERS.with_borrow_mut(|answers| answers.pop_front());
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
        }
        Answer::Paper => {
            if unsafe { SetDlgItemTextW(dialog, 562, windows::core::w!("200")) }.is_err() {
                return;
            }
            ANSWERS.with_borrow_mut(|answers| answers.pop_front());
            unsafe { crate::page_setup_dialog::apply_landscape_in_test(owner, message, timer, tick) };
        }
    }
}

/// Runs the menu once: answers the local dialogs, approves the network review, checks the
/// strict request the loopback received, and answers the edit review with `approve`. Returns
/// the before and after text of the review. An approved apply is dispatched twice; the second
/// finds nothing to apply.
fn propose(state: &WindowState, owner: HWND, case: &Case, approve: bool, ext: &str) -> [String; 2] {
    let label = case.label;
    ANSWERS.with_borrow_mut(|answers| *answers = case.answers.iter().copied().collect());
    let timer = unsafe { SetTimer(Some(owner), 149, 25, Some(answer_local)) };
    assert_ne!(timer, 0);
    let reply = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":label,"name":case.tool,"arguments":"{\"slot\":0}",
    }]}).to_string();
    let (port, wire, server) = openai_server(reply.into_bytes(), false);
    OPENAI_WIRE.set(Some(port));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, case.command));
    unsafe { let _ = KillTimer(Some(owner), timer); }
    assert!(ANSWERS.with_borrow(|answers| answers.is_empty()), "{label} {ext}: every local dialog was answered: {:?}",
        state.preview.borrow().notice());
    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    server.join().unwrap();
    assert_eq!(payload["input"], case.prompt, "{label} {ext}");
    assert_eq!(payload["tools"][0]["name"], case.tool, "{label} {ext}");
    assert_eq!(payload["tools"][0]["parameters"]["properties"], json!({"slot":{"type":"integer","enum":[0]}}), "{label} {ext}");
    assert_eq!(payload["tools"][0]["parameters"]["additionalProperties"], false, "{label} {ext}");
    let sent = payload.to_string();
    for local in case.local {
        assert!(!sent.contains(local), "{label} {ext}: {local} stays on this machine");
    }

    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    let review_timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
    assert_ne!(review_timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), review_timer);
    }
    assert!(REVIEW_ACTION.take().is_none(), "{label} {ext}: the edit review opened and was answered: {:?}",
        state.preview.borrow().notice());
    let [_, old, new] = OBSERVED.take().expect("the edit review text was read");
    let mut queued = MSG::default();
    let applied = unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    assert_eq!(applied, approve, "{label} {ext}: an apply is queued only after approval");
    if applied {
        unsafe {
            DispatchMessageW(&queued);
            DispatchMessageW(&queued);
        }
    }
    assert!(!state.model_session.has_request() && !state.model_session.has_review(), "{label} {ext}");
    [old, new]
}

/// Opens the seeded file in a tab of each format, declines the proposal once, approves it once,
/// checks the saved result and undoes it once.
fn run(case: &Case) {
    use super::super::window_institution_policy_test::set_institutional_policy_fixture;
    let label = case.label;
    let window = Window::create().unwrap();
    let (state, owner) = (&window.state, window.hwnd);
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(
        owner, || "NR-13 section layout agent window steps".to_owned(),
    );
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

    let mut author = jueony_editor_native::open();
    let seeded = (case.seed)(&mut author);
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = author.encode_document(seeded, format).unwrap();
        let path = scratch.path().join(format!("{label}.{ext}"));
        std::fs::write(&path, &bytes).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())), "{label} {ext}");
        let mut source = jueony_editor_native::open();
        let original = source.open_file(path.clone()).unwrap();
        let initial = (case.read)(&source, original);
        let version = || state.preview.borrow().text_snapshot().unwrap().version;
        let before = version();

        let [old, new] = propose(state, owner, case, false, ext);
        assert!(old.contains("1구역") && new.contains(case.shown), "{label} {ext}: the review shows {old:?} → {new:?}");
        assert_eq!(version(), before, "{label} {ext}: a declined review changes nothing");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{label} {ext}");

        let [_, new] = propose(state, owner, case, true, ext);
        assert!(new.contains(case.shown), "{label} {ext}");
        assert_eq!(version().revision, before.revision + 1, "{label} {ext}: one edit");
        let approved = scratch.path().join(format!("{label}-approved.{ext}"));
        state.preview.borrow_mut().save_new_file(approved.clone()).unwrap();
        let mut reader = jueony_editor_native::open();
        let saved = reader.open_file(approved).unwrap();
        (case.check)(&reader, saved, &source, original);
        assert_ne!((case.read)(&reader, saved), initial, "{label} {ext}");

        menu(owner, MenuCommand::Undo);
        let undone_path = scratch.path().join(format!("{label}-undone.{ext}"));
        state.preview.borrow_mut().save_new_file(undone_path.clone()).unwrap();
        let mut restored = jueony_editor_native::open();
        let undone = restored.open_file(undone_path).unwrap();
        assert_eq!((case.read)(&restored, undone), initial, "{label} {ext}: one Undo restores the document");
        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(),
            Err(jueony_editor_native::DocumentError::HistoryUnavailable), "{label} {ext}: the apply was one history step");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{label} {ext}: the input file is untouched");
        println!("{label} {ext}: local dialogs, strict loopback request, decline, approve, saved result and one Undo passed");
    }
    set_institutional_policy_fixture(None);
    FIXTURE.take();
}

/// Two sections from the section default tab fixture.
fn tabbed_sections(author: &mut Jueony) -> DocumentVersion {
    author.open_document(include_bytes!("../tests/fixtures/section-default-tabs.hwpx")).unwrap()
}

#[test]
fn g053_agent_window_page_border_declines_approves_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop("g053_agent_window_page_border_declines_approves_and_undoes_in_both_formats", || {
        use jueony_editor_native::{PageBorderInclusion, PageBorderPages, SectionPageBorderPolicy};
        run(&Case {
            label: "g053",
            command: MenuCommand::ModelSectionPageBorder,
            prompt: OpenAiResponses::SECTION_PAGE_BORDER_PROMPT,
            tool: "set_section_page_border",
            seed: tabbed_sections,
            answers: &[("AI 1구역 쪽 테두리 범위", Answer::Text("1, 3, 1, 2"))],
            local: &["탭"],
            shown: "첫 쪽만",
            read: |editor, version| format!("{:?}", editor.section_page_border_policy(version, 0)),
            check: |reader, saved, source, original| {
                assert_eq!(reader.section_page_border_policy(saved, 0), Ok(SectionPageBorderPolicy {
                    pages: PageBorderPages::FirstOnly,
                    both: PageBorderInclusion { header: true, footer: true },
                    odd: PageBorderInclusion { header: true, footer: false },
                    even: PageBorderInclusion { header: false, footer: true },
                }));
                assert_eq!(reader.section_page_border_policy(saved, 1), source.section_page_border_policy(original, 1));
                assert_eq!(reader.page_layout(saved, 1..2), source.page_layout(original, 1..2));
            },
        });
    });
}

#[test]
fn g054_agent_window_gradient_declines_approves_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop("g054_agent_window_gradient_declines_approves_and_undoes_in_both_formats", || {
        use jueony_editor_native::PageGradient;
        run(&Case {
            label: "g054",
            command: MenuCommand::ModelSectionGradient,
            prompt: OpenAiResponses::SECTION_GRADIENT_PROMPT,
            tool: "set_section_page_gradient",
            seed: tabbed_sections,
            answers: &[("AI 1구역 두 색 그러데이션", Answer::Text("0, #12AB34, #3490E5, 90"))],
            local: &["12AB34", "3490E5", "탭"],
            shown: "#12AB34",
            read: |editor, version| format!("{:?}", editor.section_page_gradient(version, 0, None)),
            check: |reader, saved, source, original| {
                let gradient = PageGradient { start: [0x12, 0xAB, 0x34], end: [0x34, 0x90, 0xE5], angle: 90 };
                assert_eq!(reader.section_page_gradient(saved, 0, None), Ok(Some(gradient)));
                assert_eq!(reader.section_page_gradient(saved, 1, None), source.section_page_gradient(original, 1, None));
                let pages = reader.page_layout(saved, 0..1).unwrap();
                assert!(pages.pages[0].gradient_background.is_some(), "the first page is painted");
                assert_eq!(reader.page_layout(saved, 1..2), source.page_layout(original, 1..2));
            },
        });
    });
}

/// Three one-page sections, "첫째", "둘째" and "셋째", from a new document.
fn three_sections(author: &mut Jueony) -> DocumentVersion {
    let blank = author.create_document().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph: first, byte: 0 };
    let text = author.paste_body(blank, at, at, "첫째둘째셋째").unwrap().version;
    let split = author.insert_section_break(text, TextPosition { paragraph: first, byte: "첫째".len() }).unwrap().version;
    let second = Paragraph { section: 1, index: 0 };
    author.insert_section_break(split, TextPosition { paragraph: second, byte: "둘째".len() }).unwrap().version
}

#[test]
fn g056_agent_window_section_range_paper_declines_approves_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop("g056_agent_window_section_range_paper_declines_approves_and_undoes_in_both_formats", || {
        use jueony_editor_native::{PageLength, PageOrientation};
        run(&Case {
            label: "g056",
            command: MenuCommand::ModelSectionPaperRange,
            prompt: OpenAiResponses::SECTION_PAPER_RANGE_PROMPT,
            tool: "set_section_paper_range",
            seed: three_sections,
            answers: &[("AI 용지 적용 구역 범위", Answer::Text("1, 2")), ("AI 1–2 구역 용지 설정", Answer::Paper)],
            local: &["56693", "첫째"],
            shown: "가로",
            read: |editor, version| format!("{:?}", (0..3).map(|section| editor.section_page_setup(version, section)).collect::<Vec<_>>()),
            check: |reader, saved, source, original| {
                let mut expected = source.section_page_setup(original, 0).unwrap();
                expected.orientation = PageOrientation::Landscape;
                expected.paper_width = PageLength(56693);
                expected.margins.left = PageLength(7200);
                assert_eq!(reader.section_page_setup(saved, 0), Ok(expected));
                assert_eq!(reader.section_page_setup(saved, 1), Ok(expected));
                assert_eq!(reader.section_page_setup(saved, 2), source.section_page_setup(original, 2));
                let pages = reader.page_layout(saved, 0..3).unwrap();
                assert_eq!(pages.total_pages, 3);
                assert!(pages.pages[0].size.width > pages.pages[0].size.height);
                assert_eq!(reader.page_layout(saved, 2..3), source.page_layout(original, 2..3));
            },
        });
    });
}

const MASTER_LINE: &str = "바탕쪽 문구";

/// Two sections, "첫째" and "이웃", with a basic one-line master text on the first.
fn master_line_sections(author: &mut Jueony) -> DocumentVersion {
    let blank = author.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph, byte: 0 };
    let text = author.paste_body(blank, at, at, "첫째이웃").unwrap().version;
    let split = author.insert_section_break(text, TextPosition { paragraph, byte: "첫째".len() }).unwrap().version;
    author.set_section_master_line(split, 0, Some(MASTER_LINE)).unwrap()
}

#[test]
fn g057_agent_window_master_position_declines_approves_and_undoes_in_both_formats() {
    window_tabs_test::on_worker_desktop("g057_agent_window_master_position_declines_approves_and_undoes_in_both_formats", || {
        use jueony_editor_native::PageLength;
        run(&Case {
            label: "g057",
            command: MenuCommand::ModelMasterPosition,
            prompt: OpenAiResponses::MASTER_POSITION_PROMPT,
            tool: "set_section_master_position",
            seed: master_line_sections,
            answers: &[("AI 1구역 바탕쪽 위치", Answer::Text("2600"))],
            local: &["2600", MASTER_LINE, "첫째"],
            shown: "2600",
            read: |editor, version| format!("{:?}", editor.section_master_position(version, 0)),
            check: |reader, saved, source, original| {
                assert_eq!(reader.section_master_position(saved, 0), Ok(PageLength(2600)));
                assert_eq!(reader.section_master_line(saved, 0), Ok(Some(MASTER_LINE.to_owned())), "the text is kept");
                assert_eq!(reader.section_master_line(saved, 1), source.section_master_line(original, 1));
                let drawn_at = |editor: &Jueony, version| editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                    .find(|run| run.text == MASTER_LINE).map(|run| run.bounds.x).expect("the master line is drawn");
                assert!(drawn_at(reader, saved) > drawn_at(source, original));
                assert_eq!(reader.page_layout(saved, 1..2), source.page_layout(original, 1..2));
            },
        });
    });
}
