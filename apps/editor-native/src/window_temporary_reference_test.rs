use super::*;

#[test]
#[ignore = "requires an isolated Win32 desktop for native file dialogs"]
fn native_folderless_reference_dispatch() {
    on_test_desktop("TemporaryReference", |_| exercise(FileInput::Picker, false));
}

#[test]
#[ignore = "requires an isolated Win32 desktop for reference dialogs"]
fn native_dropped_reference_dispatch() {
    on_test_desktop("DroppedReference", |_| exercise(FileInput::Drop, false));
}

#[test]
#[ignore = "requires an isolated Win32 desktop for reference dialogs"]
fn native_synthetic_pasted_reference_dispatch() {
    on_test_desktop("PastedReference", |_| exercise(FileInput::SyntheticClipboard, false));
}

#[test]
#[ignore = "requires a private Win32 clipboard station"]
fn native_pasted_reference_dispatch() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "native_pasted_reference_worker", "--nocapture", "--test-threads=1"])
        .env("JUEONY_CLIP_TEST_STATION", format!("JueonyClipboard-{}", std::process::id()))
        .output().unwrap();
    print!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
#[ignore = "worker for the private Windows file clipboard test"]
fn native_pasted_reference_worker() {
    crate::window::body_span_paste_test::private_clipboard::enter_private_clipboard_station();
    exercise(FileInput::Clipboard, false);
}

#[derive(Clone, Copy, Debug)]
enum FileInput { Picker, Drop, Clipboard, SyntheticClipboard }

fn send_file_input(dialog: HWND, paths: &[std::path::PathBuf], input: FileInput) {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::{DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData}, Ole::CF_HDROP};
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::UI::{Shell::{DROPFILES, HDROP}, WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongW, WM_DROPFILES, WS_EX_ACCEPTFILES,
    }};
    use windows::core::BOOL;

    let paths: Vec<u16> = paths.iter().flat_map(|path| path.as_os_str().encode_wide().chain([0]))
        .chain([0]).collect();
    let header_size = size_of::<DROPFILES>();
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, header_size + paths.len() * size_of::<u16>()) }.unwrap();
    unsafe {
        let buffer = GlobalLock(memory).cast::<u8>();
        assert!(!buffer.is_null());
        buffer.cast::<DROPFILES>().write(DROPFILES {
            pFiles: header_size as u32, fWide: BOOL(1), ..Default::default()
        });
        std::ptr::copy_nonoverlapping(paths.as_ptr(), buffer.add(header_size).cast(), paths.len());
        let _ = GlobalUnlock(memory);
        if matches!(input, FileInput::Drop) {
            assert_ne!(GetWindowLongW(dialog, GWL_EXSTYLE) as u32 & WS_EX_ACCEPTFILES.0, 0);
            // The dialog owns the synthetic HDROP supplied through WM_DROPFILES.
            SendMessageW(dialog, WM_DROPFILES, Some(WPARAM(memory.0 as usize)), None);
        } else if matches!(input, FileInput::SyntheticClipboard) {
            crate::clipboard::SYNTHETIC_FILE_CLIPBOARD.set(Some(HDROP(memory.0)));
            click_paste_file(dialog);
            let unused = crate::clipboard::SYNTHETIC_FILE_CLIPBOARD.take();
            let _ = GlobalFree(Some(memory));
            assert!(unused.is_none());
        } else {
            let result = OpenClipboard(Some(dialog)).and_then(|()| {
                let result = EmptyClipboard().and_then(|()| SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(memory.0))));
                let _ = CloseClipboard();
                result
            });
            if result.is_err() {
                let _ = GlobalFree(Some(memory));
            }
            result.unwrap();
            click_paste_file(dialog);
        }
    }
}

fn click_paste_file(dialog: HWND) {
    let paste = unsafe { GetDlgItem(Some(dialog), 114) }.unwrap();
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(114)), Some(LPARAM(paste.0 as isize))) };
}

#[test]
#[ignore = "requires an isolated Win32 desktop for question search dialogs"]
fn native_question_reference_dispatch() {
    on_test_desktop("QuestionReference", |_| {
        pdf_driver::with_question("근거 미선택", || exercise(FileInput::Picker, true));
    });
}

