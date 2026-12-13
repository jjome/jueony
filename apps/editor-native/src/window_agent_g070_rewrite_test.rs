//! G070 agent window test of the AI body rewrite (Ctrl+Shift+R) before a long table: the menu,
//! the network review and a model answer over the OpenAI loopback, then the change review
//! declined once and approved once. The result is looked up page by page, saved, reopened and
//! undone once, in HWP and HWPX, while the hidden empty paragraph that ends the section stays on
//! its own page after the whole table. The test runs in its own isolated desktop process under
//! the shared modal watchdog.

use super::*;
use jueony_editor_native::{DocumentVersion, Jueony, model_runtime::REPLACE_BODY_TOOL};
use serde_json::{Value, json};

const OWNED: &[u8] = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g070-equal-long-owned.hwpx");
const LATER: &[u8] = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/g070-equal-long-later-section.hwpx");
const MODEL: &str = "synthetic-openai";
const BEFORE: &str = "표 앞 본문 😀";
const AFTER: &str = "표 앞 결과 😀";

/// Page index, table frames in sixteenths of a DIP and text of every page.
type Structure = Vec<(u32, Vec<[i64; 4]>, String)>;

fn structure(editor: &Jueony, version: DocumentVersion) -> Structure {
    let total = editor.page_layout(version, 0..1).unwrap().total_pages;
    editor.page_layout(version, 0..total).unwrap().pages.into_iter().map(|page| (
        page.index,
        page.tables.iter().map(|table| [table.x, table.y, table.width, table.height]
            .map(|dip| (dip * 16.0).round() as i64)).collect(),
        page.text.iter().map(|run| run.text.as_str()).collect(),
    )).collect()
}

fn shown(state: &WindowState) -> (DocumentVersion, Structure) {
    let preview = state.preview.borrow();
    let version = preview.document_version();
    (version, structure(preview.reference_editor(), version))
}

/// Selects "본문", sends it through the rewrite menu and answers the change review with `accept`.
/// Returns the queued apply when it was approved.
fn rewrite(state: &WindowState, owner: HWND, accept: bool) -> Option<MSG> {
    assert!(state.preview.borrow_mut().find_body("본문", crate::find_dialog::FindDirection::Forward).is_some());
    let output = [json!({
        "type":"function_call","call_id":"call_g070","name":REPLACE_BODY_TOOL,"status":"completed",
        "arguments":json!({"slot":0,"replacement":"결과"}).to_string()
    })];
    let response = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
    let (port, observed, server) = openai_server(response, false);
    OPENAI_WIRE.set(Some(port));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None,
        || menu(owner, MenuCommand::ModelRewrite));
    assert!(state.model_session.has_request(), "{:?}", state.preview.borrow().notice());
    let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
    let sent = request["input"].as_str().unwrap();
    assert!(sent.ends_with("본문"), "{sent:?}");
    assert!(!sent.contains("긴 업무 문장"), "the table text stays local");
    assert_eq!(request["tool_choice"], json!({"type":"function","name":REPLACE_BODY_TOOL}));
    wait_for_worker(state);
    server.join().unwrap();
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
    assert_ne!(timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), timer);
    }
    crate::window::window_tabs_test::fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "the change review opened and was answered");
    assert!(!state.model_session.has_request());
    let mut queued = MSG::default();
    let found = unsafe {
        PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
    }.as_bool();
    assert_eq!(found, accept, "only an approved change is queued");
    found.then_some(queued)
}

#[test]
fn g070_agent_window_rewrite_before_a_long_table_keeps_the_end_paragraph_page_in_both_formats() {
    window_tabs_test::on_worker_desktop(
        "g070_agent_window_rewrite_before_a_long_table_keeps_the_end_paragraph_page_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let window = Window::create().unwrap();
        let (state, owner) = (&window.state, window.hwnd);
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(
            owner, || "G070 agent rewrite window steps".to_owned(),
        );
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        state.last_provider.set(ProviderId::OpenAiResponses);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::OpenAiResponses, model: MODEL.into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        for (fixture, section, pages, name) in [(OWNED, 0, 2, "owned"), (LATER, 1, 3, "later")] {
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let bytes = {
                    let mut seed = jueony_editor_native::open();
                    let opened = seed.open_document(fixture).unwrap();
                    seed.encode_document(opened, format).unwrap()
                };
                let path = scratch.path().join(format!("{name}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let prefix = Paragraph { section, index: 0 };
                let tail = Paragraph { section, index: 2 };
                let (opened, original) = shown(state);
                assert_eq!(original.len(), pages);
                // The whole long table stands at its anchor on the page before the last (Hangul 2024 keeps a
                // 나누지 않음 table taller than the body there when 쪽 영역 안으로 제한 is off, 12-14).
                assert_eq!(original[pages - 2].1.len(), 1, "{name}.{ext}: the page before the last holds the whole table");
                assert!(original.last().unwrap().1.is_empty(), "{name}.{ext}: the last page holds only the end paragraph");
                assert_eq!(state.preview.borrow().reference_editor().paragraph(opened, tail), Ok(""));

                // Declined once: nothing is queued or changed.
                assert!(rewrite(state, owner, false).is_none());
                assert_eq!(state.preview.borrow().notice(), Some("AI 제안 적용을 취소했습니다."));
                assert_eq!(shown(state), (opened, original.clone()));

                // Approved once: one revision; the second delivery is ignored.
                let queued = rewrite(state, owner, true).unwrap();
                unsafe {
                    DispatchMessageW(&queued);
                    DispatchMessageW(&queued);
                }
                let (applied, edited) = shown(state);
                assert_eq!(applied.revision, opened.revision + 1, "{name}.{ext}");
                {
                    let preview = state.preview.borrow();
                    let editor = preview.reference_editor();
                    assert_eq!(editor.paragraph(applied, prefix), Ok(AFTER));
                    assert_eq!(editor.paragraph(applied, tail), Ok(""), "{name}.{ext}: the end paragraph stays empty");
                    assert!(preview.page().is_some());
                }
                assert_eq!(edited.len(), pages);
                assert_eq!(edited.last(), original.last(), "{name}.{ext}: the table page and its end paragraph did not move");
                for (after, before) in edited.iter().zip(&original) {
                    assert_eq!(after.1, before.1, "{name}.{ext}: table frames stay where they were");
                }

                // The saved copy reopens with the same pages.
                let copy = scratch.path().join(format!("{name}-approved.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(copy).unwrap();
                assert_eq!(structure(&reader, saved), edited, "{name}.{ext}");
                assert_eq!(reader.paragraph(saved, tail), Ok(""));

                // One Undo returns to the original pages; saving it leaves nothing for the close to ask.
                menu(owner, MenuCommand::Undo);
                let (_, undone) = shown(state);
                assert_eq!(undone, original, "{name}.{ext}");
                assert_eq!(state.preview.borrow().reference_editor()
                    .paragraph(state.preview.borrow().document_version(), prefix), Ok(BEFORE));
                state.preview.borrow_mut().save_file().unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}.{ext}: the source was never written");
            }
        }
        FIXTURE.take();
    });
}
