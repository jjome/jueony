#[cfg(feature = "model-loopback-tests")]
#[path = "window_citation_rewrite_test.rs"]
mod window_citation_rewrite_test;
#[cfg(feature = "model-loopback-tests")]
pub(super) use window_citation_rewrite_test::{budget_cell_workbook, with_citation_desktop};
#[cfg(feature = "model-loopback-tests")]
#[path = "window_a001_model_test.rs"]
mod window_a001_model_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_a003_wire_test.rs"]
mod window_agent_a003_wire_test;
// NR-17 G070: the AI body rewrite before a long table, one isolated process per test.
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_g070_rewrite_test.rs"]
mod g070_rewrite_window_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_basic_draft_agent_window_test.rs"]
mod g089_agent_window_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_form_agent_window_test.rs"]
mod n040_agent_window_test;
use super::*;
#[path = "window_agent_story_creation_test.rs"]
mod story_creation;
#[path = "window_agent_g035_restore_test.rs"]
mod g035_restore;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_table_geometry_test.rs"]
mod table_geometry_window;
#[cfg(feature = "model-loopback-tests")]
#[path = "n032_model_replan_test.rs"]
mod n032_model_replan_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_loop_test.rs"]
mod n031_agent_loop_test;
// N033·G084·G126: the reference question menu over the strict reference tool.
#[cfg(feature = "model-loopback-tests")]
#[path = "window_reference_question_test.rs"]
mod reference_question_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_section_merge_wire_test.rs"]
mod section_merge_wire;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_g125_model_test.rs"]
mod window_g125_model_test;
#[path = "window_agent_candidates_test.rs"]
mod window_agent_candidates_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_institution_policy_test.rs"]
mod window_institution_policy_test;
#[cfg(feature = "model-loopback-tests")]
pub(super) use window_institution_policy_test::institutional_policy_fixture;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_claude_agent_test.rs"]
mod window_claude_agent_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_gemini_agent_test.rs"]
mod window_gemini_agent_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_hyperclova_agent_test.rs"]
mod window_hyperclova_agent_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_error_test.rs"]
mod window_agent_error_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_prompt_keys_test.rs"]
mod window_prompt_keys_test;
#[cfg(feature = "model-loopback-tests")]
pub(super) use window_prompt_keys_test::verify_private_failure_copy;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_delete_test.rs"]
mod window_agent_delete_test;
#[path = "window_agent_receipt_test.rs"]
mod window_agent_receipt_test;
#[path = "window_agent_bookmark_test.rs"]
mod window_agent_bookmark_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_snapshot_test.rs"]
mod window_agent_snapshot_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_local_chat_test.rs"]
mod window_local_chat_test;
use crate::model_dialog::chat_model_win32_test::with_review_driver;
use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange,
    model_runtime::{Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, NetworkConsent, OpenAiResponses, ProviderPort},
    workspaces::{WorkspaceChange, WorkspaceCommand},
};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetDlgItemTextW, GetWindow, IDOK, IDCANCEL, LB_SETCURSEL,
    PM_REMOVE, PeekMessageW, PostQuitMessage, SW_SHOWNOACTIVATE, SendMessageW, WM_CLOSE,
};

#[path = "reference_pdf_win32_driver.rs"]
mod pdf_driver;
#[path = "window_excel_reference_test.rs"]
mod excel_reference_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_office_reference_test.rs"]
mod office_reference_test;
#[path = "window_reference_evidence_test.rs"]
mod reference_evidence_test;
#[path = "window_temporary_reference_test.rs"]
mod temporary_reference_test;
#[path = "../tests/support/word_fixture.rs"]
mod word_fixture;

struct Fixture {
    directory: PathBuf,
    port: SyntheticPort,
    pdf_tool: Option<PathBuf>,
}

thread_local! {
    static FIXTURE: RefCell<Option<Fixture>> = const { RefCell::new(None) };
    static REVIEW_ACTION: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    static WORKSPACE_SWITCH: Cell<Option<(i32, u16, usize, Instant)>> = const { Cell::new(None) };
    static HISTORY_CAPTURE: RefCell<Option<[String; 3]>> = const { RefCell::new(None) };
    static OPENAI_WIRE: Cell<Option<u16>> = const { Cell::new(None) };
    #[cfg(feature = "model-loopback-tests")]
    static CANDIDATE_ROUNDS: Cell<Option<usize>> = const { Cell::new(None) };
    #[cfg(feature = "model-loopback-tests")]
    static CLAUDE_PORT: Cell<Option<u16>> = const { Cell::new(None) };
    #[cfg(feature = "model-loopback-tests")]
    static GEMINI_PORT: Cell<Option<u16>> = const { Cell::new(None) };
    #[cfg(feature = "model-loopback-tests")]
    static HYPERCLOVA_PORT: Cell<Option<u16>> = const { Cell::new(None) };
}

fn select_fixture_body(state: &WindowState) {
    let mut preview = state.preview.borrow_mut();
    for _ in 0..4 {
        preview.move_horizontal(crate::selection::Direction::Left, false);
    }
    for _ in 0..4 {
        preview.move_horizontal(crate::selection::Direction::Right, true);
    }
}

#[cfg(feature = "model-loopback-tests")]
pub(crate) fn take_hyperclova_loopback_port() -> Option<u16> {
    HYPERCLOVA_PORT.take()
}

#[cfg(feature = "model-loopback-tests")]
pub(crate) fn take_claude_loopback_port() -> Option<u16> {
    CLAUDE_PORT.take()
}

#[cfg(feature = "model-loopback-tests")]
pub(crate) fn take_gemini_loopback_port() -> Option<u16> {
    GEMINI_PORT.take()
}

