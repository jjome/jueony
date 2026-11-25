use super::*;
use super::super::{MenuCommand, Window, WindowState, on_test_desktop, window_body_font::tests::send_command};
use jueony_editor_native::{BodyScript, BodyUnderline, DocumentFormat, Paragraph, TextPosition, TextRange, open};
use windows::Win32::{
    Foundation::LPARAM,
    UI::{
        Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_T},
        WindowsAndMessaging::{MSG, SW_SHOWNOACTIVATE, ShowWindow},
    },
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const NEXT: Paragraph = Paragraph { index: 1, ..BODY };
const TEXT: &str = "앞한🙂끝";

fn chord(window: &Window, key: u16, control: bool, alt: bool, shift: bool, repeat: bool, dispatch: bool) -> Option<i32> {
    let mut saved = [0; 256];
    unsafe { GetKeyboardState(&mut saved).unwrap() };
    let mut keys = saved;
    for (key, down) in [(VK_CONTROL, control), (VK_MENU, alt), (VK_SHIFT, shift), (VK_RMENU, false)] {
        keys[usize::from(key.0)] = if down { 0x80 } else { 0 };
    }
    let message = MSG {
        hwnd: window.hwnd,
        message: if alt { WM_SYSKEYDOWN } else { WM_KEYDOWN },
        wParam: WPARAM(key.into()),
        lParam: LPARAM(1 | (isize::from(alt) << 29) | (isize::from(repeat) << 30)),
        ..Default::default()
    };
    unsafe { SetKeyboardState(&keys).unwrap() };
    let recognized = body_size_shortcut(message.message, message.wParam);
    if dispatch {
        window.dispatch_message(&message);
    }
    unsafe { SetKeyboardState(&saved).unwrap() };
    recognized
}

fn reverse_selection(state: &WindowState, text: &str) {
    let mut preview = state.preview.borrow_mut();
    preview.find_body(text, crate::find_dialog::FindDirection::Backward).unwrap();
    let start = TEXT.find(text).unwrap();
    let snapshot = preview.text_snapshot().unwrap();
    assert_eq!((snapshot.caret, snapshot.anchor), (start, Some(start + text.len())));
}

