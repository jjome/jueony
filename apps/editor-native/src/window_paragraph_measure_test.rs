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

#[allow(dead_code)]
#[path = "../tests/support/cell_subdivision_fixture.rs"]
mod fixture;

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
fn n022_three_selected_body_paragraph_margins_are_one_edit_per_chord() {
    use super::super::Direction;
    use jueony_editor_native::DocumentSourceLocation;

    const FIRST: Paragraph = Paragraph { section: 0, index: 1 };
    const LAST: Paragraph = Paragraph { section: 0, index: 3 };
    const TEXTS: [&str; 5] = ["앞", "한🙂글", "중간", "끝다", "뒤"];
    on_test_desktop("N022ThreeParagraphMargins", |_| {
        let addresses = std::array::from_fn::<_, 5, _>(|index| Paragraph { section: 0, index });
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let start = TextPosition { paragraph: BODY, byte: 0 };
        let mut source = seed.paste_body(blank, start, start, &TEXTS.join("\n")).unwrap().version;
        for paragraph in addresses {
            let mut geometry = seed.paragraph_geometry(source, paragraph).unwrap();
            let index = paragraph.index as i32;
            geometry.margin_left = 200 * index;
            geometry.margin_right = 400 + 400 * index;
            geometry.indent = (index - 2) * 200;
            geometry.spacing_after = 200 * index;
            source = seed.set_paragraph_geometry(source, paragraph, geometry).unwrap();
        }

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            let baseline = seed.open_document(&bytes).unwrap();
            let geometries = addresses.map(|at| seed.paragraph_geometry(baseline, at).unwrap());
            let styles = addresses.map(|at| seed.paragraph_style(baseline, at).unwrap());
            let input = scratch.path().join(format!("three-selected-input.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            let snapshot = || {
                let preview = state.preview.borrow();
                let text = preview.text_snapshot().unwrap();
                (text.version, text.paragraph, text.caret)
            };
            let extend = |direction, steps| {
                let mut preview = state.preview.borrow_mut();
                for _ in 0..steps {
                    preview.move_horizontal(direction, true);
                }
            };
            let collapse_right = || state.preview.borrow_mut().move_horizontal(Direction::Right, false);
            assert_eq!((snapshot().1, snapshot().2), (DocumentSourceLocation::Body(BODY), 0));

            // A span ending at the start of its last paragraph still cannot trigger an edit.
            extend(Direction::Right, 9);
            let boundary = snapshot();
            assert_eq!((boundary.1, boundary.2), (DocumentSourceLocation::Body(LAST), 0));
            assert!(state.preview.borrow().has_body_span());
            let boundary_fragments = state.preview.borrow().body_span_fragments().into_owned();
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert!(chord(hwnd, VK_F6.0, false, false, false, true));
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(snapshot(), boundary);
            assert_eq!(state.preview.borrow().body_span_fragments().as_ref(), boundary_fragments.as_slice());

            // Turn the real selection around to cover part of the first and last, all of the middle.
            extend(Direction::Right, 1);
            collapse_right();
            assert_eq!((snapshot().1, snapshot().2), (DocumentSourceLocation::Body(LAST), "끝".len()));
            extend(Direction::Left, 7);
            let before = snapshot();
            assert_eq!((before.1, before.2), (DocumentSourceLocation::Body(FIRST), "한".len()));
            let fragments = state.preview.borrow().body_span_fragments().into_owned();
            assert!(fragments.len() >= 3);
            assert_eq!(fragments.iter().map(|part| part.utf16.end - part.utf16.start).sum::<u32>(), 6);

            state.file_prompt.set(true);
            let margins_recognized = chord(hwnd, VK_F7.0, false, false, false, true);
            let indent_recognized = chord(hwnd, VK_F6.0, false, false, false, true);
            state.file_prompt.set(false);
            assert!(margins_recognized && indent_recognized);
            assert_eq!(snapshot(), before);
            assert_eq!(state.preview.borrow().body_span_fragments().as_ref(), fragments.as_slice());

            let assert_saved = |name, left_delta, right_delta, indent_delta| {
                let path = scratch.path().join(format!("three-selected-{name}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut readback = open();
                let saved = readback.open_file(path).unwrap();
                for (index, at) in addresses.into_iter().enumerate() {
                    let mut expected = geometries[index];
                    if (FIRST.index..=LAST.index).contains(&index) {
                        expected.margin_left += left_delta;
                        expected.margin_right += right_delta;
                        expected.indent += indent_delta;
                    }
                    assert_eq!(readback.paragraph_geometry(saved, at), Ok(expected), "{ext} {name} paragraph {index}");
                    assert_eq!(readback.paragraph_style(saved, at), Ok(styles[index]));
                    assert_eq!(readback.paragraph(saved, at), Ok(TEXTS[index]));
                }
            };

            for (step, (name, key, alt, shift, left, right, indent)) in [
                ("left", VK_F6.0, true, false, 200, 0, 0),
                ("both", VK_F7.0, false, false, 400, 200, 0),
                ("right", VK_F8.0, true, false, 400, 0, 0),
                ("indent", VK_F6.0, false, false, 400, 0, 200),
                ("outdent", VK_F5.0, false, false, 400, 0, 0),
                ("indent-alias", VK_I.0, false, true, 400, 0, 200),
            ].into_iter().enumerate() {
                assert!(chord(hwnd, key, alt, shift, false, true));
                let after = snapshot();
                assert_eq!(after.0.revision, before.0.revision + step as u64 + 1);
                assert_eq!((after.1, after.2), (before.1, before.2));
                let preview = state.preview.borrow();
                assert!(preview.has_body_span());
                let visible = preview.body_span_fragments();
                assert_eq!(visible.len(), fragments.len());
                for (new, old) in visible.iter().zip(&fragments) {
                    assert_eq!(new.page_index, old.page_index);
                    assert_eq!(new.utf16, old.utf16);
                    assert!(new.bounds.x > old.bounds.x && new.bounds.y.is_finite());
                }
                drop(preview);
                assert_saved(name, left, right, indent);
            }
            collapse_right();
            assert_eq!((snapshot().1, snapshot().2), (DocumentSourceLocation::Body(LAST), "끝".len()));

            for (name, left, right, indent) in [
                ("undo-alias", 400, 0, 0), ("undo-outdent", 400, 0, 200), ("undo-indent", 400, 0, 0),
                ("undo-right", 400, 200, 0), ("undo-both", 200, 0, 0), ("undo-left", 0, 0, 0),
            ] {
                let previous = snapshot().0;
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(snapshot().0.revision, previous.revision + 1);
                assert_saved(name, left, right, indent);
            }
            let original = snapshot().0;
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(snapshot().0, original);
            for (name, left, right, indent) in [
                ("redo-left", 200, 0, 0), ("redo-both", 400, 200, 0), ("redo-right", 400, 0, 0),
                ("redo-indent", 400, 0, 200), ("redo-outdent", 400, 0, 0), ("redo-alias", 400, 0, 200),
            ] {
                let previous = snapshot().0;
                send_command(hwnd, MenuCommand::Redo);
                assert_eq!(snapshot().0.revision, previous.revision + 1);
                assert_saved(name, left, right, indent);
            }
            assert_eq!(std::fs::read(input).unwrap(), bytes);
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
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentSourceLocation, ReplaceCellText};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, SetFocus};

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
        let mut source = editor.insert_table(split.version, TextPosition { paragraph: NEXT, byte: 0 }, 2, 2).unwrap();
        let table = editor.tables(source, NEXT).unwrap()[0];
        let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..target };
        for (paragraph, replacement) in [(target, TEXT), (neighbor, "이웃")] {
            source = editor.replace_cell_text(ReplaceCellText {
                version: source, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let source_hwpx = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
        let protected = editor.open_document(&fixture::protect_first_cell(&source_hwpx)).unwrap();
        let focus_cell = |column| {
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            window.draw_initial_frame().unwrap();
            click_table_cell(&window, 0, column, false);
        };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(source, format).unwrap();
            let baseline = editor.open_document(&bytes).unwrap();
            let initial = editor.cell_paragraph_geometry(baseline, target).unwrap();
            let neighbor_geometry = editor.cell_paragraph_geometry(baseline, neighbor).unwrap();
            let input = scratch.path().join(format!("table.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            focus_cell(0);
            for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let current = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(target));
                assert_eq!(snapshot.text, TEXT);
                (snapshot.version, snapshot.caret, snapshot.anchor)
            };
            let (before, caret, anchor) = current();
            assert_eq!((caret, anchor), ("한🙂".len(), Some(TEXT.len())));
            for (step, (key, alt, shift)) in [
                (VK_F6.0, true, false), (VK_F7.0, false, false), (VK_D.0, false, true), (VK_F8.0, false, false),
            ].into_iter().enumerate() {
                assert!(chord(hwnd, key, alt, shift, false, true));
                let (version, position, selection) = current();
                assert_eq!((version.revision, position, selection), (before.revision + step as u64 + 1, caret, anchor), "{ext} chord {step}");
            }
            let save = |editor: &mut jueony_editor_native::Jueony, name, left, right, peer_delta| {
                let output = scratch.path().join(format!("{name}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = editor.open_file(output).unwrap();
                let expected = jueony_editor_native::ParagraphGeometry {
                    margin_left: initial.margin_left + left, margin_right: initial.margin_right + right, ..initial
                };
                assert_eq!(editor.cell_paragraph_geometry(saved, target), Ok(expected));
                assert_eq!(editor.cell_paragraph_geometry(saved, neighbor), Ok(jueony_editor_native::ParagraphGeometry {
                    margin_left: neighbor_geometry.margin_left + peer_delta,
                    margin_right: neighbor_geometry.margin_right + peer_delta,
                    ..neighbor_geometry
                }));
                assert_eq!(editor.cell_paragraph(saved, target), Ok(TEXT));
                assert_eq!(editor.cell_paragraph(saved, neighbor), Ok("이웃"));
                assert_eq!(editor.paragraph_geometry(saved, BODY), editor.paragraph_geometry(baseline, BODY));
                assert_eq!(editor.paragraph_style(saved, BODY), editor.paragraph_style(baseline, BODY));
                assert_eq!(editor.paragraph(saved, BODY), Ok(TEXT));
                assert_eq!(editor.tables(saved, NEXT), Ok(vec![table]));
            };
            save(&mut editor, "table-copy", 200, 200, 0);
            send_command(hwnd, MenuCommand::Undo);
            save(&mut editor, "table-undo", 400, 400, 0);
            send_command(hwnd, MenuCommand::Redo);
            save(&mut editor, "table-redo", 200, 200, 0);
            assert_eq!(std::fs::read(input).unwrap(), bytes);

            focus_cell(1);
            shortcut(state, hwnd, VK_F5.0, false, false);
            assert!(state.preview.borrow().cell_view_active() && !state.preview.borrow().cell_has_focus());
            let before_block = state.preview.borrow().document_version();
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(state.preview.borrow().document_version(), before_block);
            assert!(state.preview.borrow().cell_view_active());
            shortcut(state, hwnd, VK_LEFT.0, false, false);
            let block = state.preview.borrow().cell_view_overlay().1.to_vec();
            assert_eq!(block.len(), 2, "{ext}: reverse ordinary F5 pair");
            assert!(state.preview.borrow().editable_cell_margin_target().is_some());
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            let after = state.preview.borrow().document_version();
            assert_eq!(after.document, before_block.document);
            assert_eq!(after.revision, before_block.revision + 1, "{ext}: one revision for both margins");
            assert_eq!(state.preview.borrow().cell_view_overlay().1, block.as_slice());
            save(&mut editor, "table-block", 400, 400, 200);
            send_command(hwnd, MenuCommand::Undo);
            save(&mut editor, "table-block-undo", 200, 200, 0);
            send_command(hwnd, MenuCommand::Redo);
            save(&mut editor, "table-block-redo", 400, 400, 200);

            let protected_bytes = editor.encode_document(protected, format).unwrap();
            let protected_path = scratch.path().join(format!("protected.{ext}"));
            std::fs::write(&protected_path, &protected_bytes).unwrap();
            state.open_document_path(hwnd, protected_path.clone());
            focus_cell(0);
            assert!(state.preview.borrow().cell_has_focus() || state.preview.borrow().cell_view_active());
            let version = state.preview.borrow().document_version();
            let caret = state.preview.borrow().cell_view_overlay().0;
            for (key, alt, shift) in [
                (VK_F6.0, true, false), (VK_F7.0, false, false), (VK_D.0, false, true), (VK_F8.0, false, false),
            ] {
                assert!(chord(hwnd, key, alt, shift, false, true));
                assert_eq!(state.preview.borrow().document_version(), version);
                assert_eq!(state.preview.borrow().cell_view_overlay().0, caret);
            }
            focus_cell(1);
            shortcut(state, hwnd, VK_F5.0, false, false);
            shortcut(state, hwnd, VK_LEFT.0, false, false);
            let mixed_block = state.preview.borrow().cell_view_overlay().1.to_vec();
            assert_eq!(mixed_block.len(), 2, "{ext}: ordinary first, protected second");
            assert!(state.preview.borrow().editable_cell_margin_target().is_some());
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(state.preview.borrow().document_version(), version);
            assert_eq!(state.preview.borrow().cell_view_overlay().1, mixed_block.as_slice());
            let mixed_copy = scratch.path().join(format!("mixed-unchanged.{ext}"));
            state.preview.borrow_mut().save_new_file(mixed_copy.clone()).unwrap();
            let retained = editor.open_file(mixed_copy).unwrap();
            assert_eq!(editor.cell_paragraph_geometry(retained, neighbor), Ok(neighbor_geometry));
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().document_version(), version);
            assert_eq!(std::fs::read(protected_path).unwrap(), protected_bytes);
            println!("N022 {ext}: single-cell and adjacent F5 margins reopened with one Undo/Redo; mixed protected pair remained unchanged");
        }
    });
}

#[test]
fn n022_both_margin_key_direction_is_a_profile_setting() {
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, IDNO, IDYES, KillTimer, SendMessageW, SetTimer, WM_COMMAND};
    use windows::core::{PCWSTR, w};

    thread_local! {
        static ANSWER: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    }
    unsafe extern "system" fn reply(_: HWND, _: u32, _: usize, _: u32) {
        let title: Vec<_> = margin_keys::KEYS_TITLE.encode_utf16().chain([0]).collect();
        let Ok(question) = (unsafe { FindWindowExW(None, None, w!("#32770"), PCWSTR(title.as_ptr())) }) else { return };
        let Some(accept) = ANSWER.take() else { return };
        let button = if accept { IDYES } else { IDNO };
        unsafe { SendMessageW(question, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
    }

    on_test_desktop("N022BothMarginKeys", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let settings = profile.ensure().unwrap().join("paragraph-margin-keys.json");
        state.load_view_profile(profile);

        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let text = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: TEXT,
        }).unwrap();
        let mut geometry = seed.paragraph_geometry(text, BODY).unwrap();
        geometry.margin_left = 1000;
        geometry.margin_right = 1400;
        geometry.indent = 0;
        let source = seed.set_paragraph_geometry(text, BODY, geometry).unwrap();
        let version = || state.preview.borrow().text_snapshot().unwrap().version;
        let toggle = |accept: bool| {
            ANSWER.set(Some(accept));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 878, 100, Some(reply)) }, 0);
            send_command(hwnd, MenuCommand::ParagraphBothMarginKeys);
            let _ = unsafe { KillTimer(Some(hwnd), 878) };
            assert!(ANSWER.take().is_none(), "the direction question was not shown");
        };
        let stored = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&settings).unwrap()).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let _ = std::fs::remove_file(&settings);
            margin_keys::forget_cached();
            let bytes = seed.encode_document(source, format).unwrap();
            let input = scratch.path().join(format!("both-margins.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            // Left margin, right margin and first-line position of the saved first paragraph.
            let margins = |label: &str| {
                let path = scratch.path().join(format!("{label}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut reader = open();
                let saved = reader.open_file(path).unwrap();
                let geometry = reader.paragraph_geometry(saved, BODY).unwrap();
                assert_eq!(reader.paragraph(saved, BODY), Ok(TEXT), "{label}");
                (geometry.margin_left, geometry.margin_right, geometry.indent)
            };
            assert_eq!(state.both_margin_keys(), BothMarginKeys::InstalledHancom);
            assert_eq!(margins("opened"), (1000, 1400, 0), "{ext}");

            // Default direction: Ctrl+F7 widens both margins by one point.
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(margins("default-f7"), (1200, 1600, 0), "{ext}");
            send_command(hwnd, MenuCommand::Undo);

            // Declining the question keeps the direction and writes no setting.
            toggle(false);
            assert!(!settings.exists(), "{ext}");
            assert_eq!(state.both_margin_keys(), BothMarginKeys::InstalledHancom);

            // Accepting stores the published-table direction and leaves the document alone.
            let before = version();
            toggle(true);
            assert_eq!(version(), before, "{ext}: the setting is not a document edit");
            assert_eq!(stored(), serde_json::json!({ "version": 1, "bothMargins": "published-table" }));
            assert!(state.preview.borrow().notice().unwrap().contains("Ctrl+F7 양쪽 여백 줄임"), "{ext}");
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(margins("published-f7"), (800, 1200, 0), "{ext}");
            send_command(hwnd, MenuCommand::Undo);
            assert!(chord(hwnd, VK_F8.0, false, false, false, true));
            assert_eq!(margins("published-f8"), (1200, 1600, 0), "{ext}");
            send_command(hwnd, MenuCommand::Undo);

            // The one-side and first-line chords keep their single direction.
            assert!(chord(hwnd, VK_F6.0, true, false, false, true));
            assert!(chord(hwnd, VK_F7.0, true, false, false, true));
            assert!(chord(hwnd, VK_F6.0, false, false, false, true));
            assert_eq!(margins("published-sides"), (1200, 1600, 200), "{ext}");
            for _ in 0..3 {
                send_command(hwnd, MenuCommand::Undo);
            }
            assert_eq!(margins("published-sides-undo"), (1000, 1400, 0), "{ext}");

            // A window that reads the profile again uses the stored direction.
            margin_keys::forget_cached();
            assert_eq!(state.both_margin_keys(), BothMarginKeys::PublishedTable);

            // A damaged setting is not read as a choice, and the menu does not overwrite it.
            std::fs::write(&settings, b"{").unwrap();
            margin_keys::forget_cached();
            assert_eq!(state.both_margin_keys(), BothMarginKeys::InstalledHancom);
            send_command(hwnd, MenuCommand::ParagraphBothMarginKeys);
            assert!(state.preview.borrow().notice().unwrap().contains("읽을 수 없습니다"), "{ext}");
            assert_eq!(std::fs::read(&settings).unwrap(), b"{");
            std::fs::remove_file(&settings).unwrap();
            margin_keys::forget_cached();

            // Choosing twice returns to the default direction.
            toggle(true);
            toggle(true);
            assert_eq!(stored(), serde_json::json!({ "version": 1, "bothMargins": "installed-hancom" }));
            assert_eq!(state.both_margin_keys(), BothMarginKeys::InstalledHancom);
            assert!(chord(hwnd, VK_F7.0, false, false, false, true));
            assert_eq!(margins("restored-f7"), (1200, 1600, 0), "{ext}");
            assert_eq!(std::fs::read(&input).unwrap(), bytes, "{ext}: the opened file is not rewritten");
            println!("N022 {ext}: Ctrl+F7/F8 direction stored with the profile; other chords unchanged");
        }
    });
}
