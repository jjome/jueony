use super::*;
use super::super::{MenuCommand, Window, on_test_desktop, window_body_font::tests::send_command, window_tabs_test::shortcut};
use jueony_editor_native::{BodyUnderline, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open};
use windows::Win32::{
    Foundation::LPARAM,
    UI::{
        Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_E, VK_LEFT, VK_O, VK_RIGHT},
        WindowsAndMessaging::{DispatchMessageW, MSG, SW_SHOWNOACTIVATE, ShowWindow, WM_KEYUP},
    },
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const NEXT: Paragraph = Paragraph { section: 0, index: 1 };
const TEXT: &str = "한🙂글";

fn chord(hwnd: HWND, key: u16, alt: bool, shift: bool, repeat: bool, dispatch: bool) -> bool {
    let message = if alt { WM_SYSKEYDOWN } else { WM_KEYDOWN };
    let lparam = LPARAM(1 | (isize::from(alt) << 29) | (isize::from(repeat) << 30));
    send_measure_key(hwnd, key, message, lparam, [true, alt, shift], dispatch)
}

fn send_measure_key(
    hwnd: HWND, key: u16, message: u32, lparam: LPARAM, [ctrl, alt, shift]: [bool; 3],
    dispatch: bool,
) -> bool {
    let mut saved = [0; 256];
    unsafe { GetKeyboardState(&mut saved).unwrap() };
    let mut keys = saved;
    for (key, pressed) in [(VK_CONTROL, ctrl), (VK_MENU, alt), (VK_SHIFT, shift)] {
        keys[usize::from(key.0)] = if pressed { 0x80 } else { 0 };
    }
    let message = MSG {
        hwnd,
        message,
        wParam: WPARAM(key.into()),
        lParam: lparam,
        ..Default::default()
    };
    unsafe { SetKeyboardState(&keys).unwrap() };
    let recognized = measure_shortcut(message.message, message.wParam).is_some();
    if dispatch {
        unsafe { DispatchMessageW(&message) };
    }
    unsafe { SetKeyboardState(&saved).unwrap() };
    recognized
}

