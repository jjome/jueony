use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::{HWND, POINT, WindowState};

impl WindowState {
    pub(super) fn create_body_style(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_style_selection();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "스타일을 가져올 한 문단의 본문 범위를 선택하세요.");
        };
        self.file_prompt.set(true);
        let name = crate::story_dialog::edit_single_line(
            hwnd, "새 문단 스타일", "현재 문단에 연결된 스타일을 복제할 이름", "",
        );
        self.file_prompt.set(false);
        match name {
            Ok(Some(name)) => self.run_edit_key(hwnd, |preview| {
                match preview.create_body_style_from_selection(captured, &name) {
                    Ok(()) => preview.show_notice("새 문단 스타일을 만들었습니다."),
                    Err(jueony_editor_native::DocumentError::InvalidRange) => {
                        preview.show_notice("스타일 이름과 기존 이름과의 중복 여부를 확인하세요.");
                    }
                    Err(_) => preview.show_notice("현재 선택에서 문단 스타일을 만들 수 없습니다."),
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "문단 스타일 이름 창을 열 수 없습니다."),
        }
    }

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
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT},
            WindowsAndMessaging::{
                GetWindowLongPtrW, GWLP_USERDATA, SW_SHOWNOACTIVATE, SendMessageW, ShowWindow,
                WM_LBUTTONDOWN, WM_LBUTTONUP,
            },
        },
    };

    use crate::window::{
        HWND, MenuCommand, Window, WindowState, dpi, on_test_desktop,
        window_body_font::tests::{choose_last_popup_entry, operate_popup, operate_popup_with, send_command},
        window_tabs_test::{answer_single_line_dialog, shortcut},
    };
    use crate::selection::Direction;

    #[test]
    fn body_style_creation_and_popup_application_have_separate_history() {
        on_test_desktop("BodyStyleCreate", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { section: 0, index: 1 };
            let at = |byte| TextPosition { paragraph: first, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞한📝끝",
            }).unwrap();
            let version = editor.split_paragraph(text, at("앞한📝끝".len())).unwrap().version;
            let version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "다른 문단",
            }).unwrap();
            let catalog = editor.paragraph_style_declarations(version).unwrap();
            let source = editor.paragraph_style(version, first).unwrap();
            let neighbor = catalog.iter().find(|(id, name)| *id != source && name == "본문").unwrap().0;
            let version = editor.set_paragraph_style(version, second, neighbor).unwrap();
            let version = editor.set_paragraph_alignment(version, second, ParagraphAlignment::Right).unwrap();
            let version = editor.set_paragraph_alignment(version, first, ParagraphAlignment::Center).unwrap();
            let version = editor.set_body_underline(version, TextRange { paragraph: first, bytes: 6..10 }, true).unwrap();
            let second_start = TextPosition { paragraph: second, byte: 0 };
            let second_fonts = editor.body_font_ids_at(version, second_start).unwrap();
            let input = scratch.path().join("source.hwp");
            std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwp).unwrap()).unwrap();
            state.open_document_path(hwnd, input);
            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            let create = |name| answer_single_line_dialog(
                &window, MenuCommand::ParagraphStyleCreate, "새 문단 스타일", name,
            );
            assert_eq!(MenuCommand::ParagraphStyleCreate as u16, 1515);
            create(None);
            assert_eq!(revision(), before);
            create(Some(" 잘못된 이름"));
            assert_eq!(revision(), before);
            assert!(state.preview.borrow().notice().unwrap().contains("중복"));
            const NAME: &str = "검증용 문단 📝";
            create(Some(NAME));
            assert_eq!(revision().revision, before.revision + 1);
            assert_eq!(selection(), selected);
            let capture = state.preview.borrow().capture_body_style_selection().unwrap();
            assert_eq!(capture.current, source);
            let created = capture.declarations.iter().find(|(_, name)| name == NAME).unwrap().0;
            let after = revision();
            create(Some(NAME));
            assert_eq!(revision(), after);
            assert_eq!(selection(), selected);

            let expected = capture.declarations;
            assert_eq!(expected.last(), Some(&(created, NAME.into())));
            assert_eq!(&expected[..expected.len() - 1], catalog.as_slice());
            let verify_files = |editor: &mut jueony_editor_native::Jueony, label: &str, styles: &[_], second_style| {
                for extension in ["hwp", "hwpx"] {
                    let output = scratch.path().join(format!("{label}.{extension}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let reopened = editor.open_file(output).unwrap();
                    assert_eq!(editor.paragraph_style_declarations(reopened).unwrap(), styles);
                    assert_eq!(editor.paragraph_style(reopened, first), Ok(source));
                    assert_eq!(editor.paragraph_style(reopened, second), Ok(second_style));
                    assert_eq!(editor.paragraph(reopened, first), Ok("앞한📝끝"));
                    assert_eq!(editor.paragraph(reopened, second), Ok("다른 문단"));
                    assert_eq!(editor.paragraph_alignment(reopened, first), Ok(ParagraphAlignment::Center));
                    assert_eq!(editor.paragraph_alignment(reopened, second), Ok(ParagraphAlignment::Right));
                    assert_eq!(editor.body_font_ids_at(reopened, second_start), Ok(second_fonts));
                    assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
                    assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
                    assert_eq!(editor.body_underline_at(reopened, at(10)), Ok(BodyUnderline::Off));
                }
            };
            verify_files(&mut editor, "created", &expected, neighbor);

            let saved = editor.open_file(scratch.path().join("created.hwp")).unwrap();
            let rect = editor.caret_rect(saved, second_start).unwrap();
            let select_second = || {
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let view = state.view.get().page(width, height, state.preview.borrow().sheet());
                let scale = f64::from(dpi(hwnd)) / 96.0;
                let x = ((f64::from(view.left) + rect.x * f64::from(view.zoom)) * scale).round() as u16;
                let y = ((f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * scale)
                    .round() as u16 + state.tab_height.get() as u16;
                let point = LPARAM(((y as isize) << 16) | x as isize);
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
                }
                shortcut(state, hwnd, VK_RIGHT.0, false, true);
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                assert_eq!((snapshot.paragraph, snapshot.caret), (second, "다".len()));
            };
            select_second();
            let target_selection = selection();
            assert_eq!(state.preview.borrow().capture_body_style_selection().unwrap().current, neighbor);
            operate_popup(hwnd, MenuCommand::ParagraphStyle, None);
            assert_eq!(selection(), target_selection);
            assert_eq!(revision(), after);
            choose_last_popup_entry(hwnd, MenuCommand::ParagraphStyle, Some(move_selection));
            assert_eq!(revision(), after);
            assert_ne!(selection(), target_selection);
            assert!(state.preview.borrow().notice().unwrap().contains("스타일을 적용할 수 없습니다"));
            select_second();
            choose_last_popup_entry(hwnd, MenuCommand::ParagraphStyle, None);
            assert_eq!(revision().revision, after.revision + 1);
            assert_eq!(selection(), target_selection);
            verify_files(&mut editor, "applied", &expected, created);
            choose_last_popup_entry(hwnd, MenuCommand::ParagraphStyle, None);
            assert_eq!(revision().revision, after.revision + 1);

            send_command(hwnd, MenuCommand::Undo);
            verify_files(&mut editor, "undid-application", &expected, neighbor);
            send_command(hwnd, MenuCommand::Undo);
            verify_files(&mut editor, "undid-creation", &catalog, neighbor);
            send_command(hwnd, MenuCommand::Redo);
            verify_files(&mut editor, "redid-creation", &expected, neighbor);
            send_command(hwnd, MenuCommand::Redo);
            verify_files(&mut editor, "redid-application", &expected, created);
        });
    }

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
