use super::*;
use crate::window::window_tabs_test::{answer_text_import_review, on_worker_desktop};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus};

#[test]
fn n012_delete_unused_character_style_menu_roundtrips_both_formats() {
    const UNUSED: &str = "미사용 밑줄";
    const USED: &str = "본문 글자";
    const NEIGHBOR: &str = "이웃 문단";

    on_worker_desktop("n012_delete_unused_character_style_menu_roundtrips_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        super::super::STYLE_TEST_ANCHOR.set(Some(super::super::POINT { x: 64, y: 64 }));
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();

        let mut editor = jueony_editor_native::open();
        let first = Paragraph { section: 0, index: 0 };
        let second = Paragraph { index: 1, ..first };
        let at = TextPosition { paragraph: first, byte: 0 };
        let range = TextRange { paragraph: first, bytes: 0..1 };
        let blank = editor.create_document().unwrap();
        let text = editor.paste_body(blank, at, at, "A한🙂\n이웃").unwrap().version;
        let marked = editor.set_body_underline(text, range.clone(), true).unwrap();
        let (declared, unused) = editor.create_body_character_style(marked, range.clone(), UNUSED).unwrap();
        let cleared = editor.set_body_underline(declared, range.clone(), false).unwrap();
        let (declared, used) = editor.create_body_character_style(cleared, range, USED).unwrap();
        let (declared, neighbor) = editor.create_paragraph_style(declared, 0, NEIGHBOR).unwrap();
        let ready = editor.set_paragraph_style(declared, second, neighbor).unwrap();
        let canonical = editor.encode_document(ready, DocumentFormat::Hwpx).unwrap();
        let ready = editor.open_document(&canonical).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let source = scratch.path().join(format!("styles.{ext}"));
            let bytes = editor.encode_document(ready, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let baseline = editor.open_file(source.clone()).unwrap();
            editor.paragraph_style_owners(baseline, neighbor).expect("fixture must have fully enumerable style references");
            let declarations = editor.character_style_declarations(baseline).unwrap();
            let (unused_shape, _, _) = shape_snapshot(&editor, baseline, unused, UNUSED);
            let (used_shape, resources, runs) = shape_snapshot(&editor, baseline, used, USED);
            assert_ne!(unused_shape, used_shape);
            assert!(runs.iter().flatten().all(|(_, shape)| *shape != unused_shape));
            assert!(runs.iter().flatten().any(|(_, shape)| *shape == used_shape));
            let builtin = declarations.iter().find(|(_, name)| name == "쪽 번호").unwrap().0;

            state.open_document_path(hwnd, source.clone());
            let version = || state.preview.borrow().document_version();
            let choose = |id, accept| {
                unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                let index = declarations.iter().position(|(style, _)| *style == id).unwrap();
                let name = &declarations[index].1;
                let key = b'1' + u8::try_from(index).unwrap();
                assert!(key <= b'9');
                let response = answer_text_import_review(hwnd, "미사용 글자 스타일 삭제", accept);
                operate_popup(hwnd, MenuCommand::DeleteUnusedCharacterStyle, Some(key));
                assert!(response.join().unwrap().contains(&format!("[{id}] {name}")));
            };
            let before = version();
            for (id, accept) in [(unused, false), (builtin, true), (used, true)] {
                choose(id, accept);
                assert_eq!(version(), before);
                send_command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), before);
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
            }

            let check_save = |deleted: bool| {
                send_command(hwnd, MenuCommand::Save);
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(source.clone()).unwrap();
                let expected: Vec<_> = declarations.iter().filter(|(id, _)| !deleted || *id != unused)
                    .map(|(id, name)| (id - u8::from(deleted && *id > unused), name.clone())).collect();
                assert_eq!(reader.character_style_declarations(saved).unwrap(), expected);
                let used = used - u8::from(deleted);
                let neighbor = neighbor - u8::from(deleted);
                let (shape, saved_resources, saved_runs) = shape_snapshot(&reader, saved, used, USED);
                assert_eq!(shape, used_shape);
                assert_eq!(&saved_resources[1..], &resources[1..]);
                assert_eq!(saved_runs, runs);
                assert_eq!(reader.paragraph(saved, first), Ok("A한🙂"));
                assert_eq!(reader.paragraph(saved, second), Ok("이웃"));
                assert_eq!(reader.paragraph_style(saved, second), Ok(neighbor));
                assert!(reader.paragraph_style_declarations(saved).unwrap().contains(&(neighbor, NEIGHBOR.into())));
            };
            choose(unused, true);
            assert_eq!(version().revision, before.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
            check_save(true);
            send_command(hwnd, MenuCommand::Undo);
            check_save(false);
            let undone = version();
            send_command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), undone);
            send_command(hwnd, MenuCommand::Redo);
            check_save(true);
        }
    });
}
