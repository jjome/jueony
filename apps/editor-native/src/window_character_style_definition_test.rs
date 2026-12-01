//! N012 real-window checks for the character style definition menu.

use std::{cell::RefCell, collections::VecDeque, path::PathBuf};

use jueony_editor_native::{
    CharacterStyleOwnership, DocumentFormat, FontSlant, FontWeight, Paragraph, TextPosition, TextRange,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{SetActiveWindow, SetFocus, VK_RETURN, VK_UP},
        WindowsAndMessaging::{
            FindWindowExW, GWLP_USERDATA, GetWindowLongPtrW, GetWindowTextW, IDNO, IDOK, IDYES, KillTimer,
            PostMessageW, SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW, SetTimer, ShowWindow, WM_COMMAND,
            WM_KEYDOWN,
        },
    },
};
use windows::core::{PCWSTR, w};

use super::{CONFIRM_TITLE, DEDICATE_TITLE, PICK_LIMIT, SIZE_TITLE};
use crate::window::{
    HWND, MenuCommand, POINT, Window, WindowState, on_test_desktop, window_body_font::tests::send_command,
};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const THIRD: Paragraph = Paragraph { section: 0, index: 2 };

#[derive(Clone, Copy)]
enum Step {
    /// A popup list, counted from its last row (1 is the last row).
    Popup(u8),
    /// A yes/no question with this title.
    Question(&'static str, bool),
    /// A single-line input with this title and value.
    Line(&'static str, &'static str),
}

thread_local! {
    static SCRIPT: RefCell<VecDeque<Step>> = const { RefCell::new(VecDeque::new()) };
    static SHOWN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SWAP: RefCell<Option<(PathBuf, Vec<u8>)>> = const { RefCell::new(None) };
}

fn dialog(title: &str) -> Option<HWND> {
    let title: Vec<_> = title.encode_utf16().chain([0]).collect();
    unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }.ok()
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(step) = SCRIPT.with(|script| script.borrow().front().copied()) else { return };
    let done = || { SCRIPT.with(|script| script.borrow_mut().pop_front()); };
    match step {
        Step::Popup(rows_from_end) => {
            done();
            unsafe {
                for key in std::iter::repeat_n(VK_UP, usize::from(rows_from_end)).chain([VK_RETURN]) {
                    let _ = PostMessageW(Some(owner), WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(1));
                }
            }
        }
        Step::Question(title, accept) => {
            let Some(question) = dialog(title) else { return };
            done();
            if let Ok(field) = unsafe { FindWindowExW(Some(question), None, w!("Static"), PCWSTR::null()) } {
                let mut units = [0u16; 2048];
                let count = unsafe { GetWindowTextW(field, &mut units) }.max(0) as usize;
                SHOWN.with(|shown| shown.borrow_mut().push(String::from_utf16_lossy(&units[..count])));
            }
            if let Some((path, bytes)) = SWAP.take() {
                std::fs::write(path, bytes).expect("replace the opened document during the question");
            }
            let button = if accept { IDYES } else { IDNO };
            unsafe { SendMessageW(question, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
        }
        Step::Line(title, value) => {
            let Some(input) = dialog(title) else { return };
            done();
            let value: Vec<_> = value.encode_utf16().chain([0]).collect();
            unsafe {
                let _ = SetDlgItemTextW(input, 610, PCWSTR(value.as_ptr()));
                SendMessageW(input, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
            }
        }
    }
}

fn run(hwnd: HWND, steps: &[Step]) -> Vec<String> {
    SCRIPT.with(|script| *script.borrow_mut() = steps.iter().copied().collect());
    SHOWN.take();
    assert_ne!(unsafe { SetTimer(Some(hwnd), 879, 100, Some(drive)) }, 0);
    send_command(hwnd, MenuCommand::CharacterStyleDefinition);
    let _ = unsafe { KillTimer(Some(hwnd), 879) };
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
    let unanswered = SCRIPT.with(|script| script.take()).len();
    assert_eq!(unanswered, 0, "unanswered steps; notice: {:?}", state.preview.borrow().notice());
    SHOWN.take()
}

#[test]
fn n012_character_style_definition_menu_edits_owned_and_separates_shared_styles() {
    on_test_desktop("N012DefinitionMenu", |_| {
        crate::window::window_body_style::set_test_style_menu_position(POINT { x: 64, y: 64 });
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();

        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let start = TextPosition { paragraph: FIRST, byte: 0 };
        let body = editor.paste_body(blank, start, start, "공유🙂원문\n소유🙂글자\n소유🙂직접").unwrap().version;
        // The plain creation reuses the record the default paragraph style declares.
        let (body, shared) = editor.create_body_character_style(
            body, TextRange { paragraph: FIRST, bytes: 0..6 }, "N012 공유",
        ).unwrap();
        let (body, owned) = editor.create_owned_body_character_style(
            body, TextRange { paragraph: SECOND, bytes: 0..6 }, "N012 소유", true,
        ).unwrap();
        assert!(matches!(editor.character_style_link(body, shared).unwrap().ownership,
            CharacterStyleOwnership::SharedWithStyles(_)));
        let link = editor.character_style_link(body, owned).unwrap();
        assert_eq!(link.ownership, CharacterStyleOwnership::Owned);
        assert_eq!(link.linked.iter().map(|range| range.text.as_str()).collect::<Vec<_>>(), ["소유"]);

        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let notice = || state.preview.borrow().notice().map(str::to_owned).unwrap_or_default();
        let at = |paragraph, byte| TextPosition { paragraph, byte };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(body, format).unwrap();
            let input = scratch.path().join(format!("definition.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            let opened = version();
            let saved = |label: &str| {
                let path = scratch.path().join(format!("{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let version = reader.open_file(path).unwrap();
                assert_eq!(reader.paragraph(version, SECOND), Ok("소유🙂글자"), "{label}");
                (reader, version)
            };

            // Owned: declining changes nothing; approving makes the linked text bold only.
            let shown = run(hwnd, &[Step::Popup(1), Step::Popup(10), Step::Question(CONFIRM_TITLE, false)]);
            assert_eq!(version(), opened, "{ext}: declined");
            let question = shown.join("\n");
            for expected in [format!("[{owned}] N012 소유"), "바꿀 정의: 굵게".into(), "연결된 글자: 1곳".into(), "\"소유\"".into()] {
                assert!(question.contains(&expected), "{ext}: missing {expected} in {question}");
            }
            run(hwnd, &[Step::Popup(1), Step::Popup(10), Step::Question(CONFIRM_TITLE, true)]);
            assert_eq!(version().revision, opened.revision + 1, "{ext}: {}", notice());
            assert!(notice().contains("연결된 글자 1곳"), "{ext}: {}", notice());
            let (reader, copy) = saved("owned-bold");
            let weight = |paragraph, byte| reader.body_character_format_at(copy, at(paragraph, byte)).unwrap().weight;
            assert_eq!(weight(SECOND, 0), FontWeight::Bold, "{ext}: linked text");
            assert_eq!(weight(SECOND, 10), FontWeight::Regular, "{ext}: outside the linked range");
            assert_eq!(weight(THIRD, 0), FontWeight::Regular, "{ext}: direct formatting with the same look");
            assert_eq!(weight(FIRST, 0), FontWeight::Regular, "{ext}: another style");
            send_command(hwnd, MenuCommand::Undo);
            let (reader, copy) = saved("owned-undo");
            assert_eq!(reader.body_character_format_at(copy, at(SECOND, 0)).unwrap().weight, FontWeight::Regular);
            send_command(hwnd, MenuCommand::Redo);

            // A size typed in points reaches the same linked text.
            run(hwnd, &[Step::Popup(1), Step::Popup(2), Step::Line(SIZE_TITLE, "12.5"), Step::Question(CONFIRM_TITLE, true)]);
            let (reader, copy) = saved("owned-size");
            assert_eq!(reader.body_font_size_at(copy, at(SECOND, 0)), Ok(1250), "{ext}: {}", notice());
            assert_ne!(reader.body_font_size_at(copy, at(THIRD, 0)), Ok(1250), "{ext}");

            // Shared: separating needs its own approval and its own undo step.
            let before = version();
            run(hwnd, &[Step::Popup(2), Step::Question(DEDICATE_TITLE, false)]);
            assert_eq!(version(), before, "{ext}: declined separation");
            // The last row of the pick list keeps the existing text on the shared record.
            let shown = run(hwnd, &[
                Step::Popup(2), Step::Question(DEDICATE_TITLE, true), Step::Popup(1),
                Step::Popup(8), Step::Question(CONFIRM_TITLE, true),
            ]);
            assert!(shown[0].contains(&format!("[{shared}] N012 공유")) && shown[0].contains("다른 스타일도 선언"),
                "{ext}: {}", shown[0]);
            assert!(shown[1].contains("연결된 글자: 0곳"), "{ext}: {}", shown[1]);
            assert_eq!(version().revision, before.revision + 2, "{ext}: {}", notice());
            let (_, link) = state.preview.borrow().character_style_link(shared).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned, "{ext}");
            let (reader, copy) = saved("shared-italic");
            assert_eq!(reader.body_character_format_at(copy, at(FIRST, 0)).unwrap().slant, FontSlant::Upright,
                "{ext}: text already on the shared record keeps its look");
            send_command(hwnd, MenuCommand::Undo);
            send_command(hwnd, MenuCommand::Undo);
            let (_, link) = state.preview.borrow().character_style_link(shared).unwrap();
            assert!(matches!(link.ownership, CharacterStyleOwnership::SharedWithStyles(_)), "{ext}: two undo steps");

            // A picked range moves with the separation in the same undo step; the
            // rest of the shared record keeps its look.
            let before = version();
            let rows = link.linked.len().min(PICK_LIMIT);
            let first = link.linked[..rows].iter()
                .position(|range| range.anchor == FIRST && range.text.starts_with("공유"))
                .unwrap_or_else(|| panic!("{ext}: {:?}", link.linked));
            let from_end = rows - first + usize::from(link.linked.len() > rows) + 2;
            let shown = run(hwnd, &[
                Step::Popup(2), Step::Question(DEDICATE_TITLE, true), Step::Popup(u8::try_from(from_end).unwrap()),
                Step::Popup(2), Step::Popup(8), Step::Question(CONFIRM_TITLE, true),
            ]);
            assert!(shown[0].contains("옮길 글자를 고르면"), "{ext}: {}", shown[0]);
            assert!(shown[1].contains("연결된 글자: 1곳 (본문 1곳)"), "{ext}: {}", shown[1]);
            assert_eq!(version().revision, before.revision + 2, "{ext}: {}", notice());
            let (reader, copy) = saved("shared-picked");
            let slant = |paragraph, byte| reader.body_character_format_at(copy, at(paragraph, byte)).unwrap().slant;
            assert_eq!(slant(FIRST, 0), FontSlant::Italic, "{ext}: the picked range follows the style");
            assert_eq!(slant(THIRD, 0), FontSlant::Upright, "{ext}: an unpicked range keeps its look");
            send_command(hwnd, MenuCommand::Undo);
            let (_, link) = state.preview.borrow().character_style_link(shared).unwrap();
            assert_eq!(link.ownership, CharacterStyleOwnership::Owned, "{ext}: the definition edit is its own step");
            assert_eq!(link.linked.len(), 1, "{ext}: the picked range stays linked");
            send_command(hwnd, MenuCommand::Undo);
            let (_, link) = state.preview.borrow().character_style_link(shared).unwrap();
            assert!(matches!(link.ownership, CharacterStyleOwnership::SharedWithStyles(_)), "{ext}: picked separation undone");

            // The bound file replaced during the question is refused without a change.
            let unchanged = version();
            let bound = state.preview.borrow().file_path().unwrap().to_owned();
            SWAP.set(Some((bound, b"replaced during the definition question".to_vec())));
            run(hwnd, &[Step::Popup(1), Step::Popup(9), Step::Question(CONFIRM_TITLE, true)]);
            assert_eq!(version(), unchanged, "{ext}: replaced source");
            assert!(notice().contains("바뀌었습니다") || notice().contains("변경되었습니다"), "{ext}: {}", notice());
            println!("N012 {ext}: owned bold and size, declined, shared separated in two undo steps, replaced source refused");
        }
    });
}
