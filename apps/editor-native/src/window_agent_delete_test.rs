use super::*;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};

const DELETE_PROMPT: &str = "선택 본문을 삭제하세요. 슬롯 0의 교체 문자열은 비워 두세요.\r\n\r\n지울말";

thread_local! {
    static SEND_APPROVAL: Cell<Option<bool>> = const { Cell::new(None) };
    static COMPARISON: RefCell<Option<[String; 2]>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive_delete_dialog(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title[..length]);
    let command = match title.as_str() {
        "OpenAI 요청" => {
            let prompt: Vec<_> = DELETE_PROMPT.encode_utf16().chain([0]).collect();
            if unsafe { SetDlgItemTextW(dialog, 102, windows::core::PCWSTR(prompt.as_ptr())) }.is_err() {
                return;
            }
            IDOK
        }
        "OpenAI 외부 전송 확인" => {
            let Some(accept) = SEND_APPROVAL.take() else { return };
            unsafe { let _ = KillTimer(Some(owner), timer); }
            if accept { IDOK } else { IDCANCEL }
        }
        "AI 본문 변경 확인" => {
            let Some((accept, _)) = REVIEW_ACTION.take() else { return };
            COMPARISON.set(Some([108, 109].map(|control| {
                let mut text = [0u16; 512];
                let len = unsafe { GetDlgItemTextW(dialog, control, &mut text) } as usize;
                String::from_utf16_lossy(&text[..len])
            })));
            unsafe { let _ = KillTimer(Some(owner), timer); }
            if accept { IDOK } else { IDCANCEL }
        }
        _ => return,
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None); }
}

fn send_delete_request(owner: HWND, allow: bool) {
    SEND_APPROVAL.set(Some(allow));
    let timer = unsafe { SetTimer(Some(owner), 137, 25, Some(drive_delete_dialog)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::ModelRewrite);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    assert!(SEND_APPROVAL.take().is_none());
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_body_range_deletion() {
    on_test_desktop("OpenAiBodyRangeDeletion", |_| {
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
        let body = Paragraph { section: 0, index: 0 };
        let original_text = "앞지울말뒤";
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: original_text,
        }).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(version, format).unwrap();
            for scenario in ["deny-send", "decline", "scope", "encoding", "stale", "apply"] {
                let input = scratch.path().join(format!("{scenario}.{extension}"));
                std::fs::write(&input, &original).unwrap();
                state.open_document_path(owner, input.clone());
                let opened_version = {
                    use crate::selection::Direction::{Left, Right};
                    let mut preview = state.preview.borrow_mut();
                    for _ in 0..5 { preview.move_horizontal(Left, false); }
                    preview.move_horizontal(Right, false);
                    for _ in 0..3 { preview.move_horizontal(Right, true); }
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!((snapshot.anchor, snapshot.caret), (Some(3), 12));
                    snapshot.version
                };
                let current = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                if scenario == "deny-send" {
                    send_delete_request(owner, false);
                    assert!(!state.model_session.has_request());
                } else {
                    let slot = usize::from(scenario == "scope");
                    let replacement = if scenario == "encoding" { "~" } else { "" };
                    let mut response = serde_json::to_vec(&json!({"status":"completed","output":[{
                        "type":"function_call", "call_id":"call_delete", "name":REPLACE_BODY_TOOL, "status":"completed",
                        "arguments":json!({"slot":slot,"replacement":replacement}).to_string(),
                    }]})).unwrap();
                    if scenario == "encoding" {
                        let offset = response.iter().position(|byte| *byte == b'~').unwrap();
                        response[offset] = 0xff;
                    }
                    let (port, observed, server) = openai_server(response, false);
                    OPENAI_WIRE.set(Some(port));
                    send_delete_request(owner, true);
                    let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
                    assert_eq!(request["input"].as_str().unwrap().replace("\r\n", "\n"),
                        DELETE_PROMPT.replace("\r\n", "\n"));
                    assert_eq!(request["tools"][0]["name"], REPLACE_BODY_TOOL);
                    assert_eq!(request["tools"][0]["parameters"]["properties"]["slot"]["enum"], json!([0]));
                    wait_for_worker(state);
                    server.join().unwrap();
                    let worker = state.model_session.test_worker().unwrap().id;
                    let confirm = matches!(scenario, "stale" | "apply");
                    let timer = (confirm || scenario == "decline").then(|| {
                        REVIEW_ACTION.set(Some((confirm, Instant::now() + Duration::from_secs(5))));
                        let timer = unsafe { SetTimer(Some(owner), 137, 25, Some(drive_delete_dialog)) };
                        assert_ne!(timer, 0);
                        timer
                    });
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    if let Some(timer) = timer {
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                        assert!(REVIEW_ACTION.take().is_none());
                        let [before, after] = COMPARISON.take().unwrap();
                        let summary = "본문 · 구역 1 · 문단 1 · 원본 UTF-8 3–12 · 삭제 (3 → 0자)";
                        assert!(before.contains(summary) && after.contains(summary));
                        assert!(before.ends_with("지울말") && !after.contains("지울말"));
                        assert!(!before.contains(original_text) && !after.contains(original_text));
                    }
                    assert_eq!(current(), original_text, "{extension}/{scenario}: edited before apply dispatch");
                    let mut msg = MSG::default();
                    let queued = unsafe {
                        PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
                    }.as_bool();
                    assert_eq!(queued, confirm);
                    if scenario == "stale" {
                        unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
                        assert_eq!(current(), "앞X뒤");
                    }
                    if queued {
                        unsafe { DispatchMessageW(&msg); }
                        assert_eq!(current(), if scenario == "stale" { "앞X뒤" } else { "앞뒤" });
                        assert_eq!(state.preview.borrow().notice() == Some("AI 제안을 본문에 적용했습니다."), scenario == "apply");
                        menu(owner, MenuCommand::Undo);
                    }
                    assert!(!state.model_session.has_request());
                    if !queued {
                        assert_ne!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                    }
                }
                assert_eq!(current(), original_text, "{extension}/{scenario}");
                if !matches!(scenario, "apply" | "stale") {
                    assert!(state.preview.borrow().is_current_version(opened_version));
                }
                let last = state.preview.borrow().text_snapshot().unwrap().version;
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(last), "{extension}/{scenario}: extra Undo");
                assert_eq!(std::fs::read(input).unwrap(), original);
            }
        }
        FIXTURE.take();
    });
}
