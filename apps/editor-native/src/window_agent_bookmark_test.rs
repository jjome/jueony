use super::*;
use crate::agent_review::{AddBookmarkCall, AgentEditError, BookmarkTarget};
use crate::selection::Direction::{Left, Right};
use jueony_editor_native::TextPosition;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_body_weight_test.rs"]
mod body_weight_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_body_paragraph_format_test.rs"]
mod body_paragraph_format_test;
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_nr11_window_test.rs"]
mod nr11_agent_window_test;
#[path = "window_agent_bookmark_rename_test.rs"]
mod rename_test;
#[path = "window_agent_subdivision_test.rs"]
mod subdivision_test;
#[path = "window_agent_bookmark_delete_test.rs"]
mod delete_test;

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const AT: TextPosition = TextPosition { paragraph: BODY, byte: 3 };
const NAME: &str = "합성 책갈피";
const BODY_TEXT: &str = "가나다";

thread_local! {
    static OBSERVED: RefCell<Option<[String; 3]>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive_bookmark_dialog(owner: HWND, message: u32, timer: usize, time: u32) {
    if let Some(dialog) = owned_popup(owner) {
        let mut title = [0u16; 128];
        let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
        OBSERVED.set(Some([
            String::from_utf16_lossy(&title[..length]),
            read_comparison(dialog, 108),
            read_comparison(dialog, 109),
        ]));
    }
    unsafe { drive_tool_review(owner, message, timer, time); }
}

fn read_comparison(dialog: HWND, control: i32) -> String {
    let mut units = [0u16; 512];
    let length = unsafe { GetDlgItemTextW(dialog, control, &mut units) } as usize;
    String::from_utf16_lossy(&units[..length])
}

fn proposal(slot: usize) -> AddBookmarkCall {
    AddBookmarkCall { slot, name: NAME.into() }
}

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_bookmark_wire_test.rs"]
mod wire_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_bookmark_menu_test.rs"]
mod menu_test;

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_agent_point_bookmark_approval() {
    on_test_desktop("AgentPointBookmark", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        let mut source = jueony_editor_native::open();
        let blank = source.create_document().unwrap();
        let body = source.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: BODY_TEXT,
        }).unwrap();
        assert!(matches!(BookmarkTarget::capture(&source, body, TextPosition { paragraph: BODY, byte: 1 }),
            Err(AgentEditError::InvalidRange)));
        assert!(BookmarkTarget::capture(&source, body, TextPosition {
            paragraph: Paragraph { section: 0, index: 1 }, byte: 0,
        }).is_err());
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = source.encode_document(body, format).unwrap();
            let mut special = jueony_editor_native::open();
            let reopened = special.open_document(&original).unwrap();
            let existing = special.add_body_bookmark(reopened, AT, NAME).unwrap();
            let duplicate = special.encode_document(existing.version, format).unwrap();
            let reopened = special.open_document(&original).unwrap();
            let split = special.split_paragraph(reopened, TextPosition { paragraph: BODY, byte: BODY_TEXT.len() }).unwrap();
            let table = special.insert_table(split.version, TextPosition {
                paragraph: Paragraph { section: 0, index: 1 }, byte: 0,
            }, 2, 2).unwrap();
            let protected = special.encode_document(table, format).unwrap();
            for scenario in ["range", "slot", "multiple", "duplicate", "unconfirmed", "cancel", "caret", "revision", "tab", "protected", "apply"] {
                let bytes = match scenario { "duplicate" => &duplicate, "protected" => &protected, _ => &original };
                let path = scratch.path().join(format!("{scenario}.{ext}"));
                std::fs::write(&path, bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(path.clone())));
                let version = {
                    let mut preview = state.preview.borrow_mut();
                    preview.move_horizontal(Right, scenario == "range");
                    preview.text_snapshot().unwrap().version
                };
                let target = state.preview.borrow().capture_agent_bookmark();
                if scenario == "range" {
                    assert!(matches!(target, Err(AgentEditError::InvalidRange)));
                    continue;
                }
                if scenario == "unconfirmed" {
                    let (id, _) = state.model_session.prepare_bookmark_review(
                        &state.preview.borrow(), target.unwrap(), vec![proposal(0)],
                    ).unwrap();
                    unsafe { SendMessageW(owner, AGENT_APPLY_MESSAGE, Some(WPARAM(id)), None); }
                    assert!(state.model_session.is_review(id));
                    assert!(state.preview.borrow().is_current_version(version));
                    state.cancel_agent_review();
                    assert_eq!(std::fs::read(&path).unwrap(), *bytes);
                    continue;
                }
                let calls = match scenario {
                    "slot" => vec![proposal(1)],
                    "multiple" => vec![proposal(0), AddBookmarkCall { slot: 0, name: "둘째 이름".into() }],
                    _ => vec![proposal(0)],
                };
                let visible = !matches!(scenario, "slot" | "multiple" | "duplicate");
                REVIEW_ACTION.set(Some((scenario != "cancel" && visible, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) };
                assert_ne!(timer, 0);
                state.review_agent_bookmark(owner, target.unwrap(), calls);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert_eq!(REVIEW_ACTION.take().is_none(), visible, "{ext}/{scenario}");
                if visible {
                    let [title, before, after] = OBSERVED.take().unwrap();
                    assert_eq!(title, "AI 본문 변경 확인");
                    assert_eq!(before, "본문 · 구역 1 · 문단 1 · UTF-8 위치 3");
                    assert_eq!(after, format!("{before}\r\n점 책갈피 추가: {NAME}"));
                }
                assert!(state.preview.borrow().is_current_version(version));
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, visible && scenario != "cancel");
                match scenario {
                    "caret" => state.preview.borrow_mut().move_horizontal(Left, false),
                    "revision" => {
                        unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
                    }
                    "tab" => {
                        let other = scratch.path().join(format!("other.{ext}"));
                        std::fs::write(&other, &original).unwrap();
                        assert!(state.create_document_tab(owner, Some(other)));
                    }
                    _ => {}
                }
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                }
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(&path).unwrap(), *bytes);
                if scenario == "apply" {
                    assert_eq!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                    let (_, bookmark) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
                    assert_eq!((bookmark.name.as_str(), bookmark.position), (NAME, AT));
                    menu(owner, MenuCommand::Save);
                    let mut saved = jueony_editor_native::open();
                    let saved_version = saved.open_file(path.clone()).unwrap();
                    assert_eq!(saved.paragraph(saved_version, BODY).unwrap(), BODY_TEXT);
                    assert_eq!(saved.body_bookmarks(saved_version).unwrap(), [bookmark]);
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().body_bookmark_at_caret().unwrap().is_none());
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, BODY_TEXT);
                    menu(owner, MenuCommand::Save);
                    let undone = saved.open_document(&std::fs::read(&path).unwrap()).unwrap();
                    assert!(saved.body_bookmarks(undone).unwrap().is_empty());
                    assert_eq!(saved.paragraph(undone, BODY).unwrap(), BODY_TEXT);
                    let undone_view = state.preview.borrow().text_snapshot().unwrap().version;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(undone_view));
                } else {
                    assert_ne!(state.preview.borrow().notice(), Some("AI 제안을 본문에 적용했습니다."));
                    let expected = match scenario {
                        "caret" => Some(AgentEditError::OutsideScope),
                        "revision" => Some(AgentEditError::StaleRevision),
                        "tab" => Some(AgentEditError::StaleDocument),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        assert_eq!(state.preview.borrow().notice(), Some(expected.to_string().as_str()));
                    }
                    if scenario == "revision" {
                        assert!(state.preview.borrow().text_snapshot().unwrap().text.contains('X'));
                        menu(owner, MenuCommand::Undo);
                    } else if scenario == "tab" {
                        assert!(!state.preview.borrow().has_unsaved_changes());
                        state.cycle_document_tab(owner, true);
                    } else {
                        assert!(state.preview.borrow().is_current_version(version));
                    }
                    assert!(!state.preview.borrow().has_unsaved_changes() || scenario == "revision");
                }
                println!("{ext}/{scenario}: verified");
            }
        }
        FIXTURE.take();
    });
}

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_line_numbers_winhttp_test.rs"]
mod line_numbers_winhttp_test;
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_next_style_winhttp_test.rs"]
mod next_style_winhttp_test;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_apply_style_winhttp_test.rs"]
mod apply_style_winhttp_test;

// N011 and N013 Agent menus through their window path.
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_style_transfer_test.rs"]
mod style_transfer_agent_test;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_basic_list_winhttp_test.rs"]
mod basic_list_winhttp_test;
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_body_insert_winhttp_test.rs"]
mod window_agent_body_insert_winhttp_test;
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_blank_table_test.rs"]
mod blank_table_test;
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_style_create_winhttp_test.rs"]
mod style_create_winhttp_test;

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_page_hide_winhttp_test.rs"]
mod page_hide_winhttp_test;

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_section_tabs_winhttp_test.rs"]
mod section_tabs_winhttp_test;

// NR-17 G068·G069: the section tab command through the window, one isolated process per test.
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_nr17_section_tabs_test.rs"]
mod nr17_section_tabs_window_test;

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_section_layout_winhttp_test.rs"]
mod section_layout_winhttp_test;

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_month_fill_winhttp_test.rs"]
mod month_fill_winhttp_test;

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_stored_sum_winhttp_test.rs"]
mod stored_sum_winhttp_test;

#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
#[path = "window_agent_formula_fill_winhttp_test.rs"]
mod formula_fill_winhttp_test;
