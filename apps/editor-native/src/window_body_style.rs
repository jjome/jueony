use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::{HWND, POINT, WindowState};

impl WindowState {
    pub(super) fn choose_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_style_selection();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "스타일을 바꿀 한 문단의 본문 범위를 확인하세요.");
        };
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return self.set_notice(hwnd, "스타일 메뉴 위치를 확인할 수 없습니다.");
        }
        self.file_prompt.set(true);
        let choice = captured.choose(hwnd, point.x, point.y);
        self.file_prompt.set(false);
        match choice {
            Ok(Some(id)) => self.run_edit_key(hwnd, |preview| {
                if preview.apply_body_style_selection(captured, id).is_err() {
                    preview.show_notice("현재 선택 문단에 스타일을 적용할 수 없습니다.");
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "스타일 메뉴를 열 수 없습니다."),
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use jueony_editor_native::{BodyUnderline, DocumentFormat, Paragraph, ParagraphAlignment, ReplaceText, TextPosition, TextRange};
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT},
        WindowsAndMessaging::{GetWindowLongPtrW, GWLP_USERDATA, SW_SHOWNOACTIVATE, ShowWindow},
    };

    use crate::window::{
        HWND, MenuCommand, Window, WindowState, on_test_desktop,
        window_body_font::tests::{operate_popup, operate_popup_with, send_command},
        window_tabs_test::shortcut,
    };
    use crate::selection::Direction;

    fn move_selection(hwnd: HWND) {
        let owner = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() };
        if let Some(owner) = owner {
            owner.preview.borrow_mut().move_horizontal(Direction::Right, true);
        }
    }

    #[test]
    fn body_style_menu_applies_and_cancels_through_win32() {
        on_test_desktop("BodyStyleMenu", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            assert_eq!(MenuCommand::MergeBodySection as u16, 1508);
            assert_eq!(MenuCommand::ParagraphStyle as u16, 1509);

            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
            }).unwrap();
            let aligned = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Center).unwrap();
            let original = editor.set_body_underline(aligned, TextRange { paragraph, bytes: 6..10 }, true).unwrap();
            let original_id = editor.paragraph_style(original, paragraph).unwrap();
            let input = scratch.path().join("source.hwp");
            let bytes = editor.encode_document(original, DocumentFormat::Hwp).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            send_command(hwnd, MenuCommand::ParagraphStyle);
            assert_eq!(revision(), before);
            assert!(state.preview.borrow().notice().unwrap().contains("본문 범위"));

            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            let capture = state.preview.borrow().capture_body_style_selection().unwrap();
            assert_eq!(capture.current, original_id);
            let (index, (chosen, _)) = capture.declarations.iter().enumerate()
                .find(|(_, (id, name))| *id != original_id && name == "본문").unwrap();
            assert!(index < 9);
            let chosen = *chosen;

            let verify_files = |editor: &mut jueony_editor_native::Jueony, label: &str, expected| {
                let mut glyph_widths = Vec::new();
                for extension in ["hwp", "hwpx"] {
                    let output = scratch.path().join(format!("{label}.{extension}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let reopened = editor.open_file(output).unwrap();
                    assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
                    assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(expected));
                    assert_eq!(editor.paragraph_alignment(reopened, paragraph), Ok(ParagraphAlignment::Center));
                    assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
                    assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
                    assert_eq!(editor.body_underline_at(reopened, at(10)), Ok(BodyUnderline::Off));
                    let layout = editor.page_layout(reopened, 0..1).unwrap();
                    let glyph = layout.pages[0].text.iter()
                        .find(|run| run.text == "📝" && run.underline == BodyUnderline::Single).unwrap();
                    glyph_widths.push(glyph.bounds.width);
                }
                glyph_widths
            };
            operate_popup(hwnd, MenuCommand::ParagraphStyle, None);
            assert_eq!(revision(), before);
            assert_eq!(selection(), selected);
            let original_widths = verify_files(&mut editor, "before", original_id);
            let key = Some(b'1' + index as u8);
            operate_popup_with(hwnd, MenuCommand::ParagraphStyle, key, Some(move_selection));
            assert_eq!(revision(), before);
            assert_ne!(selection(), selected);
            assert!(state.preview.borrow().notice().unwrap().contains("스타일을 적용할 수 없습니다"));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            assert_eq!(selection(), selected);
            operate_popup(hwnd, MenuCommand::ParagraphStyle, key);
            assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            assert_eq!(state.preview.borrow().capture_body_style_selection().unwrap().current, chosen);
            let styled_widths = verify_files(&mut editor, "styled", chosen);
            for (&before, &styled) in original_widths.iter().zip(&styled_widths) {
                assert!(before > 0.0 && (before - styled).abs() < 0.1);
            }
            send_command(hwnd, MenuCommand::Undo);
            verify_files(&mut editor, "undone", original_id);
            send_command(hwnd, MenuCommand::Redo);
            verify_files(&mut editor, "redone", chosen);
            let fresh = scratch.path().join("reopened.hwpx");
            std::fs::copy(scratch.path().join("redone.hwpx"), &fresh).unwrap();
            state.open_document_path(hwnd, fresh);
            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let reopened = state.preview.borrow();
            assert_eq!(reopened.capture_body_style_selection().unwrap().current, chosen);
            let glyph = reopened.page().unwrap().text.iter()
                .find(|run| run.text == "📝" && run.underline == BodyUnderline::Single).unwrap();
            assert!((glyph.bounds.width - styled_widths[1]).abs() < 0.1);
            assert!(std::fs::read(input).unwrap() == bytes);
        });
    }
}
