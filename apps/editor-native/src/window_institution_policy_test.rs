use super::*;
use super::window_claude_agent_test::serve_wire;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use serde_json::json;
use std::ffi::OsString;

thread_local! {
    static POLICY: RefCell<Option<Option<OsString>>> = const { RefCell::new(None) };
}

pub(crate) fn institutional_policy_fixture() -> Option<Option<OsString>> {
    POLICY.with_borrow(Clone::clone)
}

pub(super) fn set_institutional_policy_fixture(path: Option<OsString>) {
    POLICY.set(Some(path));
}

#[test]
#[ignore = "requires local WinHTTP and an inactive Windows desktop"]
fn native_institution_policy_guards_model_menu_dispatch() {
    on_test_desktop("InstitutionPolicy", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let provider = ProviderId::GeminiGenerateContent;
        let model = "gemini-policy-test";
        state.last_provider.set(provider);
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let path = scratch.path().join("policy.json");
        let selection = ModelSelection::gemini(model.into()).unwrap();
        let policy = |name: &str, destination: &str| json!({"version":1,"rules":[{
            "provider":"gemini","model":name,"destination":destination,"uploads":["prompt"]
        }]}).to_string();
        let allowed = policy(model, &selection.destination());
        let other = ModelSelection::gemini("gemini-other".into()).unwrap();
        let other_policy = policy(other.name(), &other.destination());
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABCD",
        }).unwrap();
        let input = scratch.path().join("policy.hwpx");
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&input, &original).unwrap();
        state.open_document_path(owner, input.clone());
        select_fixture_body(state);
        let assert_preserved = || {
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!((snapshot.text, snapshot.anchor, snapshot.caret), ("ABCD", Some(0), 4));
            assert_eq!(std::fs::read(&input).unwrap(), original);
            assert!(!state.model_session.has_review());
        };
        for (config, command, notice) in [
            (None, MenuCommand::ModelRewrite, "기관 전송 정책 파일을 읽을 수 없습니다."),
            (Some("invalid"), MenuCommand::ModelRewrite, "기관 전송 정책 구성이 올바르지 않습니다."),
            (Some(other_policy.as_str()), MenuCommand::ModelRewrite, "기관 정책에서 이 모델과 전송 주소를 허용하지 않습니다."),
            (Some(allowed.as_str()), MenuCommand::ModelRewrite, "기관 정책에서 이 자료 유형의 전송을 허용하지 않습니다."),
        ] {
            if let Some(config) = config {
                std::fs::write(&path, config).unwrap();
            }
            POLICY.set(Some(Some(path.clone().into_os_string())));
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            GEMINI_PORT.set(Some(port));
            with_review_driver(owner, provider, Some(model), None, None, || menu(owner, command));
            assert!(!state.model_session.has_request());
            assert_eq!(state.preview.borrow().notice(), Some(notice));
            assert_eq!(GEMINI_PORT.take(), Some(port));
            assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
            assert_preserved();
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        GEMINI_PORT.set(Some(port));
        decline_network_review(owner, provider, model, || menu(owner, MenuCommand::ModelPrompt));
        assert!(!state.model_session.has_request());
        assert_eq!(GEMINI_PORT.take(), Some(port));
        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
        assert_preserved();

        for setting in [Some(path.into_os_string()), None] {
            POLICY.set(Some(setting));
            let (port, request, server) = serve_wire(
                "POST /v1beta/models/gemini-policy-test:generateContent HTTP/1.1",
                json!({"candidates":[{"finishReason":"STOP","content":{"role":"model","parts":[{"text":"합성 응답"}]}}]}),
            );
            GEMINI_PORT.set(Some(port));
            with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelPrompt));
            assert_eq!(request.recv_timeout(Duration::from_secs(3)).unwrap()["contents"][0]["parts"][0]["text"], "합성 질문");
            server.join().unwrap();
            let (id, worker) = state.model_session.take_test_worker().unwrap();
            unsafe { let _ = KillTimer(Some(owner), id); }
            let ModelOutput::Text(result) = worker.finish().unwrap().unwrap() else { panic!("expected text") };
            assert_eq!(result.selection, selection);
            assert_eq!(result.text, "합성 응답");
            assert_preserved();
        }
        POLICY.take();
        FIXTURE.take();
    });
}