#[test]
fn g021_paragraph_measure_keys_roundtrip_and_preserve_input_target() {
    on_test_desktop("G021ParagraphMeasure", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        assert!(!chord(hwnd, VK_E.0, false, true, false, false));
        assert!(!chord(hwnd, VK_O.0, false, true, false, false));
        assert!(!chord(hwnd, VK_F6.0, false, true, false, false));
        assert!(!chord(hwnd, VK_F5.0, true, true, false, false));

        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let text = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let split = seed.split_paragraph(text, TextPosition { paragraph: BODY, byte: TEXT.len() }).unwrap();
        let source = seed.replace_text(ReplaceText {
            version: split.version, range: TextRange { paragraph: NEXT, bytes: 0..0 }, replacement: "옆 원문",
        }).unwrap();
        let source = seed.set_body_underline(source, TextRange { paragraph: BODY, bytes: 3..7 }, true).unwrap();
        let mut initial = seed.paragraph_geometry(source, BODY).unwrap();
        initial.margin_left = 0;
        initial.margin_right = 0;
        initial.indent = 0;
        initial.spacing_before = 400;
        initial.spacing_after = 800;
        let source = seed.set_paragraph_geometry(source, BODY, initial).unwrap();
        let neighbor = seed.paragraph_geometry(source, NEXT).unwrap();
        let version = || state.preview.borrow().text_snapshot().unwrap().version;
        let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            let baseline = seed.open_document(&bytes).unwrap();
            let at = TextPosition { paragraph: BODY, byte: 0 };
            let baseline_caret = seed.caret_rect(baseline, at).unwrap();
            let style = seed.paragraph_style(baseline, BODY).unwrap();
            let input = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            for _ in 0..2 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 3));
            let before = version();
            assert!(chord(hwnd, VK_F8.0, false, false, false, true)); // Both already zero.
            assert_eq!(version(), before);

            state.file_prompt.set(true);
            let recognized = chord(hwnd, VK_F7.0, false, false, false, true);
            state.file_prompt.set(false);
            assert!(recognized);
            assert_eq!(version(), before);

            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            service.set_text(1, 3, "가").unwrap();
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(version(), before);
            assert!(state.tsf_is_composing());
            service.set_text(1, 2, "🙂").unwrap();
            service.end().unwrap();
            state.tsf_update(hwnd);
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);

            // Release Shift, then Ctrl, without leaving a paragraph edit or undo entry.
            for (message, modifiers, lparam) in [
                (WM_KEYDOWN, [true, false, true], LPARAM(1)),
                (WM_KEYUP, [true, false, false], LPARAM(1 | (3_isize << 30))),
                (WM_KEYDOWN, [false, false, false], LPARAM(1)),
            ] {
                assert!(!send_measure_key(hwnd, VK_F7.0, message, lparam, modifiers, true));
                assert_eq!(version(), before);
                assert_eq!(selection(), selected);
            }
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);
            assert_eq!(selection(), selected);

            // Only the intended paragraph is in scope when the selection is reversed.
            for (key, alt, shift, repeat) in [
                (VK_F6.0, true, false, false),  // Left +1
                (VK_G.0, false, true, false),  // Left +1
                (VK_F5.0, true, false, false), // Left -1
                (VK_F7.0, true, false, false), // Right +1
                (VK_D.0, false, true, false),  // Right +1
                (VK_F.0, false, true, false),  // Right -1
                (VK_F8.0, true, false, false), // Right -1
                (VK_F5.0, false, false, false), // First line -1
                (VK_I.0, false, true, false),  // First line +1
                (VK_F6.0, false, false, false), // First line +1
                (VK_F7.0, false, false, false), // Both +1
                (VK_F7.0, false, false, true),  // Both +1 (autorepeat)
                (VK_F8.0, false, false, false), // Both -1
            ] {
                let previous = version();
                assert!(chord(hwnd, key, alt, shift, repeat, true));
                assert_eq!(version().revision, previous.revision + 1, "key {key}, alt {alt}, shift {shift}");
                assert_eq!(selection(), selected);
            }

            let assert_saved = |name, left, right, indent| {
                let path = scratch.path().join(format!("{name}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut readback = open();
                let saved = readback.open_file(path).unwrap();
                let mut expected = initial;
                expected.margin_left = left;
                expected.margin_right = right;
                expected.indent = indent;
                assert_eq!(readback.paragraph_geometry(saved, BODY), Ok(expected));
                assert_eq!(readback.paragraph_geometry(saved, NEXT), Ok(neighbor));
                assert_eq!(readback.paragraph_style(saved, BODY), Ok(style));
                let caret = readback.caret_rect(saved, at).unwrap();
                assert_eq!(caret.page_index, baseline_caret.page_index);
                assert!(caret.x > baseline_caret.x);
                println!(
                    "N022 {ext} {name}: page_index={} style_id={style} caret_before=({:.3},{:.3}) caret_after=({:.3},{:.3}) geometry=({left},{right},{indent})",
                    caret.page_index, baseline_caret.x, baseline_caret.y, caret.x, caret.y,
                );
                assert_eq!(readback.paragraph(saved, BODY), Ok(TEXT));
                assert_eq!(readback.paragraph(saved, NEXT), Ok("옆 원문"));
                assert_eq!(readback.body_underline_at(saved, TextPosition { paragraph: BODY, byte: 3 }),
                    Ok(BodyUnderline::Single));
            };
            assert_saved("applied", 400, 200, 200);
            send_command(hwnd, MenuCommand::Undo);
            assert_saved("undo", 600, 400, 200);
            send_command(hwnd, MenuCommand::Redo);
            assert_saved("redo", 400, 200, 200);
            assert_eq!(std::fs::read(&input).unwrap(), bytes);

            state.preview.borrow_mut().move_horizontal(super::super::Direction::Right, false);
            for _ in 0..3 {
                state.preview.borrow_mut().move_horizontal(super::super::Direction::Right, true);
            }
            assert!(state.preview.borrow().has_body_span());
            let spanned = version();
            assert!(chord(hwnd, VK_F6.0, false, false, false, true));
            assert_eq!(version(), spanned);

            state.open_document_path(hwnd, input.clone());
            for _ in 0..4 {
                state.preview.borrow_mut().move_horizontal(super::super::Direction::Right, true);
            }
            state.preview.borrow_mut().move_horizontal(super::super::Direction::Right, false);
            state.preview.borrow_mut().move_horizontal(super::super::Direction::Right, false);
            for _ in 0..3 {
                state.preview.borrow_mut().move_horizontal(super::super::Direction::Left, true);
            }
            assert!(state.preview.borrow().has_body_span());
            let span_before = version();
            let fragments_before = state.preview.borrow().body_span_fragments().into_owned();
            assert!(fragments_before.len() >= 2);
            let assert_pair = |name, left_delta, right_delta| {
                let path = scratch.path().join(format!("pair-{name}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut readback = open();
                let saved = readback.open_file(path).unwrap();
                for (paragraph, mut expected) in [(BODY, initial), (NEXT, neighbor)] {
                    expected.margin_left += left_delta;
                    expected.margin_right += right_delta;
                    assert_eq!(readback.paragraph_geometry(saved, paragraph), Ok(expected));
                }
                assert_eq!(readback.paragraph(saved, BODY), Ok(TEXT));
                assert_eq!(readback.paragraph(saved, NEXT), Ok("옆 원문"));
            };
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(version().revision, span_before.revision + 1);
            assert!(state.preview.borrow().has_body_span());
            {
                let preview = state.preview.borrow();
                let fragments = preview.body_span_fragments();
                assert_eq!(fragments.len(), fragments_before.len());
                let page = preview.page().unwrap().index;
                for (after, before) in fragments.iter().zip(&fragments_before) {
                    assert_eq!(after.page_index, page);
                    assert_eq!(after.utf16, before.utf16);
                    assert!(after.bounds.x > before.bounds.x && after.bounds.y.is_finite());
                    assert!(after.bounds.width > 0.0 && after.bounds.height > 0.0);
                }
                assert_eq!(preview.text_snapshot().unwrap().caret, "한🙂".len());
            }
            assert_pair("applied", 200, 200);
            assert!(chord(hwnd, VK_F6.0, true, false, false, true));
            assert_eq!(version().revision, span_before.revision + 2);
            assert!(state.preview.borrow().has_body_span());
            assert_pair("left-only", 400, 200);
            assert!(chord(hwnd, VK_F8.0, true, false, false, true));
            assert_eq!(version().revision, span_before.revision + 3);
            assert!(state.preview.borrow().has_body_span());
            assert_pair("right-only", 400, 0);
            send_command(hwnd, MenuCommand::Undo);
            assert_pair("undo-right", 400, 200);
            send_command(hwnd, MenuCommand::Undo);
            assert_pair("undo-left", 200, 200);
            send_command(hwnd, MenuCommand::Undo);
            assert_pair("undo", 0, 0);
            assert_eq!(std::fs::read(&input).unwrap(), bytes);

            state.open_document_path(hwnd, input);
            let before_commit = version();
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            service.set_text(0, 1, "가").unwrap();
            service.end().unwrap();
            assert_eq!(version(), before_commit);
            // The key drains the pending input, then drops its own stale formatting target.
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(version().revision, before_commit.revision + 1);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "가🙂글");
            let path = scratch.path().join(format!("ime-only.{ext}"));
            state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
            let mut readback = open();
            let saved = readback.open_file(path).unwrap();
            assert_eq!(readback.paragraph_geometry(saved, BODY), Ok(initial));
            assert_eq!(readback.paragraph_geometry(saved, NEXT), Ok(neighbor));
        }
    });
}

