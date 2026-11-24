use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use crate::selection::Direction::{Left, Right};
use serde_json::{Value, json};
use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};

const SAVED: &str = "disk-only";
const DIRTY_SELECTION: &str = "live-selection";
const PRIVATE: &str = "unselected-neighbor";
const MODEL_EDIT: &str = "approved-edit";

fn type_text(owner: HWND, text: &str) {
    for unit in text.encode_utf16() {
        unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM(usize::from(unit))), Some(LPARAM(1))); }
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_dirty_snapshot_context() {
    on_test_desktop("OpenAiDirtySnapshot", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let provider = ProviderId::OpenAiResponses;
        let model = "synthetic-openai";
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let saved = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: SAVED,
        }).unwrap();
        let response = serde_json::to_vec(&json!({"status":"completed","output":[{
            "type":"function_call", "call_id":"call_snapshot", "name":REPLACE_BODY_TOOL, "status":"completed",
            "arguments":json!({"slot":0,"replacement":MODEL_EDIT}).to_string(),
        }]})).unwrap();
        let dirty_text = format!("{DIRTY_SELECTION} {PRIVATE}");
        let current = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let disk = editor.encode_document(saved, format).unwrap();
            for scenario in ["no-consent", "selection", "tab", "edit", "locked-apply", "apply"] {
                let other_tab = if scenario == "tab" {
                    let other = scratch.path().join(format!("other.{extension}"));
                    std::fs::write(&other, &disk).unwrap();
                    assert!(state.create_document_tab(owner, Some(other)));
                    state.active_document_tab()
                } else {
                    None
                };
                let input = scratch.path().join(format!("{scenario}.{extension}"));
                std::fs::write(&input, &disk).unwrap();
                assert!(state.create_document_tab(owner, Some(input.clone())));
                let origin_tab = state.active_document_tab();
                let original = {
                    let mut preview = state.preview.borrow_mut();
                    assert_eq!(preview.preferred_format(), format);
                    for _ in 0..SAVED.len() { preview.move_horizontal(Left, false); }
                    for _ in 0..SAVED.len() { preview.move_horizontal(Right, true); }
                    preview.text_snapshot().unwrap().version
                };
                assert_eq!(current(), SAVED);
                type_text(owner, &dirty_text);
                let dirty = {
                    let mut preview = state.preview.borrow_mut();
                    for _ in 0..dirty_text.len() { preview.move_horizontal(Left, false); }
                    for _ in 0..DIRTY_SELECTION.len() { preview.move_horizontal(Right, true); }
                    assert!(preview.has_unsaved_changes());
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_ne!(snapshot.version, original);
                    assert_eq!(snapshot.text, dirty_text);
                    assert_eq!((snapshot.anchor, snapshot.caret), (Some(0), DIRTY_SELECTION.len()));
                    snapshot.version
                };
                // Prompt construction and transmission must work without reopening the source.
                let mut disk_guard = Some(OpenOptions::new().read(true).share_mode(0).open(&input).unwrap());
                assert!(std::fs::File::open(&input).is_err());
                if scenario == "no-consent" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, provider, model, || menu(owner, MenuCommand::ModelRewrite));
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_request());
                    assert!(state.preview.borrow().is_current_version(dirty));
                } else {
                    let (port, observed, server) = openai_server(response.clone(), false);
                    OPENAI_WIRE.set(Some(port));
                    with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelRewrite));
                    let wire = observed.recv_timeout(Duration::from_secs(2)).unwrap();
                    let request: Value = serde_json::from_slice(&wire).unwrap();
                    let prompt = request["input"].as_str().unwrap().replace("\r\n", "\n");
                    let (instruction, context) = prompt.rsplit_once("\n\n").unwrap();
                    assert!(instruction.contains(REPLACE_BODY_TOOL));
                    assert_eq!(context, DIRTY_SELECTION);
                    let wire_text = std::str::from_utf8(&wire).unwrap();
                    for excluded in [SAVED, PRIVATE, input.file_name().unwrap().to_str().unwrap()] {
                        assert!(!wire_text.contains(excluded));
                    }
                    assert_eq!(request["tools"][0]["parameters"]["properties"]["slot"]["enum"], json!([0]));
                    assert_eq!(current(), dirty_text);
                    wait_for_worker(state);
                    server.join().unwrap();
                    let worker = state.model_session.test_worker().unwrap().id;
                    if scenario == "selection" {
                        state.preview.borrow_mut().move_horizontal(Right, false);
                        assert!(state.preview.borrow().is_current_version(dirty));
                    } else if scenario == "tab" {
                        state.cycle_document_tab(owner, true);
                        assert_eq!(state.active_document_tab(), origin_tab);
                        assert_eq!(state.preview.borrow().notice(), Some("현재 AI 요청이 끝난 뒤 문서 탭을 바꾸세요."));
                    }
                    let review = matches!(scenario, "tab" | "edit" | "locked-apply" | "apply");
                    let timer = review.then(|| {
                        REVIEW_ACTION.set(Some((true, Instant::now() + Duration::from_secs(5))));
                        let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                        assert_ne!(timer, 0);
                        timer
                    });
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    if let Some(timer) = timer {
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                        assert!(REVIEW_ACTION.take().is_none());
                        assert_eq!(current(), dirty_text);
                    }
                    let mut msg = MSG::default();
                    let queued = unsafe {
                        PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                    }.as_bool();
                    assert_eq!(queued, review, "{extension}/{scenario}");
                    match scenario {
                        "selection" => assert_eq!(state.preview.borrow().notice(),
                            Some("응답을 기다리는 동안 선택 범위가 바뀌어 이 제안을 표시할 수 없습니다.")),
                        "tab" => {
                            state.cycle_document_tab(owner, true);
                            assert_eq!(state.active_document_tab(), other_tab);
                            unsafe { DispatchMessageW(&msg); }
                            assert_eq!(current(), SAVED);
                            assert!(!state.preview.borrow().has_unsaved_changes());
                            assert_ne!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                            state.cycle_document_tab(owner, false);
                            assert_eq!(state.active_document_tab(), origin_tab);
                            assert!(state.preview.borrow().is_current_version(dirty));
                        }
                        "edit" => {
                            type_text(owner, "X");
                            let edited = format!("X {PRIVATE}");
                            assert_eq!(current(), edited);
                            unsafe { DispatchMessageW(&msg); }
                            assert_eq!(current(), edited);
                            assert_ne!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                            menu(owner, MenuCommand::Undo);
                        }
                        "locked-apply" => {
                            unsafe { DispatchMessageW(&msg); }
                            let expected = crate::agent_review::AgentEditError::SourceUnavailable.to_string();
                            assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()));
                            assert!(state.preview.borrow().is_current_version(dirty));
                        }
                        "apply" => {
                            // The existing apply-time guard needs to verify the bound source.
                            drop(disk_guard.take());
                            unsafe { DispatchMessageW(&msg); }
                            assert_eq!(current(), format!("{MODEL_EDIT} {PRIVATE}"),
                                "{extension}/{scenario}: {:?}", state.preview.borrow().notice());
                            assert_eq!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                            menu(owner, MenuCommand::Undo);
                        }
                        _ => unreachable!(),
                    }
                }
                assert_eq!(current(), dirty_text, "{extension}/{scenario}");
                assert!(state.preview.borrow().has_unsaved_changes());
                assert!(!state.model_session.has_request());
                drop(disk_guard);
                assert_eq!(std::fs::read(&input).unwrap(), disk);
                println!("{extension}/{scenario}: passed");
            }
        }
        FIXTURE.take();
    });
}
