use super::*;
use crate::find_dialog::FindDirection;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL as MODEL;
use serde_json::{Value, json};

const TOOL: &str = "merge_adjacent_body_sections";
const PROMPT: &str = "로컬에서 확인한 인접 본문 구역 합치기를 제안하세요.";

/// 이 루프백 시험이 다루는 구역 편집.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wire {
    /// 인접 본문 구역 합치기(A026).
    Merge,
    /// 앞뒤 구역 사이의 빈 구역 삭제(R04·A027).
    RemoveMiddle,
    /// 마지막 빈 구역 삭제(G064).
    RemoveFinal,
}

#[test]
fn native_openai_a026_section_merge() {
    window_tabs_test::on_worker_desktop("native_openai_a026_section_merge", || exercise(Wire::Merge));
}

#[test]
fn native_openai_r04_remove_empty_middle_section() {
    window_tabs_test::on_worker_desktop("native_openai_r04_remove_empty_middle_section", || exercise(Wire::RemoveMiddle));
}

/// A027: AI 메뉴 1864로 빈 중간 구역 삭제를 요청하고, 루프백 모델 응답을 검토해 한 번 거절·한 번 승인한 뒤
/// 결과와 한 번의 되돌리기를 HWP·HWPX에서 확인한다(전송 거절·주입 인수·오래된 탭·원본 교체 거절 포함).
#[test]
fn a027_agent_window_menu_1864_removes_the_middle_empty_section_with_decline_approve_and_undo() {
    window_tabs_test::on_worker_desktop(
        "a027_agent_window_menu_1864_removes_the_middle_empty_section_with_decline_approve_and_undo",
        || exercise(Wire::RemoveMiddle),
    );
}

/// G064: 같은 메뉴 1864의 흐름으로 마지막 빈 구역을 지우고 캐럿이 앞 구역 끝에 오는지 확인한다.
#[test]
fn g064_agent_window_menu_1864_removes_the_final_empty_section_with_decline_approve_and_undo() {
    window_tabs_test::on_worker_desktop(
        "g064_agent_window_menu_1864_removes_the_final_empty_section_with_decline_approve_and_undo",
        || exercise(Wire::RemoveFinal),
    );
}

