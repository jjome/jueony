use super::*;
use jueony_editor_native::{CellCharacterFormat, CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};

#[test]
fn native_a033_local_cell_fill_round_trip() {
    fn move_to_neighbor(hwnd: HWND) {
        let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        state.preview.borrow_mut().move_table_cell(false);
    }

    fn arm_confirmation(hwnd: HWND) {
        assert_ne!(unsafe { SetTimer(Some(hwnd), 127, 25, Some(drive_bookmark_dialog)) }, 0);
    }

    window_tabs_test::on_worker_desktop("native_a033_local_cell_fill_round_trip", || {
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
        let mut version = table.version;
        for (paragraph, replacement) in [(cell, "Target"), (neighbor, "Adjacent")] {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        let submit = |input, callback| window_tabs_test::drive_single_line_dialog(
            &window, MenuCommand::AgentCellFill, "셀 배경색", Some(input), callback);
        let color = Some([18, 116, 177]);
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = editor.encode_document(version, format).unwrap();
            let initial = editor.open_document(&bytes).unwrap();
            let baseline = editor.page_layout(initial, 0..1).unwrap().pages.remove(0);
            let source = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let before = stamp();
            submit("#12X456", None);
            submit("#1274B1", Some(move_to_neighbor));
            assert_eq!(stamp(), before);
            assert_eq!(state.preview.borrow().notice(), Some("검토하던 셀 또는 문서가 바뀌었습니다."));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            for (input, expected, prior) in [("#1274B1", color, "채우기 없음"), ("채우기 없음", None, "#1274B1")] {
                let before = stamp();
                for approved in [false, true] {
                    REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                    submit(input, Some(arm_confirmation));
                    unsafe { let _ = KillTimer(Some(owner), 127); }
                    assert!(REVIEW_ACTION.take().is_none(), "{ext}/{input}: {:?}", state.preview.borrow().notice());
                    let [_, previous, proposed] = OBSERVED.take().unwrap();
                    let file = if expected.is_some() { format!("source.{ext}") } else { format!("copy-true.{ext}") };
                    assert!(previous.contains("1행 1열") && previous.contains(&file), "{ext}/{input}: {previous:?}");
                    assert!(previous.ends_with(prior) && proposed.ends_with(input));
                    assert_eq!(stamp().revision, before.revision + u64::from(approved));
                }
                let copy = scratch.path().join(format!("copy-{}.{ext}", expected.is_some()));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = editor.open_file(copy).unwrap();
                assert_eq!(editor.cell_fill(saved, cell), Ok(expected));
                assert_eq!(editor.cell_fill(saved, neighbor), Ok(None));
                for target in [cell, neighbor] {
                    assert_eq!(editor.cell_alignment(saved, target), editor.cell_alignment(initial, target));
                    assert_eq!(editor.cell_vertical_alignment(saved, target), editor.cell_vertical_alignment(initial, target));
                    assert_eq!(editor.table_cell_padding(saved, target), editor.table_cell_padding(initial, target));
                    let probe = CellCharacterFormat::TextColor([0; 3]);
                    assert_eq!(editor.cell_character_format(saved, target, probe), editor.cell_character_format(initial, target, probe));
                }
                let page = editor.page_layout(saved, 0..1).unwrap().pages.remove(0);
                assert_eq!(page.table_cells, baseline.table_cells);
                assert_eq!(page.text, baseline.text);
                let expected_paint = expected.map(|color| (baseline.table_cells[0].bounds, color));
                assert_eq!(page.cell_backgrounds, expected_paint.into_iter().collect::<Vec<_>>());
                assert_eq!(state.preview.borrow().page().unwrap().cell_backgrounds, page.cell_backgrounds);
            }
            menu(owner, MenuCommand::Undo);
            let copy = scratch.path().join(format!("one-undo.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let undone = editor.open_file(copy).unwrap();
            assert_eq!(editor.cell_fill(undone, cell), Ok(color));
            assert_eq!(std::fs::read(source).unwrap(), bytes);
        }
    });
}