pub(crate) fn spawn_gemini_fixture(
    port: SyntheticPort, selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> std::io::Result<ModelJob> {
    ModelJob::spawn_tool_rewrite_with(selection, prompt, consent, move |request, _| {
        port.0.send((request.selection.clone(), request.prompt.to_owned())).unwrap();
        Ok(serde_json::to_vec(&serde_json::json!({
            "candidates":[{"finishReason":"STOP","content":{"role":"model","parts":[
                {"functionCall":{"name":REPLACE_BODY_TOOL,"args":{"slot":0,"replacement":"합성 변경"}}}
            ]}}]
        })).unwrap())
    })
}

pub(crate) fn spawn_openai_fixture(
    selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> std::io::Result<ModelJob> {
    let port = take_openai_loopback_port()
        .ok_or_else(|| std::io::Error::other("missing synthetic OpenAI transport"))?;
    let key = Arc::new(ApiKey::new("synthetic-only".into()).map_err(std::io::Error::other)?);
    ModelJob::spawn_openai_rewrite(
        OpenAiResponses::loopback(port), selection, prompt, consent, key, Duration::from_secs(5),
    )
}

pub(crate) fn take_openai_loopback_port() -> Option<u16> {
    OPENAI_WIRE.take()
}

#[cfg(feature = "model-loopback-tests")]
pub(super) fn take_candidate_rounds() -> Option<usize> {
    CANDIDATE_ROUNDS.take()
}

fn openai_server(response: Vec<u8>, stalled: bool) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    openai_server_with_response_gate(response, stalled, None)
}

fn openai_server_with_response_gate(
    response: Vec<u8>, stalled: bool, gate: Option<Receiver<()>>,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    openai_server_with_responses(vec![response], stalled, gate)
}

fn openai_server_with_responses(
    responses: Vec<Vec<u8>>, stalled: bool, gate: Option<Receiver<()>>,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    openai_server_with_statuses(responses.into_iter().map(|body| ("200 OK", body)).collect(), stalled, gate)
}

fn openai_server_with_statuses(
    responses: Vec<(&'static str, Vec<u8>)>, stalled: bool, gate: Option<Receiver<()>>,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    synthetic_model_server(responses, stalled, gate, false)
}

fn synthetic_model_server(
    responses: Vec<(&'static str, Vec<u8>)>, stalled: bool, gate: Option<Receiver<()>>, local: bool,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    synthetic_model_server_with_headers(responses, stalled, gate, local, String::new())
}

fn synthetic_model_server_with_headers(
    responses: Vec<(&'static str, Vec<u8>)>, stalled: bool, gate: Option<Receiver<()>>, local: bool,
    headers: String,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    synthetic_model_server_on(listener, responses, stalled, gate, local, headers)
}

fn synthetic_model_server_on(
    listener: TcpListener, responses: Vec<(&'static str, Vec<u8>)>, stalled: bool,
    gate: Option<Receiver<()>>, local: bool, headers: String,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    synthetic_model_server_responding(listener, responses, stalled, gate, local, headers, |_, response| response)
}

fn synthetic_model_server_responding(
    listener: TcpListener, responses: Vec<(&'static str, Vec<u8>)>, stalled: bool,
    gate: Option<Receiver<()>>, local: bool, headers: String,
    respond: impl Fn(&[u8], Vec<u8>) -> Vec<u8> + Send + 'static,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    synthetic_model_server_with_cancel_proof(listener, responses, stalled, gate, local, headers, None, respond)
}

type CancelledCandidateWire = Arc<std::sync::OnceLock<jueony_editor_native::model_runtime::Cancellation>>;

enum CandidateCancellation {
    Explicit,
    WorkspaceSwitch,
    DocumentRevision,
    DocumentTab,
    InFlightSelection,
    UnobservableTarget,
}

impl CandidateCancellation {
    fn response_round(&self) -> usize {
        match self {
            Self::Explicit | Self::DocumentTab | Self::InFlightSelection => 2,
            Self::WorkspaceSwitch | Self::DocumentRevision | Self::UnobservableTarget => 1,
        }
    }
}

fn synthetic_model_server_with_cancel_proof(
    listener: TcpListener, responses: Vec<(&'static str, Vec<u8>)>, stalled: bool,
    gate: Option<Receiver<()>>, local: bool, headers: String,
    cancelled_candidate: Option<(CandidateCancellation, CancelledCandidateWire, Receiver<()>)>,
    respond: impl Fn(&[u8], Vec<u8>) -> Vec<u8> + Send + 'static,
) -> (u16, Receiver<Vec<u8>>, JoinHandle<()>) {
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, observed) = mpsc::channel();
    let server = std::thread::spawn(move || {
        let count = responses.len();
        for (index, (status, response)) in responses.into_iter().enumerate() {
            let round = index + 1;
            let stalled = stalled && index + 1 == count;
            let timeout = Duration::from_secs(5);
            // Many menus start the server, then dry-run their edit on a saved and reopened copy
            // before they send. In a debug build among parallel tests that local check can outlast
            // the read timeout, so waiting for the connection has its own, longer window. A test
            // that expects no request checks that itself; nothing relies on this wait ending.
            let deadline = Instant::now() + Duration::from_secs(60);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        assert!(peer.ip().is_loopback());
                        break stream;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("OpenAI loopback accept: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(timeout)).unwrap();
            stream.set_write_timeout(Some(timeout)).unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap_or_else(|error| panic!("loopback round {round}: reading request line: {error}"));
            assert_eq!(line, if local { "POST /v1/chat/completions HTTP/1.1\r\n" } else { "POST /v1/responses HTTP/1.1\r\n" });
            let mut length = None;
            let mut authorization = None;
            let mut content_type = false;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap_or_else(|error| {
                    panic!("loopback round {round}: reading request headers: {error}")
                }), 0, "loopback round {round}: EOF in request headers");
                if line == "\r\n" { break; }
                let (name, value) = line.split_once(':').unwrap();
                match name.to_ascii_lowercase().as_str() {
                    "content-length" => length = Some(value.trim().parse::<usize>().unwrap()),
                    "authorization" => authorization = Some(value.trim().to_owned()),
                    "content-type" => content_type = value.trim() == "application/json",
                    _ => {}
                }
            }
            let expected = (!local).then_some("Bearer synthetic-only");
            assert_eq!(authorization.as_deref(), expected);
            assert!(content_type);
            let length = length.unwrap();
            assert!(length <= 16 * 1024);
            let mut bytes = vec![0; length];
            reader.read_exact(&mut bytes).unwrap_or_else(|error| panic!("loopback round {round}: reading request body: {error}"));
            let response = respond(&bytes, response);
            let pending_request = if let Some(gate) = &gate {
                sent.send(bytes).unwrap();
                gate.recv_timeout(timeout).unwrap_or_else(|error| panic!("loopback round {round}: waiting for response gate: {error}"));
                None
            } else {
                Some(bytes)
            };
            let declared = if stalled { response.len() + 1 } else { response.len() };
            if cancelled_candidate.is_some() && round == count {
                eprintln!("loopback round {round}: final gate received; writing response headers");
            }
            if let Err(error) = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {declared}\r\nConnection: close\r\n{headers}\r\n") {
                if error.raw_os_error() == Some(10054) && round == count
                    && cancelled_candidate.as_ref().is_some_and(|(cause, proof, _)| {
                        round == cause.response_round() && proof.get().is_some_and(|token| token.is_cancelled())
                    })
                {
                    eprintln!("loopback round {round}: confirmed candidate cancellation reset while writing response headers");
                    continue;
                }
                panic!("loopback round {round}: writing response headers: {error}");
            }
            stream.write_all(&response)
                .unwrap_or_else(|error| panic!("loopback round {round}: writing response body: {error}"));
            if let Some(bytes) = pending_request { sent.send(bytes).unwrap(); }
            if stalled {
                match stream.read(&mut [0]) {
                    Ok(0) => {}
                    Err(error) if matches!(error.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted) => {}
                    result => panic!("cancel did not close the loopback connection: {result:?}"),
                }
            }
        }
        if let Some((_, _, worker_finished)) = &cancelled_candidate {
            eprintln!("loopback round {count}: response socket dropped; waiting for candidate worker");
            worker_finished.recv_timeout(Duration::from_secs(5))
                .expect("candidate worker did not finish before extra-call check");
            eprintln!("loopback round {count}: checking original listener for extra calls");
        }
        // On Windows a cloned listener can still block after the original is
        // made nonblocking. Set the mode on the socket we actually inspect.
        listener.set_nonblocking(true).expect("restore nonblocking mode for final accept");
        match listener.accept() {
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if cancelled_candidate.is_some() {
                    eprintln!("loopback round {count}: no extra connection pending");
                }
            }
            Ok(_) => panic!("loopback after round {count}: unexpected extra connection"),
            Err(error) => panic!("loopback after round {count}: extra-call check failed: {error}"),
        }
    });
    (port, observed, server)
}

fn queue_openai_reference_response() -> (Receiver<Vec<u8>>, JoinHandle<()>) {
    let response = serde_json::to_vec(&serde_json::json!({
        "status": "completed", "output": [{
            "type": "message", "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": "합성 참고 응답"}]
        }]
    })).expect("fixed synthetic response");
    let (port, request, server) = openai_server(response, false);
    OPENAI_WIRE.set(Some(port));
    (request, server)
}

pub(crate) fn fixture_active() -> bool {
    FIXTURE.with_borrow(|fixture| fixture.is_some())
}

pub(super) fn fixture_directory() -> Option<PathBuf> {
    FIXTURE.with_borrow(|fixture| fixture.as_ref().map(|fixture| fixture.directory.clone()))
}

pub(super) fn fixture_reference_source() -> Option<(PathBuf, Option<PathBuf>)> {
    FIXTURE.with_borrow(|fixture| {
        let fixture = fixture.as_ref()?;
        Some((fixture.directory.clone(), fixture.pdf_tool.clone()))
    })
}

pub(crate) fn fixture_port() -> Option<SyntheticPort> {
    FIXTURE.with_borrow(|fixture| fixture.as_ref().map(|fixture| fixture.port.clone()))
}

static LATE_REPLY_GATE: std::sync::Mutex<Option<Receiver<()>>> = std::sync::Mutex::new(None);

#[derive(Clone)]
pub(crate) struct SyntheticPort(Sender<(ModelSelection, String)>);

impl ProviderPort for SyntheticPort {
    fn generate(
        &self, request: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
    ) -> std::result::Result<GenerationOutcome, ModelFailure> {
        assert!(request.consent.is_some());
        self.0.send((request.selection.clone(), request.prompt.to_owned())).unwrap();
        if request.selection.name() == "gemini-late-isolation" {
            let gate = LATE_REPLY_GATE.lock().unwrap().take().expect("armed response gate");
            gate.recv_timeout(Duration::from_secs(8)).expect("released response gate");
        }
        Ok(GenerationOutcome { selection: request.selection.clone(), text: "합성 변경".into() })
    }

    fn generate_with_references(
        &self, request: GenerationRequest<'_>, _: ModelReferenceData, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration,
    ) -> std::result::Result<GenerationOutcome, ModelFailure> {
        let mut result = self.generate(request, key, cancellation, timeout)?;
        result.text = "합성 참고 응답".into();
        Ok(result)
    }
}

#[test]
fn r12_workspace_switch_and_tab_exchange_release_cell_read_click() {
    window_tabs_test::on_worker_desktop("r12_workspace_switch_and_tab_exchange_release_cell_read_click", || {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "First work" }).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "Second work" }).unwrap();
        let workspaces = [store.state().workspaces()[0].id(), store.state().workspaces()[1].id()];
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: workspaces[0] }).unwrap();
        FIXTURE.set(Some(Fixture {
            directory: directory.clone(), port: SyntheticPort(mpsc::channel().0), pdf_tool: None,
        }));

        let mut editor = jueony_editor_native::open();
        let source = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let source = editor.insert_table(source, at, 2, 3).unwrap();
        let paths = [scratch.path().join("first.hwp"), scratch.path().join("second.hwpx")];
        let bytes = [DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| editor.encode_document(source, format).unwrap());
        for (path, contents) in paths.iter().zip(&bytes) {
            std::fs::write(path, contents).unwrap();
        }

        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let assert_persisted_workspace = |target: usize| {
            let persisted = WorkspaceStore::open(&directory).unwrap();
            assert_eq!(persisted.state().active_workspace(), Some(workspaces[target]));
        };
        let switch = |target: usize| {
            switch_workspace_selection(hwnd, 300, 306, target);
            assert_persisted_workspace(target);
        };
        let assert_binding = |index: usize| {
            let preview = state.preview.borrow();
            assert_eq!(preview.file_path(), Some(paths[index].as_path()));
            let (tab, workspace, _) = state.mixed_restore_frame_scope(&preview).unwrap();
            assert_eq!(tab, state.active_document_tab());
            assert_eq!(workspace, workspaces[index]);
        };

        assert_persisted_workspace(0);
        state.open_document_path(hwnd, paths[0].clone());
        assert_binding(0);
        switch(1);
        assert!(state.create_document_tab(hwnd, Some(paths[1].clone())));
        assert_binding(1);
        switch(0);
        state.cycle_document_tab(hwnd, false);
        assert_binding(0);

        for index in 0..2 {
            if index != 0 {
                switch(index);
            }
            assert_binding(index);
            let tab = state.active_document_tab();
            let original_version = state.preview.borrow().document_version();
            let replacement = paths[index].with_file_name(format!(
                "replacement.{}", paths[index].extension().unwrap().to_str().unwrap(),
            ));
            std::fs::write(&replacement, &bytes[index]).unwrap();
            menu(hwnd, MenuCommand::ViewDirectCellEndnote);
            assert!(state.cell_endnote_read.borrow().is_some());
            state.open_document_path(hwnd, replacement.clone());
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().file_path(), Some(replacement.as_path()));
            let replacement_version = state.preview.borrow().document_version();
            assert_ne!(replacement_version.document, original_version.document);
            assert!(state.cell_endnote_read.borrow().is_some());
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert!(state.cell_endnote_read.borrow().is_none());
            assert!(state.preview.borrow().cell_has_focus() || state.preview.borrow().cell_view_active());
            assert_eq!(state.preview.borrow().document_version(), replacement_version);
            assert_eq!(std::fs::read(&replacement).unwrap(), bytes[index]);

            state.open_document_path(hwnd, paths[index].clone());
            assert_binding(index);
            let version = state.preview.borrow().document_version();
            menu(hwnd, MenuCommand::ViewDirectCellEndnote);
            assert!(state.cell_endnote_read.borrow().is_some());
            switch(1 - index);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().document_version(), version);
            assert!(state.cell_endnote_read.borrow().is_none());
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert!(state.preview.borrow().cell_has_focus() || state.preview.borrow().cell_view_active());

            switch(index);
            menu(hwnd, MenuCommand::ViewDirectCellEndnote);
            assert!(state.cell_endnote_read.borrow().is_some());
            state.cycle_document_tab(hwnd, false);
            assert_ne!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().file_path(), Some(paths[1 - index].as_path()));
            assert!(state.cell_endnote_read.borrow().is_none());
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert!(state.preview.borrow().cell_has_focus() || state.preview.borrow().cell_view_active());
            assert!(!state.preview.borrow().has_unsaved_changes());
        }

        for (path, contents) in paths.iter().zip(bytes) {
            assert_eq!(std::fs::read(path).unwrap(), contents);
        }
        FIXTURE.set(None);
    });
}

