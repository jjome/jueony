use super::*;
use jueony_editor_native::{
    CellParagraph, DocumentFormat, DocumentSourceLocation, DocumentVersion,
    Jueony, Paragraph, TableAddress, TextPosition, open,
};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, SW_SHOWNOACTIVATE};

fn save(window: &Window, editor: &mut Jueony, path: &std::path::Path) -> DocumentVersion {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
    editor.open_document(&std::fs::read(path).unwrap()).unwrap()
}

fn key(window: &Window, key: u16, control: bool) {
    window_tabs_test::shortcut(&window.state, window.hwnd, key, control, false);
}

fn click(window: &Window, rect: BodyCaretRect) {
    let hwnd = window.hwnd;
    let state = &window.state;
    let (width, height) = state.document_viewport(hwnd).unwrap();
    let page = state.view.get().page(width, height, state.preview.borrow().sheet());
    let scale = f64::from(dpi(hwnd)) / 96.0;
    let x = ((f64::from(page.left) + rect.x * f64::from(page.zoom)) * scale).round() as u16;
    let y = ((f64::from(page.top) + (rect.y + rect.height / 2.0) * f64::from(page.zoom)) * scale)
        .round() as u16 + state.tab_height.get() as u16;
    let point = LPARAM(((y as isize) << 16) | x as isize);
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
    }
}

#[test]
fn native_f3_and_ctrl_delete_respect_body_section_boundaries() {
    on_test_desktop("BlockSection", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let left = Paragraph { section: 0, index: 0 };
        let right = Paragraph { section: 1, index: 0 };
        let source = "😀word tail. Next";
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(jueony_editor_native::ReplaceText {
            version: blank, range: jueony_editor_native::TextRange { paragraph: left, bytes: 0..0 },
            replacement: &format!("{source}둘째"),
        }).unwrap();
        let plain = editor.insert_section_break(text, TextPosition { paragraph: left, byte: source.len() }).unwrap().version;

        let formats = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
        let plain_bytes = formats.map(|(format, _)| editor.encode_document(plain, format).unwrap());
        let complex_model = editor.set_section_columns(plain, 1, 2, jueony_editor_native::PageLength(1700)).unwrap();
        for ((format, ext), plain_bytes) in formats.into_iter().zip(plain_bytes) {
            for complex in [false, true] {
                let path = scratch.path().join(format!("section-{complex}.{ext}"));
                let bytes = if complex { editor.encode_document(complex_model, format).unwrap() } else { plain_bytes.clone() };
                std::fs::write(&path, &bytes).unwrap();
                let reopened = editor.open_document(&bytes).unwrap();
                window.state.open_document_path(hwnd, path.clone());
                let _ = unsafe { SetFocus(Some(hwnd)) };
                window.draw_initial_frame().unwrap();
                click(&window, editor.caret_rect(reopened, TextPosition { paragraph: left, byte: "😀w".len() }).unwrap());
                let current = || {
                    let preview = window.state.preview.borrow();
                    let snap = preview.paragraph_snapshot().unwrap();
                    (snap.caret, snap.anchor, snap.version)
                };
                let (_, _, version) = current();
                key(&window, VK_F3.0, false);
                assert_eq!(current(), ("😀word".len(), Some("😀".len()), version));
                key(&window, VK_RIGHT.0, false);
                assert_eq!(current(), ("😀word ".len(), Some("😀".len()), version));
                key(&window, VK_F3.0, false);
                assert_eq!(current(), ("😀word tail.".len(), Some(0), version));
                key(&window, VK_ESCAPE.0, false);
                assert_eq!(current().1, None);
                click(&window, editor.caret_rect(reopened, TextPosition { paragraph: left, byte: source.len() }).unwrap());
                assert_eq!(current().0, source.len(), "{ext} {complex}");
                key(&window, VK_F3.0, false);
                key(&window, VK_DELETE.0, true);
                assert_eq!(current().2, version, "{ext} {complex}");
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                key(&window, VK_DELETE.0, true);
                if complex {
                    assert_eq!(current().2, version, "{ext}");
                    key(&window, VK_Z.0, true);
                    assert_eq!(current().2, version, "{ext}");
                    let unchanged = save(&window, &mut editor, &path);
                    assert_eq!(editor.section_columns(unchanged, 1).unwrap().0, 2);
                    assert_eq!(editor.paragraph(unchanged, right), Ok("둘째"));
                } else {
                    let merged = save(&window, &mut editor, &path);
                    assert_eq!(editor.paragraph(merged, left).unwrap(), format!("{source}둘째"));
                    assert!(editor.section_page_setup(merged, 1).is_err());
                    key(&window, VK_Z.0, true);
                    let restored = save(&window, &mut editor, &path);
                    assert_eq!(editor.paragraph(restored, left), Ok(source));
                    assert_eq!(editor.paragraph(restored, right), Ok("둘째"));
                }
            }
            println!("{ext}: F3 word/sentence/arrow anchor, empty no-op, simple section join and complex section refusal");
        }
    });
}

