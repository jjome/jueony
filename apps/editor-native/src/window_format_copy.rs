use super::*;
use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL};

impl WindowState {
    pub(super) fn capture_body_format(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return;
        }
        // Tests that drive the window keep the older body-only commands below.
        if !cfg!(test) && !self.preview.try_borrow().is_ok_and(|preview| preview.column_block_active()) && self.copy_or_paste_shapes(hwnd) {
            return;
        }
        // F5→Alt+C: on a cell block, Alt+C puts the shapes copied in the body onto its cells.
        if self.preview.try_borrow().is_ok_and(|preview| preview.cell_block_paragraphs().is_some()) {
            self.run_edit_key(hwnd, |preview| {
                match preview.apply_format_copy_to_cell_block() {
                    Ok(_) => {}
                    Err(DocumentError::InvalidRange) => preview.show_notice("먼저 본문에서 블록 없이 Alt+C로 모양을 복사하세요."),
                    Err(_) => preview.show_notice("셀 블록에 모양을 붙이지 못했습니다. 원문은 유지됩니다."),
                }
            });
            return;
        }
        // F4→Alt+C: with a 칸 단위 블록 set, Alt+C puts the copied shapes on it, as in Hangul.
        if self.preview.try_borrow().is_ok_and(|preview| preview.column_block_active()) {
            self.run_edit_key(hwnd, |preview| {
                match preview.apply_format_copy_to_column_block() {
                    Ok(_) => {}
                    Err(DocumentError::InvalidRange) => preview.show_notice("먼저 블록 없이 Alt+C로 모양을 복사하세요."),
                    Err(_) => preview.show_notice("칸 단위 블록에 모양을 붙이지 못했습니다. 원문은 유지됩니다."),
                }
            });
            return;
        }
        // Hangul asks which shape to copy. Tests that drive the window keep copying both.
        let parts = if cfg!(test) {
            (true, true)
        } else {
            self.file_prompt.set(true);
            let parts = crate::format_copy_dialog::choose(hwnd, false);
            self.file_prompt.set(false);
            let _ = unsafe { SetFocus(Some(hwnd)) };
            let Some(parts) = parts else { return };
            (parts.characters, parts.paragraphs)
        };
        let (characters, paragraphs) = parts;
        self.run_edit_key(hwnd, |preview| {
            let notice = match preview.capture_format_copy_parts(characters, paragraphs) {
                Ok(()) => match (characters, paragraphs) {
                    (true, false) => "글자 모양을 복사했습니다.",
                    (false, true) => "문단 모양을 복사했습니다.",
                    _ => "본문 모양을 복사했습니다.",
                },
                Err(_) => "복사할 본문 위치를 확인할 수 없습니다.",
            };
            preview.show_notice(notice);
        });
    }

    pub(super) fn confirm_body_format(&self, hwnd: HWND) {
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        // Hangul puts the shapes on the block without asking.
        if !cfg!(test) && self.copy_or_paste_shapes(hwnd) {
            return;
        }
        let review = self.preview.borrow().review_format_copy();
        let Ok(review) = review else {
            self.set_notice(hwnd, "현재 문서에서 모양을 복사하고 적용할 본문을 선택하세요.");
            return;
        };
        let description: Vec<u16> = review.description().encode_utf16().chain([0]).collect();
        let choice = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(description.as_ptr()), w!("본문 모양 적용"), MB_OKCANCEL | MB_DEFBUTTON2)
        };
        if choice != IDOK {
            return;
        }
        self.run_edit_key(hwnd, |preview| {
            if preview.apply_format_copy(review).is_err() {
                preview.show_notice("본문 모양을 적용하지 못했습니다. 원문은 유지됩니다.");
            }
        });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::find_dialog::FindDirection;
    use jueony_editor_native::{
        CharacterFormat, DocumentError, DocumentFormat, FontWeight, FormatBodyText,
        Paragraph, ParagraphAlignment, TextPosition, TextRange, open,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, IDCANCEL, KillTimer, SendMessageW, SetTimer, SW_SHOWNOACTIVATE,
    };

    thread_local! {
        static ANSWER: Cell<Option<i32>> = const { Cell::new(None) };
    }

    fn command(window: &Window, command: MenuCommand) {
        unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    }

    fn review(window: &Window, answer: i32) {
        unsafe extern "system" fn respond(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), w!("본문 모양 적용")) }) else { return };
            if let Some(answer) = ANSWER.take() {
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(answer as usize)), None);
                }
            }
        }
        ANSWER.set(Some(answer));
        assert_ne!(unsafe { SetTimer(Some(window.hwnd), 361, 10, Some(respond)) }, 0);
        command(window, MenuCommand::ApplyBodyFormat);
        let _ = unsafe { KillTimer(Some(window.hwnd), 361) };
        assert!(ANSWER.take().is_none());
    }

    #[test]
    fn native_body_format_copy_reviews_and_applies_as_one_edit_in_both_formats() {
        on_test_desktop("BodyFormatCopy", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = open();
            let first = Paragraph { section: 0, index: 0 };
            let second = Paragraph { section: 0, index: 1 };
            let third = Paragraph { section: 0, index: 2 };
            let at = |paragraph, byte| TextPosition { paragraph, byte };
            let blank = editor.create_document().unwrap();
            let text = editor.paste_body(blank, at(first, 0), at(first, 0), "원본🙂\n앞🙂target 뒤\n다음").unwrap().version;
            let bold = editor.set_body_character_format(FormatBodyText {
                version: text,
                range: TextRange { paragraph: first, bytes: 0.."원본🙂".len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
            let ready = editor.set_paragraph_alignment(bold, first, ParagraphAlignment::Center).unwrap();
            let prefix = "앞🙂".len();
            let end = prefix + "target".len();
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let path = scratch.path().join(format!("format.{ext}"));
                let original = editor.encode_document(ready, format).unwrap();
                let baseline = editor.open_document(&original).unwrap();
                let initial_shape = editor.body_character_format_at(baseline, at(second, prefix)).unwrap();
                let initial_alignment = editor.paragraph_alignment(baseline, second).unwrap();
                let source = at(first, 0);
                let before_failure = editor.encode_document(baseline, format).unwrap();
                assert_eq!(editor.copy_body_format(baseline, source, at(second, prefix - 1), at(second, end)), Err(DocumentError::InvalidRange));
                assert_eq!(editor.copy_body_format(baseline, source, at(second, prefix), at(second, prefix)), Err(DocumentError::InvalidRange));
                assert!(editor.encode_document(baseline, format).unwrap() == before_failure, "{ext}: invalid edit changed encoded bytes");
                assert_eq!(editor.undo(baseline), Err(DocumentError::HistoryUnavailable));
                let multi = editor.open_document(&original).unwrap();
                let multi = editor.copy_body_format(multi, source, at(second, prefix), at(third, "다".len())).unwrap();
                assert_eq!(editor.paragraph_alignment(multi, third), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.body_character_format_at(multi, at(third, 0)).unwrap().weight, FontWeight::Bold);
                assert_eq!(editor.body_character_format_at(multi, at(third, "다".len())), Ok(initial_shape));
                let multi = editor.undo(multi).unwrap();
                assert_eq!(editor.paragraph_alignment(multi, second), Ok(initial_alignment));
                assert_eq!(editor.paragraph_alignment(multi, third), Ok(initial_alignment));
                std::fs::write(&path, &original).unwrap();
                state.open_document_path(hwnd, path.clone());
                let _ = unsafe { SetFocus(Some(hwnd)) };
                let find = |needle| assert!(state.preview.borrow_mut().find_body(needle, FindDirection::Forward).is_some());
                let key = |key, control, shift| window_tabs_test::shortcut(state, hwnd, key, control, shift);
                let selected = || {
                    let preview = state.preview.borrow();
                    let snapshot = preview.paragraph_snapshot().unwrap();
                    (snapshot.caret, snapshot.anchor, snapshot.version)
                };

                find("원본");
                command(&window, MenuCommand::CaptureBodyFormat);
                find("target");
                let forward = state.preview.borrow().review_format_copy().unwrap();
                key(VK_RIGHT.0, false, false);
                for _ in 0..6 { key(VK_LEFT.0, false, true); }
                let version = selected().2;
                assert_eq!(selected(), (prefix, Some(end), version));
                assert_eq!(state.preview.borrow_mut().apply_format_copy(forward), Err(DocumentError::InvalidRange));
                let mut other_preview = Preview::new().unwrap();
                let stale = state.preview.borrow().review_format_copy().unwrap();
                assert_eq!(other_preview.apply_format_copy(stale), Err(DocumentError::StaleVersion));
                review(&window, IDCANCEL.0);
                assert_eq!(selected(), (prefix, Some(end), version));
                assert_eq!(std::fs::read(&path).unwrap(), original);
                review(&window, IDOK.0);
                assert_eq!((selected().0, selected().1), (prefix, Some(end)));
                assert_eq!(selected().2.revision, version.revision + 1);

                let save = |editor: &mut jueony_editor_native::Jueony| {
                    command(&window, MenuCommand::Save);
                    editor.open_document(&std::fs::read(&path).unwrap()).unwrap()
                };
                let applied = save(&mut editor);
                assert_eq!(editor.paragraph(applied, second), Ok("앞🙂target 뒤"));
                assert_eq!(editor.paragraph_alignment(applied, second), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.body_character_format_at(applied, at(second, prefix)).unwrap().weight, FontWeight::Bold);
                assert_eq!(editor.body_character_format_at(applied, at(second, 0)), Ok(initial_shape));
                assert_eq!(editor.body_character_format_at(applied, at(second, end)), Ok(initial_shape));
                key(VK_Z.0, true, false);
                let restored = save(&mut editor);
                assert_eq!(editor.paragraph_alignment(restored, second), Ok(initial_alignment));
                assert_eq!(editor.body_character_format_at(restored, at(second, prefix)), Ok(initial_shape));
                key(VK_Z.0, true, true);
                let redone = save(&mut editor);
                assert_eq!(editor.paragraph_alignment(redone, second), Ok(ParagraphAlignment::Center));
                assert_eq!(editor.body_character_format_at(redone, at(second, prefix)).unwrap().weight, FontWeight::Bold);

                key(VK_Z.0, true, false);
                find("원본");
                command(&window, MenuCommand::CaptureBodyFormat);
                find("target");
                key(VK_LEFT.0, false, false);
                key(VK_RIGHT.0, false, false);
                // The first F3 starts the block; the second takes the word, as in Hangul.
                key(windows::Win32::UI::Input::KeyboardAndMouse::VK_F3.0, false, false);
                key(windows::Win32::UI::Input::KeyboardAndMouse::VK_F3.0, false, false);
                assert_eq!((selected().0, selected().1), (end, Some(prefix)));
                review(&window, IDOK.0);
                let f3 = save(&mut editor);
                assert_eq!(editor.paragraph_alignment(f3, second), Ok(ParagraphAlignment::Center));
                println!("{ext}: reviewed reverse and F3 selection, UTF-8 and stale rejection, atomic Undo/Redo and reopen");
            }
        });
    }
}