#[test]
fn r12_external_workspace_switch_releases_first_cell_read_click() {
    use jueony_editor_native::view_preferences::CellCoordinate;
    use sha2::{Digest, Sha256};

    window_tabs_test::on_worker_desktop("r12_external_workspace_switch_releases_first_cell_read_click", || {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let snapshot = directory.join("workspaces.json");
        let held_snapshot = directory.join("held-workspaces.json");
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "Other work" }).unwrap();
        let other = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "Document work" }).unwrap();
        let current = store.state().active_workspace().unwrap();
        let mut competing = WorkspaceStore::open(&directory).unwrap();
        let (requests, received) = mpsc::channel();
        FIXTURE.set(Some(Fixture {
            directory: directory.clone(), port: SyntheticPort(requests), pdf_tool: None,
        }));

        let mut editor = jueony_editor_native::open();
        let source = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let source = editor.insert_table(source, at, 2, 3).unwrap();
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        let active_workspace = || WorkspaceStore::open(&directory).unwrap().state().active_workspace();
        let assert_no_read = || {
            assert!(!state.file_prompt.get());
            assert_eq!(owned_popup(hwnd), None, "unexpected enabled popup owned by the document window");
            assert!(!state.model_session.has_request());
            assert!(!state.model_session.has_review());
            assert!(state.pending_read_paragraph.borrow().is_none());
            assert!(state.read_suggestion_scope.borrow().is_none());
            assert!(matches!(received.try_recv(), Err(mpsc::TryRecvError::Empty)));
        };
        let assert_no_edit = |version| {
            let mut preview = state.preview.borrow_mut();
            assert_eq!(preview.document_version(), version);
            assert!(!preview.has_unsaved_changes());
            preview.restore_history(false);
            assert_eq!(preview.notice(), Some("이동할 편집 이력이 없습니다."));
            assert_eq!(preview.document_version(), version);
        };

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("source.{extension}"));
            let bytes = editor.encode_document(source, format).unwrap();
            let sha = Sha256::digest(&bytes);
            std::fs::write(&path, &bytes).unwrap();
            assert_eq!(active_workspace(), Some(current));
            state.open_document_path(hwnd, path.clone());
            let tab = state.active_document_tab().unwrap();
            let version = state.preview.borrow().document_version();
            let assert_same_document = || {
                assert_eq!(state.active_document_tab(), Some(tab));
                let preview = state.preview.borrow();
                assert_eq!(preview.file_path(), Some(path.as_path()));
                assert_eq!(preview.document_version(), version);
            };
            let cell_selected = || {
                let preview = state.preview.borrow();
                preview.cell_has_focus() || preview.cell_view_active()
            };

            assert!(!cell_selected());
            menu(hwnd, MenuCommand::ViewDirectCellEndnote);
            assert!(state.cell_endnote_read.borrow().is_some());
            competing.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            assert_eq!(active_workspace(), Some(other));
            assert_eq!(store.state().active_workspace(), Some(current));
            assert_same_document();
            assert!(state.cell_endnote_read.borrow().is_some());
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert!(state.cell_endnote_read.borrow().is_none());
            assert_eq!(state.preview.borrow().cell_caret_coordinate_for_test(),
                Some(CellCoordinate { row: 0, column: 0 }));
            assert_same_document();
            assert_no_read();
            assert_no_edit(version);
            assert_eq!(Sha256::digest(std::fs::read(&path).unwrap()), sha);

            competing.apply(WorkspaceCommand::SwitchWorkspace { workspace: current }).unwrap();
            let control = scratch.path().join(format!("control.{extension}"));
            let original = scratch.path().join(format!("original.{extension}"));
            std::fs::write(&control, &bytes).unwrap();
            state.open_document_path(hwnd, control.clone());
            let version = state.preview.borrow().document_version();
            let assert_refused = || {
                assert!(state.cell_endnote_read.borrow().is_none());
                assert!(!cell_selected());
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                assert_eq!(state.active_document_tab(), Some(tab));
                assert_no_read();
                assert_no_edit(version);
                assert_eq!(Sha256::digest(std::fs::read(&control).unwrap()), sha);
            };

            assert!(!cell_selected());
            menu(hwnd, MenuCommand::ViewDirectCellEndnote);
            assert!(state.cell_endnote_read.borrow().is_some());
            let snapshot_bytes = std::fs::read(&snapshot).unwrap();
            let original_source = state.preview.borrow().view_source().unwrap();
            std::fs::rename(&snapshot, &held_snapshot).unwrap();
            let empty_state = WorkspaceStore::open(&directory).map(|store| store.state().active_workspace());
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            std::fs::rename(&held_snapshot, &snapshot).unwrap();
            assert_eq!(empty_state.unwrap(), None);
            assert_eq!(active_workspace(), Some(current));
            assert_eq!(std::fs::read(&snapshot).unwrap(), snapshot_bytes);
            assert_eq!(state.preview.borrow().view_source().unwrap(), original_source);
            assert_refused();

            assert!(!cell_selected());
            menu(hwnd, MenuCommand::ViewDirectCellEndnote);
            assert!(state.cell_endnote_read.borrow().is_some());
            std::fs::rename(&control, &original).unwrap();
            std::fs::write(&control, &bytes).unwrap();
            assert_eq!(active_workspace(), Some(current));
            assert!(matches!(state.preview.borrow().view_source(), Err(FileError::ExternalChange)));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert_refused();
            assert_eq!(Sha256::digest(std::fs::read(&original).unwrap()), sha);
        }
        drop(window);
        FIXTURE.set(None);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_model_agent_menu_integration() {
    on_test_desktop("ModelAgentMenu", |_| exercise_menu());
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_rewrite_wire_integration() {
    on_test_desktop("OpenAiRewriteWire", |_| {
        use serde_json::{Value, json};
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let provider = ProviderId::OpenAiResponses;
        let mut history = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            history.apply(WorkspaceCommand::CreateWorkspace { name: "합성 실행 기록".into() }).unwrap()
        else { panic!("workspace") };
        let thread = history.state().workspace(workspace).unwrap().active_thread();
        let model = ModelSelection::openai("synthetic-openai".into()).unwrap();
        history.set_chat_model(workspace, thread, history.state().revision(), Some(model.clone())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: "synthetic-openai".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABCD",
        }).unwrap();
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        #[cfg(feature = "model-loopback-tests")]
        {
            let input = scratch.path().join("deny-send.hwpx");
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(owner, input.clone());
            select_fixture_body(state);
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            let port = listener.local_addr().unwrap().port();
            OPENAI_WIRE.set(Some(port));
            crate::model_dialog::chat_model_win32_test::decline_network_review(owner, provider, "synthetic-openai", || {
                menu(owner, MenuCommand::ModelRewrite);
            });
            assert_eq!(OPENAI_WIRE.take(), Some(port));
            assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
            assert!(!state.model_session.has_request());
            assert!(!state.model_session.has_review());
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
        let call = |name: &str, slot: usize, status: &str| json!({
            "type": "function_call", "call_id": "call_synthetic", "name": name, "status": status,
            "arguments": json!({"slot": slot, "replacement":"합성 변경"}).to_string(),
        });
        let mut previous_request = None;
        for (scenario, output, review) in [
            ("decline", vec![call(REPLACE_BODY_TOOL, 0, "completed")], Some(false)),
            ("stale", vec![call(REPLACE_BODY_TOOL, 0, "completed")], None),
            ("cancel", vec![call(REPLACE_BODY_TOOL, 0, "completed")], None),
            ("partial", vec![call(REPLACE_BODY_TOOL, 0, "completed"), call(REPLACE_BODY_TOOL, 0, "in_progress")], None),
            ("unsupported", vec![call("delete_document", 0, "completed")], None),
            ("scope", vec![call(REPLACE_BODY_TOOL, 1, "completed")], None),
            ("apply", vec![call(REPLACE_BODY_TOOL, 0, "completed")], Some(true)),
        ] {
            let input = scratch.path().join(format!("{scenario}.hwpx"));
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(owner, input.clone());
            select_fixture_body(state);
            let original_version = {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.text, "ABCD", "{scenario}");
                assert_eq!((snapshot.anchor, snapshot.caret), (Some(0), 4), "{scenario}: selection before send");
                snapshot.version
            };
            let response = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
            let (port, observed, server) = openai_server(response, scenario == "cancel");
            OPENAI_WIRE.set(Some(port));
            with_review_driver(owner, provider, Some("synthetic-openai"), None, None, || {
                menu(owner, MenuCommand::ModelRewrite);
            });
            assert!(state.model_session.has_request());
            assert_eq!(state.preview.borrow().notice(),
                Some("OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다."));
            let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
            assert_eq!(request["model"], "synthetic-openai");
            let sent_prompt = request["input"].as_str().unwrap();
            assert!(sent_prompt.ends_with("ABCD"), "{scenario}: transmitted prompt {sent_prompt:?}");
            assert_eq!(request["tools"].as_array().unwrap().len(), 1);
            let tool = &request["tools"][0];
            assert_eq!(tool["type"], "function");
            assert_eq!(tool["name"], REPLACE_BODY_TOOL);
            assert_eq!(tool["strict"], true);
            assert_eq!(tool["parameters"], json!({
                "type":"object", "properties":{"slot":{"type":"integer","enum":[0]},"replacement":{"type":"string"}},
                "required":["slot","replacement"], "additionalProperties":false,
            }));
            assert_eq!(request["tool_choice"], json!({"type":"function","name":REPLACE_BODY_TOOL}));
            for flag in ["parallel_tool_calls", "store", "stream"] {
                assert_eq!(request[flag], false);
            }
            if scenario == "cancel" {
                unsafe extern "system" fn confirm_cancel(owner: HWND, _: u32, timer: usize, _: u32) {
                    if let Some(dialog) = owned_popup(owner) {
                        unsafe {
                            let _ = KillTimer(Some(owner), timer);
                            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), None);
                        }
                    }
                }
                let timer = unsafe { SetTimer(Some(owner), 131, 25, Some(confirm_cancel)) };
                assert_ne!(timer, 0);
                menu(owner, MenuCommand::ModelRewrite);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(state.preview.borrow().notice(), Some("AI 요청을 취소하는 중입니다."));
            }
            wait_for_worker(state);
            server.join().unwrap();
            let current_request = state.model_session.test_worker().unwrap().id;
            if let Some(previous) = previous_request.replace(current_request) {
                assert_ne!(previous, current_request);
                unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(previous)), None); }
                assert_eq!(state.model_session.test_worker().unwrap().id, current_request);
                assert!(!state.model_session.has_review());
            }
            if scenario == "stale" {
                unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
            }
            let timer = review.map(|accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                timer
            });
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(current_request)), None); }
            if let Some(timer) = timer {
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(REVIEW_ACTION.take().is_none());
            }
            assert!(!state.model_session.has_request());
            history.refresh().unwrap();
            let chat = history.state().thread(workspace, thread).unwrap();
            assert_eq!(chat.model_settings().unwrap().selection(), &model);
            assert!(chat.messages().is_empty(), "{scenario}: rewrite wrote a chat history entry");
            let expected_notice = match scenario {
                "decline" => Some("AI 제안 적용을 취소했습니다.".to_owned()),
                "cancel" => Some("AI 요청을 취소했습니다.".to_owned()),
                "stale" => Some("응답을 기다리는 동안 문서가 바뀌어 이 제안은 적용할 수 없습니다.".to_owned()),
                "partial" => Some(ModelFailure::Incomplete.to_string()),
                "unsupported" => Some(ModelFailure::InvalidResponse.to_string()),
                "scope" => Some("요청한 도구 대상이 검토 범위를 벗어났습니다.".to_owned()),
                _ => None,
            };
            if let Some(expected) = expected_notice {
                assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()), "{scenario}");
            }
            let current = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            assert_eq!(current(), if scenario == "stale" { "X" } else { "ABCD" });
            let mut message = MSG::default();
            let queued = unsafe {
                PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
            }.as_bool();
            assert_eq!(queued, review == Some(true), "{scenario}");
            if queued {
                unsafe { DispatchMessageW(&message); }
                assert_eq!(current(), "합성 변경");
                assert_eq!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                menu(owner, MenuCommand::Undo);
                assert_eq!(current(), "ABCD");
            } else if scenario == "stale" {
                menu(owner, MenuCommand::Undo);
                assert_eq!(current(), "ABCD", "only the manual edit is undoable");
            } else {
                assert!(state.preview.borrow().is_current_version(original_version));
            }
            let last_version = state.preview.borrow().text_snapshot().unwrap().version;
            menu(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(last_version), "{scenario}: unexpected Undo entry");
            history.refresh().unwrap();
            assert!(history.state().thread(workspace, thread).unwrap().messages().is_empty());
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
        FIXTURE.take();
    });
}

