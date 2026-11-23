use jueony_editor_native::{
    BodyUnderline, DocumentFormat, Paragraph, ParagraphAlignment, ReplaceText, TextPosition, TextRange,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT},
        WindowsAndMessaging::{SW_SHOWNOACTIVATE, SendMessageW, ShowWindow, WM_COMMAND},
    },
};

use super::{MenuCommand, Window, on_test_desktop, window_tabs_test::shortcut};

fn send_command(hwnd: HWND, command: MenuCommand) {
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
}

#[test]
fn first_line_indent_moves_the_visible_line_and_roundtrips_mixed_format() {
    on_test_desktop("FirstLineIndent", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        assert_eq!(MenuCommand::ParagraphFirstLineIndent as u16, 1510);

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let at = |byte| TextPosition { paragraph, byte };
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
        }).unwrap();
        let aligned = editor.set_paragraph_alignment(text, paragraph, ParagraphAlignment::Left).unwrap();
        let source = editor.set_body_underline(aligned, TextRange { paragraph, bytes: 6..10 }, true).unwrap();
        let mut original = editor.paragraph_geometry(source, paragraph).unwrap();
        original.indent = 0;
        original.margin_left = 1200;
        original.spacing_after = 800;
        let source = editor.set_paragraph_geometry(source, paragraph, original).unwrap();
        let mut expected = original;
        expected.indent = 2000;
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("source.{extension}"));
            let input_bytes = editor.encode_document(source, format).unwrap();
            std::fs::write(&input, &input_bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let x = || state.preview.borrow().active_caret_at(0).unwrap().x;
            let line_x = || state.preview.borrow().page().unwrap().text.first().unwrap().bounds.x;
            let original_x = x();
            let original_line_x = line_x();
            let before = version();
            send_command(hwnd, MenuCommand::ParagraphFirstLineIndent);
            assert_eq!(version().revision, before.revision + 1);
            assert_eq!(selection(), selected);
            let indented_x = x();
            assert!((indented_x - original_x - 40.0 / 3.0).abs() < 1.0, "{original_x} -> {indented_x}");
            assert!((line_x() - original_line_x - 40.0 / 3.0).abs() < 1.0);
            let changed = version();
            send_command(hwnd, MenuCommand::ParagraphFirstLineIndent);
            assert_eq!(version(), changed);
            assert_eq!(selection(), selected);

            let output = scratch.path().join(format!("indented.{extension}"));
            send_command(hwnd, MenuCommand::Undo);
            assert!((x() - original_x).abs() < 1.0);
            send_command(hwnd, MenuCommand::Redo);
            assert!((x() - indented_x).abs() < 1.0);
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
            assert_eq!(editor.paragraph_geometry(reopened, paragraph), Ok(expected));
            assert_eq!(editor.paragraph_alignment(reopened, paragraph), Ok(ParagraphAlignment::Left));
            assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
            assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
            assert_eq!(editor.body_underline_at(reopened, at(10)), Ok(BodyUnderline::Off));
            assert!(std::fs::read(input).unwrap() == input_bytes);
        }
    });
}
