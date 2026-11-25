use super::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, SetDlgItemTextW};

thread_local! {
    static DRIVER: Cell<Option<(u16, u8, bool, Instant)>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((port, stage, approve, deadline)) = DRIVER.get() else { return };
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()
        .filter(|&popup| popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner));
    if Instant::now() >= deadline {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(popup) = popup { let _ = SendMessageW(popup, WM_CLOSE, None, None); }
            else { PostQuitMessage(1); }
        }
        return;
    }
    let Some(popup) = popup else { return };
    let mut title = [0u16; 128];
    let length = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title[..length]);
    let command = match (stage, title.as_str()) {
        (0, "OpenAI 호환 로컬 모델") => {
            let value: Vec<_> = port.to_string().encode_utf16().chain([0]).collect();
            unsafe {
                let _ = SetDlgItemTextW(popup, 111, PCWSTR(value.as_ptr()));
                let _ = SetDlgItemTextW(popup, 100, w!("synthetic-local"));
            }
            IDOK
        }
        (1, "로컬 AI 참고 자료") => IDNO,
        (2, "OpenAI 호환 (로컬) 요청") => {
            unsafe { let _ = SetDlgItemTextW(popup, 102, w!("합성 질문")); }
            IDOK
        }
        (3, "OpenAI 호환 (로컬) 전송 확인") => {
            let mut destination = [0u16; 128];
            let size = unsafe { GetDlgItemTextW(popup, 107, &mut destination) } as usize;
            if String::from_utf16_lossy(&destination[..size]) != format!("http://127.0.0.1:{port}/v1/chat/completions") {
                return;
            }
            if approve { IDOK } else { IDCANCEL }
        }
        _ => return,
    };
    DRIVER.set(Some((port, stage + 1, approve, deadline)));
    unsafe { let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(command.0 as usize)), None); }
}

fn invoke(owner: HWND, port: u16, approve: bool) {
    DRIVER.set(Some((port, 0, approve, Instant::now() + Duration::from_secs(10))));
    let timer = unsafe { SetTimer(Some(owner), 137, 20, Some(drive)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::ModelOpenAiCompatible);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    assert_eq!(DRIVER.take().unwrap().1, 4);
}

#[test]
#[ignore = "requires an isolated Win32 desktop and loopback sockets"]
fn native_local_model_menu_sends_only_after_review_and_leaves_document_intact() {
    on_test_desktop("LocalChatMenu", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store
            .apply(WorkspaceCommand::CreateWorkspace { name: "합성 로컬 업무" }).unwrap()
        else { panic!("workspace") };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        let selection = ModelSelection::openai("official-synthetic".into()).unwrap();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection.clone())).unwrap();
        let (sent, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));

        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let version = state.preview.borrow().document_version();
        let tab = state.active_document_tab();

        let refused = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        refused.set_nonblocking(true).unwrap();
        invoke(owner, refused.local_addr().unwrap().port(), false);
        assert!(!state.model_session.has_request());
        assert!(matches!(refused.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));

        let body = br#"{"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"synthetic local result"}}]}"#;
        let (port, observed, server) = synthetic_model_server(vec![("200 OK", body.to_vec())], false, None, true);
        invoke(owner, port, true);
        let Some((id, worker)) = state.model_session.take_test_worker() else { panic!("local request") };
        unsafe { let _ = KillTimer(Some(owner), id); }
        let ModelOutput::Text(output) = worker.finish().unwrap().unwrap() else { panic!("text only") };
        assert_eq!(output.text, "synthetic local result");
        assert_eq!(output.selection.destination(), format!("http://127.0.0.1:{port}/v1/chat/completions"));
        let sent: serde_json::Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        assert_eq!(sent, serde_json::json!({
            "model": "synthetic-local", "stream": false,
            "messages": [{"role": "user", "content": "합성 질문"}],
        }));
        server.join().unwrap();
        assert_eq!(state.active_document_tab(), tab);
        assert!(state.preview.borrow().is_current_version(version));
        store.refresh().unwrap();
        let settings = store.state().thread(workspace, thread).unwrap().model_settings().unwrap();
        assert_eq!(settings.selection(), &selection);
        FIXTURE.take();
    });
}