#[test]
fn native_word_delete_preserves_exact_body_and_cell_boundaries() {
    on_test_desktop("WordDelete", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let body = Paragraph { section: 0, index: 0 };
        let long = "long".repeat(20);
        let original = format!("한🙂{long} 12 {long} 뒤");
        let blank = editor.create_document().unwrap();
        let body_version = editor.replace_text(jueony_editor_native::ReplaceText {
            version: blank, range: jueony_editor_native::TextRange { paragraph: body, bytes: 0..0 },
            replacement: &original,
        }).unwrap();

        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("body.{ext}"));
            std::fs::write(&path, editor.encode_document(body_version, format).unwrap()).unwrap();
            window.state.open_document_path(hwnd, path.clone());
            let _ = unsafe { SetFocus(Some(hwnd)) };
            window.draw_initial_frame().unwrap();
            let current = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;
            let before = current();
            key(&window, VK_BACK.0, true);
            key(&window, VK_Z.0, true);
            assert_eq!(current(), before, "{ext}");
            key(&window, VK_RIGHT.0, false);
            key(&window, VK_RIGHT.0, false);
            key(&window, VK_DELETE.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), format!("한🙂12 {long} 뒤"), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), original, "{ext}");
            let position = TextPosition { paragraph: body, byte: original.len() - "뒤".len() };
            click(&window, editor.caret_rect(reopened, position).unwrap());
            key(&window, VK_BACK.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), format!("한🙂{long} 12 뒤"), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.paragraph(reopened, body).unwrap(), original, "{ext}");

            let path = scratch.path().join(format!("cells.{ext}"));
            let cells = editor.open_document(include_bytes!("../tests/fixtures/cell-word-delete.hwpx")).unwrap();
            let bytes = editor.encode_document(cells, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let model = editor.open_document(&bytes).unwrap();
            let direct = editor.source_locations(model).unwrap().find_map(|location| match location {
                DocumentSourceLocation::Cell(cell) if editor.cell_paragraph(model, cell) == Ok("직접🙂") => Some(cell),
                _ => None,
            }).unwrap();
            let nested = editor.find_nested_cell_text(model, "한📝한").unwrap().matches[0].address().clone();
            let first = nested.path[0];
            let root = TableAddress { anchor: nested.anchor, control: first.control };
            let owners: Vec<_> = nested.path.windows(2).map(|steps| jueony_editor_native::view_preferences::NestedTableOwner {
                cell: jueony_editor_native::view_preferences::CellCoordinate { row: steps[0].row, column: steps[0].column },
                paragraph: steps[0].paragraph as u32, control: steps[1].control as u32,
            }).collect();
            let tree = jueony_editor_native::view_preferences::CellTablePath::new(root, &owners).unwrap();
            let leaf = *nested.path.last().unwrap();
            let leaf_cell = jueony_editor_native::view_preferences::CellCoordinate { row: leaf.row, column: leaf.column };
            let nested_rect = |editor: &Jueony, version, paragraph, byte: usize| {
                editor.cell_view_resolver(version).unwrap().caret(&tree,
                    jueony_editor_native::view_preferences::CellViewLocation::Caret { cell: leaf_cell, paragraph, byte: byte as u32 })
                    .unwrap()
            };
            let next = CellParagraph { paragraph: direct.paragraph + 1, ..direct };
            assert_eq!(editor.cell_paragraph(model, next), Ok("다음"));
            let direct_tree = jueony_editor_native::view_preferences::CellTablePath::new(direct.table, &[]).unwrap();
            let direct_rect = |editor: &Jueony, paragraph: usize, byte: usize| {
                editor.cell_view_resolver(model).unwrap().caret(&direct_tree,
                    jueony_editor_native::view_preferences::CellViewLocation::Caret {
                        cell: jueony_editor_native::view_preferences::CellCoordinate { row: direct.row, column: direct.column },
                        paragraph: paragraph as u32, byte: byte as u32,
                    }).unwrap()
            };
            window.state.open_document_path(hwnd, path.clone());
            click(&window, direct_rect(&editor, next.paragraph, "다음".len()));
            assert!(window.state.preview.borrow().cell_view_active(), "{ext}");
            let before = window.state.preview.borrow().text_snapshot().unwrap().version;
            key(&window, VK_DELETE.0, true);
            key(&window, VK_Z.0, true);
            assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().version, before, "{ext}");
            click(&window, direct_rect(&editor, direct.paragraph, "직접🙂".len()));
            key(&window, VK_DELETE.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.cell_paragraph(reopened, direct), Ok("직접🙂다음"), "{ext}");
            assert!(editor.cell_paragraph(reopened, next).is_err(), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.cell_paragraph(reopened, next), Ok("다음"), "{ext}");

            let mut nested_next = nested.clone();
            nested_next.path.last_mut().unwrap().paragraph += 1;
            assert_eq!(editor.nested_cell_text(reopened, &nested_next), Ok("다음"), "{ext}");
            let saved = std::fs::read(&path).unwrap();
            assert_eq!(editor.delete_cell_word(reopened, &nested, Some(4..5), false), Err(jueony_editor_native::DocumentError::InvalidRange));
            let expected = editor.open_document(&saved).unwrap();
            assert_eq!(editor.encode_document(reopened, format).unwrap(), editor.encode_document(expected, format).unwrap());
            click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32 + 1, "다음".len()));
            assert!(window.state.preview.borrow().cell_view_active(), "{ext}");
            let overlay = window.state.preview.borrow().cell_view_overlay().0;
            key(&window, VK_F3.0, false);
            assert_eq!(window.state.preview.borrow().cell_view_overlay().0, overlay, "{ext}");
            key(&window, VK_DELETE.0, true);
            assert!(window.state.preview.borrow().dirty_version().is_none(), "{ext}");
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested_next), Ok("다음"), "{ext}");
            click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32, "한📝".len()));
            key(&window, VK_BACK.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한한"), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한📝한"), "{ext}");
            click(&window, nested_rect(&editor, reopened, leaf.paragraph as u32, "한📝한".len()));
            key(&window, VK_DELETE.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한📝한다음"), "{ext}");
            assert!(editor.nested_cell_text(reopened, &nested_next).is_err(), "{ext}");
            key(&window, VK_Z.0, true);
            let reopened = save(&window, &mut editor, &path);
            assert_eq!(editor.nested_cell_text(reopened, &nested), Ok("한📝한"), "{ext}");
            assert_eq!(editor.nested_cell_text(reopened, &nested_next), Ok("다음"), "{ext}");
            assert_eq!(editor.cell_paragraph(reopened, next), Ok("다음"), "{ext}");
            println!("{ext}: Unicode runs, document/cell end no-op, direct/nested same-cell paragraph join and save/reopen Undo");
        }
    });
}