#[test]
fn native_keyboard_response_consumes_only_current_timer() {
    const CASE: &str = "native_keyboard_response_consumes_only_current_timer";
    window_tabs_test::on_worker_desktop(CASE, || {
        thread_local! { static REVIEWED: Cell<u32> = const { Cell::new(0) }; }
        unsafe extern "system" fn dismiss(owner: HWND, _: u32, timer: usize, _: u32) {
            if let Some(dialog) = owned_popup(owner) {
                REVIEWED.set(REVIEWED.get() + 1);
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    SendMessageW(dialog, WM_CLOSE, None, None);
                }
            }
        }

        let scratch = tempfile::tempdir().unwrap();
        let (sent, observed) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        let model = ModelSelection::gemini("gemini-single-consumption".into()).unwrap();
        state.last_provider.set(model.provider());
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: model.provider(), model: model.name().into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        state.enable_document_tabs(owner).unwrap();
        let original_tab = state.active_document_tab();
        let start = || {
            with_review_driver(owner, model.provider(), Some(model.name()), None, None,
                || window_tabs_test::shortcut(state, owner, VK_M.0, true, true));
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(), (model.clone(), "합성 질문".into()));
            wait_for_worker(state);
            state.model_session.test_worker().unwrap().id
        };
        let signal = |id| unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None) };
        let id = start();
        assert!(state.create_document_tab(owner, None));
        assert_ne!(state.active_document_tab(), original_tab);
        let tab = state.active_document_tab();
        let version = state.preview.borrow().text_snapshot().unwrap().version;
        signal(id + 1);
        assert_eq!(state.model_session.test_worker().unwrap().id, id);
        assert!(owned_popup(owner).is_none());

        let timer = unsafe { SetTimer(Some(owner), 137, 25, Some(dismiss)) };
        assert_ne!(timer, 0);
        signal(id);
        unsafe { let _ = KillTimer(Some(owner), timer); }
        assert_eq!(REVIEWED.get(), 1);
        assert!(!state.model_session.has_request());
        let notice = state.preview.borrow().notice().map(str::to_owned);
        signal(id);
        assert_eq!(state.preview.borrow().notice(), notice.as_deref());
        assert!(owned_popup(owner).is_none());
        assert_eq!(state.active_document_tab(), tab);
        assert!(state.preview.borrow().is_current_version(version));

        let cancelled = start();
        assert_ne!(cancelled, id);
        signal(id);
        assert_eq!(state.model_session.test_worker().unwrap().id, cancelled);
        assert!(state.model_session.cancel_request());
        signal(cancelled);
        signal(cancelled);
        assert!(!state.model_session.has_request());
        assert_eq!(state.preview.borrow().notice(), Some("AI 요청을 취소했습니다."));
        assert_eq!(REVIEWED.get(), 1);
        assert!(owned_popup(owner).is_none());
        assert!(!scratch.path().join("workspaces.json").exists());
        FIXTURE.take();
    });
}

