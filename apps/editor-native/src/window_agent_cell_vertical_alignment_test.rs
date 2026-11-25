use super::*;
use jueony_editor_native::{CellParagraph, CellTextRange, CellVerticalAlignment, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};

#[test]
fn native_a033_local_cell_vertical_alignment() {
    window_tabs_test::on_worker_desktop("native_a033_local_cell_vertical_alignment", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let table = editor.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let (width, _) = editor.table_cell_size(table.version, cell).unwrap();
        let mut version = editor.set_table_cell_size(table.version, cell, (width, PageLength(5000))).unwrap();
        for (paragraph, replacement) in [(cell, "Target"), (neighbor, "Adjacent")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let encoded = editor.encode_document(version, format).unwrap();
            let mut source_reader = jueony_editor_native::open();
            let initial = source_reader.open_document(&encoded).unwrap();
            let original_alignment = source_reader.cell_vertical_alignment(initial, cell).unwrap();
            let baseline = source_reader.page_layout(initial, 0..1).unwrap().pages.remove(0);
            let mut levels = Vec::new();
            let options = [
                ("위", CellVerticalAlignment::Top), ("가운데", CellVerticalAlignment::Center),
                ("아래", CellVerticalAlignment::Bottom),
            ];
            for (index, (choice, alignment)) in options.into_iter().enumerate() {
                // Seed a different alignment so each menu choice performs an edit.
                let other = if original_alignment == alignment {
                    let other = options[(index + 1) % options.len()].1;
                    let changed = source_reader.set_cell_vertical_alignment(initial, cell, other).unwrap();
                    source_reader.encode_document(changed, format).unwrap()
                } else {
                    encoded.clone()
                };
                let original = source_reader.open_document(&other).unwrap();
                let source = scratch.path().join(format!("src-{index}.{ext}"));
                std::fs::write(&source, &other).unwrap();
                assert!(state.create_document_tab(owner, Some(source.clone())));
                window_tabs_test::click_table_cell(&window, 0, 0, false);
                let before = state.preview.borrow().page_with_version().unwrap().0;
                for approved in [false, true] {
                    REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                    window_tabs_test::drive_single_line_dialog(&window, MenuCommand::AgentCellVerticalAlignment,
                        "셀 세로 정렬", Some(choice), None);
                    unsafe { let _ = KillTimer(Some(owner), 127); }
                    assert!(REVIEW_ACTION.take().is_none(), "{ext}/{choice}: {:?}", state.preview.borrow().notice());
                    let [_, previous, proposed] = OBSERVED.take().unwrap();
                    assert!(previous.contains("1행 1열") && previous.contains(&format!("src-{index}.{ext}")));
                    assert!(proposed.ends_with(choice));
                    assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, before.revision + u64::from(approved));
                }
                for edited in [true, false] {
                    if !edited { menu(owner, MenuCommand::Undo); }
                    let copy = scratch.path().join(format!("copy-{index}-{edited}.{ext}"));
                    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                    let saved = source_reader.open_file(copy).unwrap();
                    let expected = if edited { Ok(alignment) } else { source_reader.cell_vertical_alignment(original, cell) };
                    assert_eq!(source_reader.cell_vertical_alignment(saved, cell), expected);
                    assert_eq!(source_reader.cell_vertical_alignment(saved, neighbor), source_reader.cell_vertical_alignment(original, neighbor));
                    assert_eq!(source_reader.cell_alignment(saved, cell), source_reader.cell_alignment(original, cell));
                    let page = source_reader.page_layout(saved, 0..1).unwrap().pages.remove(0);
                    assert_eq!(page.table_cells, baseline.table_cells);
                    let text = page.text.iter().find(|run| run.text == "Target").unwrap();
                    assert_eq!(text.bounds.x, baseline.text.iter().find(|run| run.text == "Target").unwrap().bounds.x);
                    assert_eq!(page.text.iter().find(|run| run.text == "Adjacent"), baseline.text.iter().find(|run| run.text == "Adjacent"));
                    if edited { levels.push(text.baseline_y); }
                }
                let undone = state.preview.borrow().page_with_version().unwrap().0;
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(undone));
                assert_eq!(std::fs::read(source).unwrap(), other);
            }
            assert!(levels.windows(2).all(|pair| pair[0] < pair[1]), "{ext}: {levels:?}");
        }
    });
}