#[test]
fn g110_body_size_keys_repeat_and_save_in_both_formats() {
    on_test_desktop("G110BodySize", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        for (key, control, alt, shift) in [
            (VK_T.0, true, false, false),
            (VK_E.0, true, false, true),
            (VK_R.0, true, false, true),
            (VK_OEM_6.0, true, true, false),
            (VK_OEM_4.0, true, false, true),
        ] {
            assert_eq!(chord(&window, key, control, alt, shift, false, false), None);
        }

        let mut saved_keys = [0; 256];
        unsafe { GetKeyboardState(&mut saved_keys).unwrap() };
        let mut altgr = saved_keys;
        for key in [VK_CONTROL, VK_MENU, VK_RMENU] {
            altgr[usize::from(key.0)] = 0x80;
        }
        altgr[usize::from(VK_SHIFT.0)] = 0;
        unsafe { SetKeyboardState(&altgr).unwrap() };
        let intercepted_altgr = body_script_shortcut(WM_KEYDOWN, WPARAM(VK_A.0.into()));
        unsafe { SetKeyboardState(&saved_keys).unwrap() };
        assert!(!intercepted_altgr);

        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = |byte| TextPosition { paragraph: BODY, byte };
        let start = "앞".len();
        let end = start + "한🙂".len();
        let selected = TextRange { paragraph: BODY, bytes: start..end };
        let source = seed.paste_body(blank, at(0), at(0), &format!("{TEXT}\n이웃")).unwrap().version;
        let source = seed.set_body_underline(source, selected.clone(), true).unwrap();
        let source = seed.set_body_font_size(source, selected.clone(), 1200).unwrap();
        let declarations = seed.font_declarations(source, 0).unwrap();
        let ids: Vec<_> = declarations.iter().filter(|(_, name)| !name.trim().is_empty()).map(|(id, _)| *id).collect();
        assert!(ids.len() >= 2);
        let mut first = seed.body_font_ids_at(source, at(start)).unwrap();
        first[0] = ids[0];
        let source = seed.set_body_font_ids(source, selected.clone(), first).unwrap();
        let style = seed.paragraph_style(source, BODY).unwrap();
        let outside = seed.body_font_size_at(source, at(0)).unwrap();
        let outside_fonts = seed.body_font_ids_at(source, at(0)).unwrap();
        let fonts = seed.body_font_ids_at(source, at(start)).unwrap();

        let fixtures = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")]
            .map(|(format, ext)| (format, ext, seed.encode_document(source, format).unwrap()));
        let upper = seed.set_body_font_size(source, selected.clone(), 20_000).unwrap();
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let upper_limits = formats.map(|format| seed.encode_document(upper, format).unwrap());
        let lower = seed.set_body_font_size(upper, selected.clone(), 100).unwrap();
        let lower_limits = formats.map(|format| seed.encode_document(lower, format).unwrap());

        let version = || state.preview.borrow().text_snapshot().unwrap().version;
        let assert_saved = |name: &str, ext: &str, expected: i32, script: BodyScript| {
            let path = scratch.path().join(format!("{name}.{ext}"));
            state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
            let mut readback = open();
            let saved = readback.open_file(path).unwrap();
            assert_eq!(readback.paragraph(saved, BODY), Ok(TEXT));
            assert_eq!(readback.paragraph(saved, NEXT), Ok("이웃"));
            assert_eq!(readback.paragraph_style(saved, BODY), Ok(style));
            for (byte, _) in TEXT.char_indices() {
                let inside = selected.bytes.contains(&byte);
                assert_eq!(readback.body_font_size_at(saved, at(byte)), Ok(if inside { expected } else { outside }));
                assert_eq!(readback.body_font_ids_at(saved, at(byte)), Ok(if inside { fonts } else { outside_fonts }));
                assert_eq!(readback.body_script_at(saved, at(byte)), Ok(if inside { script } else { BodyScript::Normal }));
                assert_eq!(readback.body_underline_at(saved, at(byte)), Ok(if inside { BodyUnderline::Single } else { BodyUnderline::Off }));
            }
        };

        for (((_, ext, bytes), upper), lower) in fixtures.into_iter().zip(upper_limits).zip(lower_limits) {
            let input = scratch.path().join(format!("input.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            let before = version();
            assert_eq!(chord(&window, VK_OEM_6.0, true, false, false, false, true), Some(100));
            assert_eq!(version(), before); // A caret without a selection does not edit.
            reverse_selection(state, TEXT);
            let before = version();
            assert_eq!(chord(&window, VK_E.0, false, true, true, false, true), Some(100));
            assert_eq!(version(), before); // Mixed character shapes are protected.

            reverse_selection(state, "한🙂");
            state.sync_active_tsf(&mut state.preview.borrow_mut());
            let before = version();
            state.file_prompt.set(true);
            assert_eq!(chord(&window, VK_OEM_6.0, true, false, false, false, true), Some(100));
            state.file_prompt.set(false);
            assert_eq!(version(), before);
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            assert_eq!(chord(&window, VK_R.0, false, true, true, true, true), Some(-100));
            assert!(state.tsf_is_composing());
            assert_eq!(version(), before);
            service.end().unwrap();
            state.tsf_update(hwnd);
            assert_eq!(version(), before);

            for (key, control, alt, shift, repeat, delta) in [
                (VK_OEM_6.0, true, false, false, false, 100),
                (VK_OEM_6.0, true, false, false, true, 100),
                (VK_E.0, false, true, true, false, 100),
                (VK_R.0, false, true, true, true, -100),
                (VK_OEM_4.0, true, false, false, false, -100),
            ] {
                let previous = version();
                assert_eq!(chord(&window, key, control, alt, shift, repeat, true), Some(delta));
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.version.revision, previous.revision + 1);
                assert_eq!((snapshot.caret, snapshot.anchor), (start, Some(end)));
                drop(preview);
            }
            assert_saved("applied", ext, 1300, BodyScript::Normal);
            send_command(hwnd, MenuCommand::Undo);
            assert_saved("undo-last", ext, 1400, BodyScript::Normal);
            send_command(hwnd, MenuCommand::Redo);
            assert_saved("redo-last", ext, 1300, BodyScript::Normal);
            assert_eq!(std::fs::read(&input).unwrap(), bytes);

            let limit_path = scratch.path().join(format!("limit.{ext}"));
            std::fs::write(&limit_path, &upper).unwrap();
            state.open_document_path(hwnd, limit_path);
            reverse_selection(state, "한🙂");
            let before = version();
            assert_eq!(chord(&window, VK_OEM_6.0, true, false, false, true, true), Some(100));
            assert_eq!(version(), before);
            assert_saved("at-limit", ext, 20_000, BodyScript::Normal);
            let lower_path = scratch.path().join(format!("lower-source.{ext}"));
            std::fs::write(&lower_path, &lower).unwrap();
            state.open_document_path(hwnd, lower_path);
            reverse_selection(state, "한🙂");
            let before = version();
            assert_eq!(chord(&window, VK_OEM_4.0, true, false, false, true, true), Some(-100));
            assert_eq!(version(), before);
            assert_saved("at-lower", ext, 100, BodyScript::Normal);

            state.open_document_path(hwnd, input.clone());
            let cycle = |repeat| chord(&window, VK_A.0, true, true, false, repeat, true);
            let before = version();
            cycle(false);
            assert_eq!(version(), before);
            reverse_selection(state, TEXT);
            cycle(false);
            assert_eq!(version(), before);
            reverse_selection(state, "한🙂");
            state.sync_active_tsf(&mut state.preview.borrow_mut());
            state.file_prompt.set(true);
            cycle(false);
            state.file_prompt.set(false);
            assert_eq!(version(), before);
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            cycle(false);
            assert!(state.tsf_is_composing());
            assert_eq!(version(), before);
            service.end().unwrap();
            state.tsf_update(hwnd);
            assert_eq!(version(), before);

            for (name, script) in [
                ("script-up", BodyScript::Superscript),
                ("script-down", BodyScript::Subscript),
                ("script-normal", BodyScript::Normal),
            ] {
                let previous = version();
                cycle(false);
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.version.revision, previous.revision + 1);
                assert_eq!((snapshot.caret, snapshot.anchor), (start, Some(end)));
                drop(preview);
                let applied = version();
                cycle(true);
                assert_eq!(version(), applied);
                assert_saved(name, ext, 1200, script);
            }
            send_command(hwnd, MenuCommand::Undo);
            assert_saved("script-undo", ext, 1200, BodyScript::Subscript);
            send_command(hwnd, MenuCommand::Redo);
            assert_saved("script-redo", ext, 1200, BodyScript::Normal);
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            // The direct keys choose the requested script, and pressing it again clears it.
            reverse_selection(state, "한🙂");
            let direct = |key, repeat| chord(&window, key, false, true, true, repeat, true);
            for (key, name, script) in [
                (VK_P.0, "direct-super", BodyScript::Superscript),
                (VK_S.0, "direct-sub", BodyScript::Subscript),
                (VK_S.0, "direct-clear", BodyScript::Normal),
            ] {
                let previous = version();
                direct(key, false);
                assert_eq!(version().revision, previous.revision + 1);
                let applied = version();
                direct(key, true);
                assert_eq!(version(), applied);
                assert_saved(name, ext, 1200, script);
            }
            send_command(hwnd, MenuCommand::Undo);
            assert_saved("direct-undo", ext, 1200, BodyScript::Subscript);
            send_command(hwnd, MenuCommand::Redo);

            let before = version();
            direct(VK_F.0, false);
            assert_eq!(version(), before); // Hangul + emoji has no single safe language slot.
            reverse_selection(state, "한");
            state.sync_active_tsf(&mut state.preview.borrow_mut());
            state.file_prompt.set(true);
            direct(VK_G.0, false);
            state.file_prompt.set(false);
            assert_eq!(version(), before);
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            direct(VK_F.0, false);
            assert_eq!(version(), before);
            service.end().unwrap();
            state.tsf_update(hwnd);
            assert_eq!(version(), before);

            let assert_font = |name: &str, expected: u16| {
                let path = scratch.path().join(format!("{name}.{ext}"));
                state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                let mut readback = open();
                let saved = readback.open_file(path).unwrap();
                assert_eq!(readback.font_declarations(saved, 0), Ok(declarations.clone()));
                assert_eq!(readback.paragraph(saved, BODY), Ok(TEXT));
                assert_eq!(readback.paragraph(saved, NEXT), Ok("이웃"));
                assert_eq!(readback.paragraph_style(saved, BODY), Ok(style));
                for (byte, _) in TEXT.char_indices() {
                    let inside = selected.bytes.contains(&byte);
                    let mut expected_fonts = if inside { fonts } else { outside_fonts };
                    if byte == start { expected_fonts[0] = expected; }
                    assert_eq!(readback.body_font_ids_at(saved, at(byte)), Ok(expected_fonts));
                    assert_eq!(readback.body_script_at(saved, at(byte)), Ok(BodyScript::Normal));
                    assert_eq!(readback.body_font_size_at(saved, at(byte)), Ok(if inside { 1200 } else { outside }));
                    assert_eq!(readback.body_underline_at(saved, at(byte)), Ok(if inside { BodyUnderline::Single } else { BodyUnderline::Off }));
                }
            };
            for (key, label, id) in [
                (VK_G.0, "first-to-last", *ids.last().unwrap()),
                (VK_F.0, "last-to-first", ids[0]),
            ] {
                let previous = version();
                direct(key, false);
                let snapshot = state.preview.borrow().text_snapshot().map(|view| (view.version, view.caret, view.anchor)).unwrap();
                assert_eq!(snapshot.0.revision, previous.revision + 1);
                assert_eq!((snapshot.1, snapshot.2), (start, Some(start + "한".len())));
                direct(key, true);
                assert_eq!(version(), snapshot.0);
                assert_font(label, id);
            }
            send_command(hwnd, MenuCommand::Undo);
            assert_font("font-undo", *ids.last().unwrap());
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            println!("{ext}: script cycle/direct, font wrap, size limits, selection, TSF/lock, roundtrip, Undo/Redo");
        }
    });
}