#[test]
fn native_response_history_requires_separate_save_confirmation() {
    window_tabs_test::on_worker_desktop("native_response_history_requires_separate_save_confirmation", || {
        use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
        thread_local! {
            static SAVE: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
            static RESPONSE_SEEN: Cell<bool> = const { Cell::new(false) };
            static BEFORE_RESPONSE_CLOSE: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
        }
        unsafe extern "system" fn drive_response(owner: HWND, _: u32, timer: usize, _: u32) {
            let Some((save, deadline)) = SAVE.get() else { return };
            if let Some(dialog) = owned_popup(owner) {
                let mut title = [0; 64];
                let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
                match String::from_utf16_lossy(&title[..len]).as_str() {
                    "Gemini 응답" => {
                        if let Ok(field) = unsafe { GetDlgItem(Some(dialog), 106) } {
                            let mut content = [0; 64];
                            let len = unsafe { GetWindowTextW(field, &mut content) }.max(0) as usize;
                            RESPONSE_SEEN.set(String::from_utf16_lossy(&content[..len]) == "합성 변경");
                        }
                        if let Some(change) = BEFORE_RESPONSE_CLOSE.take() { change(); }
                        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None); }
                        return;
                    }
                    "업무 채팅에 저장" => {
                        SAVE.set(None);
                        unsafe {
                            let _ = KillTimer(Some(owner), timer);
                            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(if save { IDYES.0 } else { IDNO.0 } as usize)), None);
                        }
                        return;
                    }
                    _ => {}
                }
            }
            if Instant::now() >= deadline {
                unsafe { let _ = KillTimer(Some(owner), timer); PostQuitMessage(1); }
            }
        }
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (sent, observed) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
        let mut history = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            history.apply(WorkspaceCommand::CreateWorkspace { name: "합성 응답".into() }).unwrap()
        else { panic!("workspace") };
        let thread = history.state().workspace(workspace).unwrap().active_thread();
        let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
        history.set_chat_model(workspace, thread, history.state().revision(), Some(model.clone())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: model.provider(), model: model.name().into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let version = state.preview.borrow().text_snapshot().unwrap().version;
        for (save, stale) in [(false, false), (true, true), (true, false)] {
            with_review_driver(owner, model.provider(), Some(model.name()), None, None, || menu(owner, MenuCommand::ModelGemini));
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(), (model.clone(), "합성 질문".into()));
            wait_for_worker(state);
            history.refresh().unwrap();
            assert!(history.state().thread(workspace, thread).unwrap().messages().is_empty());
            RESPONSE_SEEN.set(false);
            if stale {
                let directory = scratch.path().to_owned();
                BEFORE_RESPONSE_CLOSE.set(Some(Box::new(move || {
                    WorkspaceStore::open(&directory).unwrap().apply(WorkspaceCommand::RenameWorkspace {
                        workspace, name: "응답 확인 중 바뀐 업무".into(),
                    }).unwrap();
                })));
            }
            SAVE.set(Some((save, Instant::now() + Duration::from_secs(5))));
            let timer = unsafe { SetTimer(Some(owner), 133, 25, Some(drive_response)) };
            assert_ne!(timer, 0);
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None); let _ = KillTimer(Some(owner), timer); }
            assert_eq!(SAVE.take().is_some(), stale);
            assert!(RESPONSE_SEEN.get());
            assert_eq!(state.preview.borrow().notice(), Some(if stale {
                "업무 채팅 상태가 바뀌어 저장 확인을 열지 않았습니다."
            } else if save {
                "질문과 응답을 해당 업무 채팅에 저장했습니다."
            } else {
                "Gemini 응답을 확인했습니다."
            }));
            assert!(state.preview.borrow().is_current_version(version));
            history.refresh().unwrap();
            let messages = history.state().thread(workspace, thread).unwrap().messages();
            let texts: Vec<_> = messages.iter().map(|message| message.text()).collect();
            assert_eq!(texts, if save && !stale { vec!["합성 질문", "합성 변경"] } else { vec![] });
        }
        let WorkspaceChange::ThreadCreated(second) =
            history.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
        else { panic!("second thread") };
        let WorkspaceChange::WorkspaceCreated(neighbor) =
            history.apply(WorkspaceCommand::CreateWorkspace { name: "이웃 업무" }).unwrap()
        else { panic!("neighbor workspace") };
        let neighbor_thread = history.state().workspace(neighbor).unwrap().active_thread();
        let late_model = ModelSelection::gemini("gemini-late-isolation".into()).unwrap();
        state.model_preferences.borrow_mut()[0].model = late_model.name().into();
        for same_workspace in [true, false] {
            history.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            history.apply(WorkspaceCommand::SwitchThread { workspace, thread }).unwrap();
            history.set_chat_model(workspace, thread, history.state().revision(), Some(late_model.clone())).unwrap();
            let (release, gate) = mpsc::channel();
            *LATE_REPLY_GATE.lock().unwrap() = Some(gate);
            with_review_driver(owner, late_model.provider(), Some(late_model.name()), None, None,
                || menu(owner, MenuCommand::ModelGemini));
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(), (late_model.clone(), "합성 질문".into()));
            assert!(!state.model_session.test_worker().unwrap().finished);
            if same_workspace {
                switch_chat(owner, 1);
            } else {
                switch_workspace_selection(owner, 300, 306, 1);
            }
            let focus = unsafe { GetFocus() };
            let before = std::fs::read(scratch.path().join("workspaces.json")).unwrap();
            release.send(()).unwrap();
            wait_for_worker(state);
            RESPONSE_SEEN.set(false);
            SAVE.set(Some((true, Instant::now() + Duration::from_secs(5))));
            let timer = unsafe { SetTimer(Some(owner), 133, 25, Some(drive_response)) };
            assert_ne!(timer, 0);
            unsafe {
                SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None);
                let _ = KillTimer(Some(owner), timer);
            }
            assert!(SAVE.take().is_some() && !RESPONSE_SEEN.get());
            assert!(owned_popup(owner).is_none());
            assert_eq!(unsafe { GetFocus() }, focus);
            assert_eq!(state.preview.borrow().notice(), Some("요청을 승인한 업무 채팅이 현재 열려 있지 않습니다."));
            assert!(!state.model_session.has_request());
            assert_eq!(std::fs::read(scratch.path().join("workspaces.json")).unwrap(), before);
            history.refresh().unwrap();
            assert_eq!(history.state().active_workspace(), Some(if same_workspace { workspace } else { neighbor }));
            assert!(history.state().thread(workspace, second).unwrap().messages().is_empty());
            assert!(history.state().thread(neighbor, neighbor_thread).unwrap().messages().is_empty());
            assert_eq!(history.state().thread(workspace, thread).unwrap().messages().len(), 2);
            assert!(state.preview.borrow().is_current_version(version));
        }
        FIXTURE.take();
    });
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PdfDispatchCase { Approved, Cancelled, OtherChat, ChangedModel, ChangedDestination, ReplacedSource }