fn exercise(wire: Wire) {
        let remove = wire != Wire::Merge;
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        window_institution_policy_test::set_institutional_policy_fixture(None);
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        // 20초 동안 아무도 답하지 않는 대화상자·메뉴는 닫고 시험을 실패시킨다(멈추지 않게).
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "section agent window steps".to_owned());
        if remove {
            // 통합 뒤에도 메뉴 1864는 새 문구로 설치되어 있다(1865·1866 머리말·꼬리말 항목 옆).
            use windows::Win32::UI::WindowsAndMessaging::{GetMenuStringW, MF_BYCOMMAND};
            let mut label = [0u16; 64];
            let length = unsafe {
                GetMenuStringW(crate::document_menu::document_menu(owner), MenuCommand::ModelRemoveEmptySection as u32, Some(&mut label), MF_BYCOMMAND)
            };
            assert_eq!(String::from_utf16_lossy(&label[..length.max(0) as usize]), "OpenAI 빈 본문 구역 삭제 제안…");
        }
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let provider = ProviderId::OpenAiResponses;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut author = jueony_editor_native::open();
        let seed = if remove {
            use jueony_editor_native::{Paragraph, ReplaceText, TextPosition, TextRange};
            let first = Paragraph { section: 0, index: 0 };
            let middle = Paragraph { section: 1, index: 0 };
            let blank = author.create_document().unwrap();
            // 마지막 빈 구역은 "앞" | 빈 구역, 중간 빈 구역은 "앞" | 빈 구역 | "뒤"다. 빈 구역은 어느 쪽이든 2구역이다.
            let final_section = wire == Wire::RemoveFinal;
            let authored = author.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: first, bytes: 0..0 },
                replacement: if final_section { "앞임" } else { "앞임뒤" },
            }).unwrap();
            let mut broken = author.insert_section_break(authored, TextPosition { paragraph: first, byte: "앞".len() }).unwrap().version;
            if !final_section {
                broken = author.insert_section_break(broken, TextPosition { paragraph: middle, byte: "임".len() }).unwrap().version;
            }
            author.replace_text(ReplaceText {
                version: broken,
                range: TextRange { paragraph: middle, bytes: 0.."임".len() },
                replacement: "",
            }).unwrap()
        } else {
            author.open_document(include_bytes!("../tests/fixtures/section-merge-page-break.hwpx")).unwrap()
        };
        let invoke = || menu(owner, if remove { MenuCommand::ModelRemoveEmptySection } else { MenuCommand::ModelSectionMerge });
        let (tool, prompt) = if remove {
            ("remove_empty_body_section", "로컬에서 확인한 빈 본문 구역 삭제를 제안하세요.")
        } else { (TOOL, PROMPT) };
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = author.encode_document(seed, format).unwrap();
            for case in ["first-section", "network-cancel", "edit-cancel", "inject", "stale", "apply"]
                .into_iter().chain(remove.then_some("same-bytes"))
            {
                let path = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&path, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let before = stamp();
                if case == "first-section" {
                    invoke();
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    continue;
                }
                if remove {
                    let fixture = author.open_document(&original).unwrap();
                    crate::window::window_remove_empty_section::tests::click_middle(&window, &author, fixture);
                } else {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("오른쪽", FindDirection::Forward).unwrap();
                    preview.move_horizontal(Direction::Right, false);
                    assert_eq!(preview.body_insertion().unwrap().1.paragraph.section, 1);
                    state.sync_active_tsf(&mut preview);
                }
                if case == "network-cancel" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    decline_network_review(owner, provider, MODEL, invoke);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert!(listener.accept().is_err());
                    assert!(!state.model_session.has_request());
                    assert_eq!(stamp(), before);
                    continue;
                }
                let arguments = if case == "inject" { json!({"slot":0,"right":2}) } else { json!({"slot":0}) };
                let response = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
                    "call_id":"call_merge","name":tool,"arguments":arguments.to_string()}]}).to_string().into_bytes();
                let (port, received, server) = openai_server(response, false);
                OPENAI_WIRE.set(Some(port));
                with_review_driver(owner, provider, Some(MODEL), None, None, invoke);
                let sent: Value = serde_json::from_slice(&received.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
                server.join().unwrap();
                assert_eq!(sent["input"], prompt);
                assert_eq!(sent["tool_choice"], json!({"type":"function","name":tool}));
                assert_eq!(sent["tools"].as_array().unwrap().len(), 1);
                assert_eq!(sent["tools"][0]["parameters"], json!({
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]}},
                    "required":["slot"],"additionalProperties":false
                }));
                wait_for_worker(state);
                let id = state.model_session.test_worker().unwrap().id;
                if case != "inject" {
                    REVIEW_ACTION.set(Some((case != "edit-cancel", Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) }, 0);
                }
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None);
                    let _ = KillTimer(Some(owner), 127);
                }
                assert!(REVIEW_ACTION.take().is_none());
                if case == "inject" {
                    assert_eq!(state.preview.borrow().notice(), Some(ModelFailure::InvalidResponse.to_string().as_str()));
                }
                assert_eq!(stamp(), before);
                let mut queued = MSG::default();
                let has_apply = unsafe { PeekMessageW(&mut queued, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(has_apply, matches!(case, "stale" | "apply" | "same-bytes"));
                if case == "stale" {
                    if remove {
                        let replacement = scratch.path().join(format!("other.{ext}"));
                        std::fs::write(&replacement, &original).unwrap();
                        assert!(state.create_document_tab(owner, Some(replacement)));
                    } else {
                        state.preview.borrow_mut().move_horizontal(Direction::Left, false);
                    }
                }
                if case == "same-bytes" {
                    let displaced = scratch.path().join(format!("displaced.{ext}"));
                    std::fs::rename(&path, &displaced).unwrap();
                    std::fs::copy(displaced, &path).unwrap();
                }
                let active = stamp();
                if has_apply { unsafe { DispatchMessageW(&queued); } }
                if case == "apply" {
                    assert_eq!(stamp().revision, before.revision + 1);
                    if wire == Wire::RemoveFinal {
                        // 마지막 구역을 지우면 캐럿은 앞 구역 끝으로 간다.
                        use jueony_editor_native::{Paragraph, TextPosition};
                        assert_eq!(state.preview.borrow().body_insertion().unwrap().1,
                            TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "앞".len() });
                    }
                    // 편집 뒤·되돌린 뒤 쪽 수와 남아 있어야 하는 글자.
                    let (edited_pages, undone_pages, kept) = match wire {
                        Wire::Merge => (3, 4, "오른쪽"),
                        Wire::RemoveMiddle => (2, 3, "뒤"),
                        Wire::RemoveFinal => (1, 2, "앞"),
                    };
                    let original_layout = if remove {
                        let opened = author.open_document(&original).unwrap();
                        Some(author.page_layout(opened, 0..undone_pages).unwrap())
                    } else { None };
                    for (phase, pages) in [("edited", edited_pages), ("undo", undone_pages)] {
                        if phase == "undo" { menu(owner, MenuCommand::Undo); }
                        let copy = scratch.path().join(format!("{phase}.{ext}"));
                        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                        let saved = author.open_file(copy).unwrap();
                        let layout = author.page_layout(saved, 0..pages).unwrap();
                        assert_eq!(layout.total_pages, pages);
                        assert!(layout.pages.iter().flat_map(|page| &page.text).any(|run| run.text == kept));
                        if let Some(original) = &original_layout {
                            if phase == "undo" {
                                assert_eq!(&layout, original);
                            } else {
                                assert_eq!(layout.pages[0], original.pages[0]);
                                if wire == Wire::RemoveMiddle {
                                    let mut last = original.pages[2].clone();
                                    last.index = 1;
                                    assert_eq!(layout.pages[1], last);
                                }
                            }
                        }
                    }
                } else {
                    assert_eq!(stamp(), active);
                }
                let end = stamp();
                menu(owner, MenuCommand::Undo);
                assert_eq!(stamp(), end);
                assert_eq!(std::fs::read(path).unwrap(), original);
                println!("{ext}/{case}: verified");
            }
        }
        FIXTURE.take();
}