#[test]
fn n022_pdf_shortcut_keeps_priority_over_left_margin_alias() {
    use crate::file_dialog::modal_test::PDF_SAVE_REQUEST;

    on_test_desktop("N022PdfShortcutPriority", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let source = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let mut initial = seed.paragraph_geometry(source, BODY).unwrap();
        initial.margin_left = 400;
        initial.margin_right = 600;
        initial.indent = 200;
        let source = seed.set_paragraph_geometry(source, BODY, initial).unwrap();
        let pdf = scratch.path().join("cancelled.pdf");
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("input.{ext}"));
            let original = seed.encode_document(source, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(hwnd, input.clone());
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let snapshot = || {
                let preview = state.preview.borrow();
                let text = preview.text_snapshot().unwrap();
                (text.version, text.anchor, text.caret, preview.has_unsaved_changes())
            };
            let before = snapshot();
            assert!(before.1.is_some());

            PDF_SAVE_REQUEST.set(Some((pdf.clone(), true)));
            assert!(!chord(hwnd, VK_E.0, false, true, false, true));
            assert!(PDF_SAVE_REQUEST.take().is_none());
            assert!(!pdf.exists());
            assert_eq!(snapshot(), before);
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(snapshot(), before);

            state.file_prompt.set(true);
            let blocked = chord(hwnd, VK_F5.0, true, false, false, true);
            state.file_prompt.set(false);
            assert!(blocked);
            assert_eq!(snapshot(), before);
            assert!(chord(hwnd, VK_F5.0, true, false, false, true));
            let changed = snapshot();
            assert_eq!(changed.0.revision, before.0.revision + 1);
            assert_eq!((changed.1, changed.2), (before.1, before.2));
            let assert_saved = |name, expected| {
                let output = scratch.path().join(format!("{name}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut readback = open();
                let version = readback.open_file(output).unwrap();
                assert_eq!(readback.paragraph_geometry(version, BODY), Ok(expected));
                assert_eq!(readback.paragraph(version, BODY), Ok(TEXT));
            };
            let mut shortened = initial;
            shortened.margin_left -= 200;
            assert_saved("decreased", shortened);
            send_command(hwnd, MenuCommand::Undo);
            assert_saved("undo", initial);
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    });
}

#[test]
fn n022_margin_chords_preserve_table_cell_and_body() {
    use super::super::window_tabs_test::click_table_cell;
    on_test_desktop("N022TableMargin", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let split = editor.split_paragraph(text, TextPosition { paragraph: BODY, byte: TEXT.len() }).unwrap();
        let source = editor.insert_table(split.version, TextPosition { paragraph: NEXT, byte: 0 }, 2, 2).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(source, format).unwrap();
            let baseline = editor.open_document(&bytes).unwrap();
            let input = scratch.path().join(format!("table.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            click_table_cell(&window, 0, 0, false);
            assert!(state.preview.borrow().cell_has_focus() || state.preview.borrow().cell_view_active());
            let before = state.preview.borrow().page_with_version().unwrap().0;
            let caret = state.preview.borrow().cell_view_overlay().0;
            for (key, alt, shift) in [
                (VK_F6.0, true, false), (VK_F8.0, false, false), (VK_F7.0, false, false), (VK_D.0, false, true),
            ] {
                assert!(chord(hwnd, key, alt, shift, false, true));
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
                assert_eq!(state.preview.borrow().cell_view_overlay().0, caret);
            }
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, before);
            let output = scratch.path().join(format!("table-copy.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.paragraph_geometry(saved, BODY), editor.paragraph_geometry(baseline, BODY));
            assert_eq!(editor.paragraph_style(saved, BODY), editor.paragraph_style(baseline, BODY));
            assert_eq!(editor.paragraph(saved, BODY), Ok(TEXT));
            let tables = editor.tables(baseline, NEXT).unwrap();
            assert_eq!(tables.len(), 1);
            assert_eq!(editor.tables(saved, NEXT).unwrap(), tables);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            println!("N022 {ext}: cell focus preserved, no edit or undo, source bytes unchanged");
        }
    });
}