#[test]
#[ignore = "requires isolated Win32 desktop, JUEONY_PDFTOTEXT and JUEONY_PDF_UI_FIXTURE"]
fn native_pdf_chat_model_dispatch() {
    on_test_desktop("PdfChatModel", |_| exercise_pdf_dispatch());
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WordDispatchCase { Approved, Cancelled, OtherChat, ReplacedSource, InvalidDocument }

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn native_word_reference_dispatch() {
    on_test_desktop("WordReference", |_| exercise_word_dispatch());
}

fn exercise_word_dispatch() {
    use WordDispatchCase::*;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};

    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    assert!(unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool());
    let mut constrained_area = info.rcWork;
    constrained_area.left += 24;
    constrained_area.top += 24;
    constrained_area.right = constrained_area.right.min(constrained_area.left + (330 * dpi(owner) / 96) as i32);
    constrained_area.bottom = constrained_area.bottom.min(constrained_area.top + (388 * dpi(owner) / 96) as i32);
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let path = linked.join("sample.docx");
    let document = word_fixture::package(word_fixture::XML);
    let updated_document = word_fixture::package(&word_fixture::XML.replace("미선택", "갱신"));
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));

    let provider = ProviderId::AnthropicMessages;
    let model = ModelSelection::anthropic("claude-word-synthetic".into()).unwrap();
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: "unused-session-model".into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "Word 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
    else { panic!("thread") };
    store.attach_folder(workspace, &linked).unwrap();
    let scenario = pdf_driver::Scenario {
        files: 1, hits: 2, selection: 1, expected_rows: &[], verify_stale_query: false, insufficient_status: None,
        needle: "예산 & 😀", label: "sample.docx",
        location: "3번째 문단", excluded: &["미선택", "다음 줄", "삭제됨"],
    };

    for case in [Approved, Cancelled, OtherChat, ReplacedSource, InvalidDocument] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        if case == InvalidDocument {
            let invalid = word_fixture::package("<document><body /></document>");
            std::fs::write(&path, &invalid).unwrap();
            let (_, visited) = pdf_driver::drive_reference(owner, scenario, || false,
                || menu(owner, MenuCommand::ModelWithReference));
            assert_eq!(visited, 1);
            assert!(!state.model_session.has_request());
            assert!(observed.try_recv().is_err());
            assert_eq!(std::fs::read(&path).unwrap(), invalid);
            continue;
        }
        std::fs::write(&path, &document).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let source = path.clone();
        let replacement = updated_document.clone();
        let mutation = std::rc::Rc::new(Cell::new(false));
        let observed_mutation = mutation.clone();
        let decide = move || {
            let succeeded = match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread {
                    workspace, thread: second,
                }).is_ok(),
                ReplacedSource => std::fs::write(&source, &replacement).is_ok(),
                _ => true,
            };
            observed_mutation.set(succeeded);
            case != Cancelled
        };
        let open = || with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, decide, || menu(owner, MenuCommand::ModelWithReference))
        });
        let (_, visited) = if matches!(case, Approved | Cancelled) {
            pdf_driver::with_constrained_review(constrained_area, open)
        } else {
            open()
        };
        assert_eq!(visited, 3, "{case:?}");
        assert!(mutation.get(), "{case:?}");
        if case == Approved {
            let (id, worker) = state.model_session.take_test_worker().expect("approved Word worker");
            unsafe { let _ = KillTimer(Some(owner), id); }
            let ModelOutput::Text(outcome) = worker.finish().unwrap().unwrap()
            else { panic!("expected a text response to the approved DOCX reference") };
            assert_eq!(outcome.text, "합성 참고 응답");
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                (model.clone(), "합성 질문".to_owned()));
        } else {
            assert!(!state.model_session.has_request(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
        let expected = if case == ReplacedSource { &updated_document } else { &document };
        assert_eq!(&std::fs::read(&path).unwrap(), expected);
    }
    FIXTURE.take();
}

fn exercise_pdf_dispatch() {
    use PdfDispatchCase::*;

    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }

    let scratch = tempfile::tempdir().unwrap();
    let original_hwp = include_bytes!("../tests/fixtures/story.hwp");
    let editing = scratch.path().join("original.hwp");
    std::fs::write(&editing, original_hwp).unwrap();
    state.open_document_path(owner, editing.clone());
    assert!(state.preview.borrow().text_snapshot().is_ok());
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let pdf = std::fs::read(std::env::var_os("JUEONY_PDF_UI_FIXTURE").unwrap()).unwrap();
    let path = linked.join("sample.pdf");
    std::fs::write(linked.join("other.pdf"), &pdf).unwrap();

    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture {
        directory: scratch.path().to_owned(),
        port: SyntheticPort(sent),
        pdf_tool: Some(PathBuf::from(std::env::var_os("JUEONY_PDFTOTEXT").unwrap())),
    }));
    let provider = ProviderId::AnthropicMessages;
    let model = ModelSelection::anthropic("claude-synthetic".into()).unwrap();
    let changed_model = ModelSelection::anthropic("claude-later".into()).unwrap();
    let changed_destination = ModelSelection::gemini("claude-synthetic".into()).unwrap();
    assert_eq!(changed_model.destination(), model.destination());
    assert_ne!(changed_destination.destination(), model.destination());
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: "unused-session-model".into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });

    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "PDF 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
    else { panic!("thread") };
    store.attach_folder(workspace, &linked).unwrap();

    for case in [Approved, Cancelled, OtherChat, ChangedModel, ChangedDestination, ReplacedSource] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        std::fs::write(&path, &pdf).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let replacement = path.clone();
        let updated = std::rc::Rc::new(Cell::new(false));
        let signalled = updated.clone();
        let changed = match case {
            ChangedModel => Some(changed_model.clone()),
            ChangedDestination => Some(changed_destination.clone()),
            _ => None,
        };
        let decide = move || {
            let succeeded = match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread {
                    workspace, thread: second,
                }).is_ok(),
                ChangedModel | ChangedDestination => competing.set_chat_model(
                    workspace, first, competing.state().revision(), changed.clone(),
                ).is_ok(),
                ReplacedSource => std::fs::write(&replacement, b"replaced while reviewing").is_ok(),
                _ => true,
            };
            signalled.set(succeeded);
            case != Cancelled
        };
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive(owner, true, decide, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{case:?}");
        assert!(updated.get(), "{case:?}");
        if case == Approved {
            let (id, worker) = state.model_session.take_test_worker().expect("approved PDF worker");
            unsafe { let _ = KillTimer(Some(owner), id); }
            let ModelOutput::Text(outcome) = worker.finish().unwrap().unwrap()
            else { panic!("expected a text response to the approved PDF reference") };
            assert_eq!(outcome.text, "합성 참고 응답");
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                (model.clone(), "합성 질문".to_owned()));
        } else {
            assert!(!state.model_session.has_request(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"replaced while reviewing");
    assert_eq!(std::fs::read(linked.join("other.pdf")).unwrap(), pdf);
    assert_eq!(std::fs::read(editing).unwrap(), original_hwp.as_slice());
    FIXTURE.take();
}

fn exercise_menu() {
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }

    let scratch = tempfile::tempdir().unwrap();
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
    for provider in [ProviderId::GeminiGenerateContent, ProviderId::AnthropicMessages] {
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: "unused-session-model".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
    }
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "둘째 채팅" }).unwrap()
    else { panic!("thread") };

    let gemini = ProviderId::GeminiGenerateContent;
    let claude = ProviderId::AnthropicMessages;
    with_review_driver(owner, gemini, None, Some("gemini-synthetic"), None, || {
        menu(owner, MenuCommand::ModelGemini);
    });
    assert_prompt_job(state, owner, &observed, gemini, "gemini-synthetic");
    store.refresh().unwrap();
    assert_eq!(store.state().thread(workspace, second).unwrap().model_settings().unwrap().selection().name(),
        "gemini-synthetic");
    switch_chat(owner, 0);
    store.refresh().unwrap();
    assert_eq!(store.state().workspace(workspace).unwrap().active_thread(), first);
    with_review_driver(owner, claude, None, Some("claude-synthetic"), None, || {
        menu(owner, MenuCommand::ModelClaude);
    });
    assert_prompt_job(state, owner, &observed, claude, "claude-synthetic");
    store.refresh().unwrap();
    switch_chat(owner, 1);
    store.refresh().unwrap();
    assert_eq!(store.state().workspace(workspace).unwrap().active_thread(), second);

    let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
    let changed = std::rc::Rc::new(Cell::new(false));
    let recorded = changed.clone();
    with_review_driver(owner, gemini, Some("gemini-synthetic"), None, Some(Box::new(move || {
        let result = ModelSelection::gemini("gemini-later".into()).ok().and_then(|model| {
            competing.set_chat_model(workspace, second, competing.state().revision(), Some(model)).ok()
        });
        recorded.set(result == Some(WorkspaceChange::Updated));
    })), || menu(owner, MenuCommand::ModelPrompt));
    assert!(changed.get());
    assert!(!state.model_session.has_request());
    assert!(observed.try_recv().is_err());

    let input = scratch.path().join("synthetic.hwpx");
    let mut editor = jueony_editor_native::open();
    let version = editor.create_document().unwrap();
    let version = editor.replace_text(ReplaceText {
        version, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        replacement: "ABCD",
    }).unwrap();
    std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    state.open_document_path(owner, input);
    select_fixture_body(state);

    for accept in [false, true] {
        with_review_driver(owner, gemini, Some("gemini-later"), None, None, || {
            window_tabs_test::shortcut(state, owner, VK_R.0, true, true);
        });
        let (model, prompt) = observed.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((model.provider(), model.name()), (gemini, "gemini-later"));
        assert!(prompt.ends_with("ABCD"), "transmitted Gemini prompt {prompt:?}");
        wait_for_worker(state);
        REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
        let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
        assert_ne!(timer, 0);
        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(state.model_session.test_worker().unwrap().id)), None); }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        assert!(REVIEW_ACTION.take().is_none());
        let mut message = MSG::default();
        let queued = unsafe {
            PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
        }.as_bool();
        assert_eq!(queued, accept);
        if queued {
            unsafe { DispatchMessageW(&message); }
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "합성 변경");
            menu(owner, MenuCommand::Undo);
        }
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");
    }
    store.refresh().unwrap();
    let revision = store.state().revision();
    store.append_exchange(workspace, second, revision, "첫 업무 질문", "첫 업무 답").unwrap();
    let WorkspaceChange::WorkspaceCreated(other_workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap()
    else { panic!("second workspace") };
    let other_thread = store.state().workspace(other_workspace).unwrap().active_thread();
    let revision = store.state().revision();
    store.append_exchange(other_workspace, other_thread, revision, "별도 질문", "별도 답").unwrap();
    switch_workspace_selection(owner, 300, 306, 0);
    store.refresh().unwrap();
    assert_eq!(store.state().active_workspace(), Some(workspace));
    let tab = state.active_document_tab();
    let view = state.view.get().preference();
    let document = state.preview.borrow().file_path().unwrap().to_path_buf();
    menu(owner, MenuCommand::NewTab);
    let parked_tab = state.active_document_tab();
    assert_ne!(parked_tab, tab);
    window_tabs_test::shortcut(state, owner, VK_TAB.0, true, true);
    assert_eq!(state.active_document_tab(), tab);
    let first_history = read_active_history(owner);
    assert_eq!(first_history[0], "합성 업무");
    assert_eq!(first_history[1], "둘째 채팅");
    assert!(first_history[2].contains("첫 업무 질문") && !first_history[2].contains("별도 질문"));

    let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
    let switched = std::rc::Rc::new(Cell::new(false));
    let observed_switch = switched.clone();
    with_review_driver(owner, gemini, Some("gemini-later"), None, Some(Box::new(move || {
        observed_switch.set(competing.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).is_ok());
    })), || window_tabs_test::shortcut(state, owner, VK_M.0, true, true));
    assert!(switched.get());
    assert!(!state.model_session.has_request());
    assert!(observed.try_recv().is_err());
    assert_eq!(state.preview.borrow().notice(), Some("업무 데이터가 바뀌었습니다. 목록을 다시 읽으세요."));
    store.refresh().unwrap();
    assert_eq!(store.state().active_workspace(), Some(other_workspace));
    assert_eq!(store.state().thread(workspace, second).unwrap().model_settings().unwrap().selection().name(), "gemini-later");
    assert!(store.state().thread(other_workspace, other_thread).unwrap().model_settings().is_none());

    let other_history = read_active_history(owner);
    assert_eq!(other_history[0], "별도 업무");
    assert!(other_history[2].contains("별도 질문") && !other_history[2].contains("첫 업무 질문"));
    assert_eq!(state.active_document_tab(), tab);
    assert_eq!(state.view.get().preference(), view);
    assert_eq!(state.preview.borrow().file_path(), Some(document.as_path()));
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");
    assert!(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(owner) }.as_bool());
    window_tabs_test::shortcut(state, owner, VK_TAB.0, true, false);
    assert_eq!(state.active_document_tab(), parked_tab);
    assert!(state.preview.borrow().file_path().is_none());
    menu(owner, MenuCommand::CloseTab);
    assert_eq!(state.active_document_tab(), tab);
    FIXTURE.take();
}