fn exercise(input: FileInput, question: bool) {
    let drop_input = !matches!(input, FileInput::Picker);
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use serde_json::{Value, json};
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    state.enable_document_tabs(owner).unwrap();
    menu(owner, MenuCommand::NewTab);
    let active_tab = state.active_document_tab().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 임시 첨부" }).unwrap()
    else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let model = ModelSelection::openai("synthetic-temporary-reference".into()).unwrap();
    store.set_chat_model(workspace, thread, store.state().revision(), Some(model.clone())).unwrap();
    let provider = ProviderId::OpenAiResponses;
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: model.name().into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));

    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let document = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        replacement: "근거 😀 미선택",
    }).unwrap();
    let sources = [
        ("proof.hwp", editor.encode_document(document, DocumentFormat::Hwp).unwrap(), 0),
        ("proof.hwpx", editor.encode_document(document, DocumentFormat::Hwpx).unwrap(), 0),
        ("proof.txt", "\u{feff}다른 줄\r\n\r\n근거 😀 미선택".as_bytes().to_vec(), 2),
        ("proof.md", "다른 줄\n근거 😀 미선택".as_bytes().to_vec(), 1),
    ];
    for (label, bytes, paragraph) in sources {
        let path = scratch.path().join(label);
        std::fs::write(&path, &bytes).unwrap();
        let location = match paragraph {
            0 => "1구역 본문 1번째 문단",
            1 => "1구역 본문 2번째 문단",
            _ => "1구역 본문 3번째 문단",
        };
        let (excerpt, excluded): (&str, &[&str]) = if question {
            ("근거 😀 미선택", &["다른 줄"])
        } else {
            ("근거 😀", &["미선택", "다른 줄"])
        };
        let scenario = pdf_driver::Scenario {
            files: 0, hits: 1, selection: 0, expected_rows: &[], verify_stale_query: false,
            insufficient_status: None, needle: excerpt, label, location, excluded,
        };
        for action in ["approve", "cancel_picker", "close_search", "cancel_review", "switch_tab", "replace", "switch_chat", "switch_workspace", "multiple", "unsupported", "text_only"] {
            let bad_input = matches!(action, "multiple" | "unsupported" | "text_only");
            if (drop_input && matches!(action, "cancel_picker" | "switch_tab")) || (!drop_input && bad_input)
                || (action == "text_only" && !matches!(input, FileInput::Clipboard)) {
                continue;
            }
            if action != "approve" && label != "proof.md" {
                continue;
            }
            std::fs::write(&path, &bytes).unwrap();
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            store.apply(WorkspaceCommand::SwitchThread { workspace, thread }).unwrap();
            if !drop_input {
                crate::file_dialog::TEMPORARY_REFERENCE_REQUEST.set(Some((path.clone(), action == "cancel_picker")));
            }
            let wire = std::rc::Rc::new(RefCell::new(None));
            let delivered = wire.clone();
            let changed_path = path.clone();
            let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
            let decide = move || match action {
                "approve" => { delivered.replace(Some(queue_openai_reference_response())); true }
                "cancel_review" => false,
                "switch_tab" => {
                    use windows::Win32::UI::Input::KeyboardAndMouse::{
                        GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_TAB,
                    };
                    let mut saved = [0; 256];
                    unsafe {
                        GetKeyboardState(&mut saved).unwrap();
                        let mut pressed = saved;
                        pressed[VK_CONTROL.0 as usize] = 0x80;
                        SetKeyboardState(&pressed).unwrap();
                        SendMessageW(owner, WM_KEYDOWN, Some(WPARAM(VK_TAB.0.into())), Some(LPARAM(1)));
                        SetKeyboardState(&saved).unwrap();
                    }
                    false
                }
                "replace" => std::fs::write(&changed_path, "교체\n근거 😀").is_ok(),
                "switch_chat" => competing.apply(WorkspaceCommand::CreateThread { workspace, title: "타 채팅" }).is_ok(),
                "switch_workspace" => competing.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).is_ok(),
                _ => false,
            };
            let run = || {
                if drop_input {
                    let mut paths = vec![path.clone()];
                    if action == "multiple" {
                        let second = path.with_file_name("second file.md");
                        std::fs::write(&second, &bytes).unwrap();
                        paths.push(second);
                    } else if action == "unsupported" {
                        paths[0].set_extension("pdf");
                        std::fs::write(&paths[0], &bytes).unwrap();
                    }
                    pdf_driver::with_file_input(move |dialog| {
                        if action == "text_only" {
                            use crate::clipboard::{TextClipboard, WindowsClipboard};
                            WindowsClipboard(dialog).write(paths[0].to_str().unwrap()).unwrap();
                            click_paste_file(dialog);
                        } else {
                            send_file_input(dialog, &paths, input);
                        }
                        if bad_input {
                            let mut status = [0u16; 120];
                            let count = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(dialog, 100, &mut status) };
                            assert!(String::from_utf16_lossy(&status[..count as usize]).contains("HWP, HWPX, TXT, MD"));
                            unsafe { SendMessageW(dialog, windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, None, None) };
                        }
                    }, || menu(owner, MenuCommand::ModelWithReference))
                } else {
                    menu(owner, MenuCommand::ModelWithReference)
                }
            };
            let invoke = || pdf_driver::drive_reference(owner, scenario, decide,
                run);
            let (_, visited) = match action {
                "cancel_picker" | "multiple" | "unsupported" | "text_only" => invoke(),
                "close_search" => pdf_driver::drive_close_search(owner, scenario, run),
                _ => with_review_driver(owner, provider, Some(model.name()), None, None, invoke),
            };
            assert!(crate::file_dialog::TEMPORARY_REFERENCE_REQUEST.take().is_none());
            assert_eq!(visited, match action { "cancel_picker" | "multiple" | "unsupported" | "text_only" => 1, "close_search" => 2, _ => 3 }, "{label} {action}");
            if action == "approve" {
                let (request, server) = wire.take().unwrap();
                let request: Value = serde_json::from_slice(&request.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
                server.join().unwrap();
                let (id, worker) = state.model_session.take_test_worker().unwrap();
                unsafe { let _ = KillTimer(Some(owner), id); }
                assert!(worker.finish().unwrap().is_ok());
                let content = request["input"][0]["content"].as_array().unwrap();
                assert_eq!(content.len(), 2);
                let citation: Value = serde_json::from_str(content[1]["text"].as_str().unwrap()).unwrap();
                assert_eq!(citation, json!({
                    "type": "jueony_reference_data", "citations": [{
                        "label": label, "location": {"kind":"body", "section":0, "paragraph": paragraph},
                        "bytes": {"start":0, "end":excerpt.len()}, "excerpt": excerpt
                    }]
                }));
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            } else {
                assert!(!state.model_session.has_request(), "{action}");
                assert!(wire.take().is_none(), "{action}");
            }
            assert!(observed.try_recv().is_err(), "{action}");
            assert_eq!(state.active_document_tab(), Some(active_tab));
            if action != "replace" {
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
            println!("{input:?} {label} {action}: {visited} dialogs, expected dispatch verified");
        }
    }
    FIXTURE.take();
}
