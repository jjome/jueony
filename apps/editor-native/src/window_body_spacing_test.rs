use jueony_editor_native::{
    BodyUnderline, DocumentFormat, DocumentVersion, FontWeight, Jueony, Paragraph, ReplaceText,
    TextPosition, TextRange,
};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT},
    WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow},
};

use super::{
    MenuCommand, Window, on_test_desktop, window_body_font::tests::send_command,
    window_tabs_test::shortcut,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const NEXT: Paragraph = Paragraph { section: 0, index: 1 };
const FORMATS: [(DocumentFormat, &str); 2] =
    [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

fn at(byte: usize) -> TextPosition {
    TextPosition { paragraph: BODY, byte }
}

fn mixed_document(editor: &mut Jueony) -> DocumentVersion {
    let blank = editor.create_document().unwrap();
    let body = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "앞한📝끝",
    }).unwrap();
    editor.set_body_underline(body, TextRange { paragraph: BODY, bytes: 6..10 }, true).unwrap()
}

fn select_mixed_range(window: &Window) {
    for _ in 0..3 {
        shortcut(&window.state, window.hwnd, VK_RIGHT.0, false, false);
    }
    for _ in 0..2 {
        shortcut(&window.state, window.hwnd, VK_LEFT.0, false, true);
    }
}

#[test]
fn body_spacing_moves_next_paragraph_and_roundtrips() {
    on_test_desktop("BodySpacing", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        assert_eq!(MenuCommand::ParagraphStyle as u16, 1509);
        assert_eq!(MenuCommand::ParagraphFirstLineIndent as u16, 1510);
        assert_eq!(MenuCommand::ParagraphSpacingAfter as u16, 1512);

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let mixed = mixed_document(&mut editor);
        let split = editor.split_paragraph(mixed, at("앞한📝끝".len())).unwrap();
        let source = editor.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: NEXT, bytes: 0..0 }, replacement: "다음",
        }).unwrap();
        let mut first = editor.paragraph_geometry(source, BODY).unwrap();
        first.spacing_after = 0;
        let source = editor.set_paragraph_geometry(source, BODY, first).unwrap();
        let mut next = editor.paragraph_geometry(source, NEXT).unwrap();
        next.spacing_before = 0;
        let source = editor.set_paragraph_geometry(source, NEXT, next).unwrap();
        let mut expected = first;
        expected.spacing_after = 1200;
        for (format, extension) in FORMATS {
            let input = scratch.path().join(format!("source.{extension}"));
            let input_bytes = editor.encode_document(source, format).unwrap();
            std::fs::write(&input, &input_bytes).unwrap();
            let original_file = editor.open_document(&input_bytes).unwrap();
            let next_at = TextPosition { paragraph: NEXT, byte: 0 };
            let original_disk_y = editor.caret_rect(original_file, next_at).unwrap().y;
            state.open_document_path(hwnd, input.clone());
            select_mixed_range(&window);
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let next_y = || state.preview.borrow().page().unwrap().text.iter()
                .find(|run| run.text.contains("다음")).unwrap().baseline_y;
            let y_before = next_y();
            let before = version();
            send_command(hwnd, MenuCommand::ParagraphSpacingAfter);
            let changed = version();
            assert_eq!(changed.revision, before.revision + 1);
            assert_eq!(selection(), selected);
            let y_after = next_y();
            assert!((y_after - y_before - 8.0).abs() < 1.0, "{y_before} -> {y_after}");
            send_command(hwnd, MenuCommand::ParagraphSpacingAfter);
            assert_eq!(version(), changed);
            send_command(hwnd, MenuCommand::Undo);
            assert!((next_y() - y_before).abs() < 1.0);
            send_command(hwnd, MenuCommand::Redo);
            assert!((next_y() - y_after).abs() < 1.0);

            let output = scratch.path().join(format!("spacing.{extension}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph_geometry(reopened, BODY), Ok(expected));
            assert_eq!(editor.paragraph_geometry(reopened, NEXT), Ok(next));
            assert!((editor.caret_rect(reopened, next_at).unwrap().y - original_disk_y - 8.0).abs() < 1.0);
            assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
            assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
            assert_eq!(editor.body_underline_at(reopened, at(10)), Ok(BodyUnderline::Off));
            assert!(std::fs::read(input).unwrap() == input_bytes);
        }
    });
}

#[test]
fn mixed_body_range_bold_stays_within_the_selection() {
    on_test_desktop("MixedBodyRange", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let source = mixed_document(&mut editor);
        let original_style = editor.paragraph_style(source, BODY).unwrap();
        let input = scratch.path().join("mixed.hwpx");
        std::fs::write(&input, editor.encode_document(source, DocumentFormat::Hwpx).unwrap()).unwrap();
        state.open_document_path(hwnd, input);
        select_mixed_range(&window);
        let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
        let selected = selection();
        assert_eq!((selected.start, selected.end), (1, 4));
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let before = version();
        send_command(hwnd, MenuCommand::Bold);
        assert_eq!(version().revision, before.revision + 1);
        assert_eq!(selection(), selected);
        let verify = |editor: &mut Jueony, label: &str, selected_weight| {
            for (_, extension) in FORMATS {
                let output = scratch.path().join(format!("{label}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph_style(reopened, BODY), Ok(original_style));
                let weight = |byte| editor.body_character_format_at(reopened, at(byte)).unwrap().weight;
                assert_eq!([weight(0), weight(3), weight(6), weight(10)],
                    [FontWeight::Regular, selected_weight, selected_weight, FontWeight::Regular]);
                assert_eq!(editor.body_underline_at(reopened, at(6)), Ok(BodyUnderline::Single));
                assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Off));
            }
        };
        verify(&mut editor, "bold", FontWeight::Bold);
        send_command(hwnd, MenuCommand::Undo);
        verify(&mut editor, "undone", FontWeight::Regular);
    });
}