fn menu(owner: HWND, command: MenuCommand) {
    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None); }
}

fn assert_prompt_job(
    state: &WindowState, owner: HWND, observed: &Receiver<(ModelSelection, String)>,
    provider: ProviderId, name: &str,
) {
    let (id, worker) = state.model_session.take_test_worker().unwrap();
    unsafe { let _ = KillTimer(Some(owner), id); }
    let ModelOutput::Text(result) = worker.finish().unwrap().unwrap() else { panic!("expected text") };
    let (selection, prompt) = observed.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!((selection.provider(), selection.name()), (provider, name));
    assert_eq!(selection, result.selection);
    assert_eq!(prompt, "합성 질문");
}

fn wait_for_worker(state: &WindowState) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !state.model_session.test_worker().unwrap().finished {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[cfg(feature = "model-loopback-tests")]
pub(super) fn budget_cell_agent_fixture(state: &WindowState, workspace: &std::path::Path, policy: &std::path::Path, excel: bool) {
    use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: workspace.to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    state.last_provider.set(ProviderId::OpenAiResponses);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider: ProviderId::OpenAiResponses, model: OPENAI_BOOKMARK_MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let destination = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap().destination();
    let uploads = if excel { &["prompt", "reference_excerpt"][..] } else { &["prompt"][..] };
    std::fs::write(policy, serde_json::json!({"version":1,"rules":[{
        "provider":"open_ai","model":OPENAI_BOOKMARK_MODEL,"destination":destination,"uploads":uploads
    }]}).to_string()).unwrap();
    window_institution_policy_test::set_institutional_policy_fixture(Some(policy.as_os_str().to_owned()));
}

#[cfg(feature = "model-loopback-tests")]
pub(super) fn budget_cell_agent_review(
    state: &WindowState, owner: HWND, old: &str, new: &str, accept: bool, before_apply: impl FnOnce(),
    excel: bool,
) {
    use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
    use serde_json::{Value, json};
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG};

    let tool = "replace_simple_cell_text";
    let reply = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":"budget-cell","name":tool,
        "arguments":json!({"slot":0,"replacement":new}).to_string()
    }]}).to_string();
    let (port, wire, server) = openai_server(reply.into_bytes(), false);
    OPENAI_WIRE.set(Some(port));
    let launch = || with_review_driver(owner, ProviderId::OpenAiResponses, Some(OPENAI_BOOKMARK_MODEL), None, None,
        || {
            menu(owner, if excel { MenuCommand::ModelSimpleCellTextWithExcel } else { MenuCommand::ModelSimpleCellText });
            assert!(state.model_session.has_request(), "셀 교체 요청이 시작되지 않았습니다. {:?}",
                state.preview.borrow().notice());
        });
    if excel {
        let scenario = pdf_driver::Scenario {
            files: 1, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
            insufficient_status: None, needle: "14500000", label: "proof.xlsx", location: "현행!C2",
            excluded: &["제목", "11000000"],
        };
        let (_, visited) = pdf_driver::with_background_search(|| pdf_driver::drive_reference(owner, scenario, || true, launch));
        assert_eq!(visited, 3);
    } else { launch(); }
    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    let input = if excel {
        let content = payload["input"][0]["content"].as_array().unwrap();
        assert_eq!(payload["input"][0]["role"], "user");
        assert_eq!(content.len(), 2);
        let data: Value = serde_json::from_str(content[1]["text"].as_str().unwrap()).unwrap();
        let citations = data["citations"].as_array().unwrap();
        assert_eq!(citations.len(), 1);
        assert_eq!(citations[0]["location"], json!({"kind":"excel_cell","sheet":"현행","cell":"C2"}));
        assert_eq!(citations[0]["excerpt"], "14500000");
        content[0]["text"].as_str().unwrap()
    } else { payload["input"].as_str().unwrap() };
    assert!(input.ends_with(&serde_json::to_string(old).unwrap()));
    assert!(!input.contains("장비비") && !input.contains(new));
    assert_eq!(payload["tool_choice"], json!({"type":"function","name":tool}));
    server.join().unwrap();
    wait_for_worker(state);
    let worker = state.model_session.test_worker().unwrap().id;
    REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
    assert_ne!(timer, 0);
    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); let _ = KillTimer(Some(owner), timer); }
    assert!(REVIEW_ACTION.take().is_none());
    let mut msg = MSG::default();
    let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    assert_eq!(queued, accept);
    if queued {
        before_apply();
        unsafe { DispatchMessageW(&msg); }
    }
    assert!(!state.model_session.has_request() && !state.model_session.has_review());
}

unsafe extern "system" fn drive_tool_review(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((accept, deadline)) = REVIEW_ACTION.get() else { return };
    let Some(dialog) = owned_popup(owner) else {
        if Instant::now() >= deadline {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                PostQuitMessage(1);
            }
        }
        return;
    };
    REVIEW_ACTION.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        let command = if accept { IDOK } else { IDCANCEL };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
    }
}


fn switch_chat(owner: HWND, index: usize) {
    switch_workspace_selection(owner, 301, 309, index);
}

fn switch_workspace_selection(owner: HWND, control: i32, command: u16, index: usize) {
    WORKSPACE_SWITCH.set(Some((control, command, index, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 128, 25, Some(drive_chat_switch)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::Workspaces);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    assert!(WORKSPACE_SWITCH.take().is_none());
}

fn read_active_history(owner: HWND) -> [String; 3] {
    let timer = unsafe { SetTimer(Some(owner), 129, 25, Some(capture_history)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::WorkspaceChat);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    HISTORY_CAPTURE.take().expect("the active chat history dialog opened")
}

unsafe extern "system" fn capture_history(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let fields = [100, 101, 102].map(|control| {
        let mut text = [0u16; 256];
        let units = unsafe { GetDlgItemTextW(dialog, control, &mut text) };
        String::from_utf16_lossy(&text[..units as usize])
    });
    HISTORY_CAPTURE.replace(Some(fields));
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_CLOSE, None, None);
    }
}

fn owned_popup(owner: HWND) -> Option<HWND> {
    unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| {
        popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner)
    })
}

unsafe extern "system" fn drive_chat_switch(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((control, command, index, deadline)) = WORKSPACE_SWITCH.get() else { return };
    let popup = owned_popup(owner);
    if let Some((dialog, threads)) = popup.and_then(|dialog| {
        unsafe { GetDlgItem(Some(dialog), control) }.ok().map(|list| (dialog, list))
    }) {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if SendMessageW(threads, LB_SETCURSEL, Some(WPARAM(index)), None).0 == index as isize {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(command))), None);
                WORKSPACE_SWITCH.set(None);
            }
            SendMessageW(dialog, WM_CLOSE, None, None);
        }
    } else if Instant::now() >= deadline {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(dialog) = popup {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
    }
}

#[cfg(feature = "model-loopback-tests")]
#[path = "window_provider_credential_test.rs"]
mod provider_credential_test;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_manual_macro_model_test.rs"]
mod manual_macro_model_test;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_recipe_test.rs"]
mod agent_recipe_test;
