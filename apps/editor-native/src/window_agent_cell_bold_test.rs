use super::*;
use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, Paragraph, ReplaceCellText, TextPosition};

#[test]
fn native_a033_local_cell_bold_menu_round_trip() {
    window_tabs_test::on_worker_desktop("native_a033_local_cell_bold_menu_round_trip", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let table = seed.insert_table_with_width(blank, at, 2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let mut version = table.version;
        for (paragraph, replacement) in [(cell, "한🙂"), (neighbor, "이웃")] {
            version = seed.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(version, format).unwrap();
            let source = scratch.path().join(format!("source.{ext}"));
            std::fs::write(&source, &original).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let before = state.preview.borrow().page_with_version().unwrap().0;
            for approved in [false, true] {
                REVIEW_ACTION.set(Some((approved, Instant::now() + Duration::from_secs(5))));
                assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
                menu(owner, MenuCommand::AgentCellBold);
                unsafe { let _ = KillTimer(Some(owner), 127); }
                assert!(REVIEW_ACTION.take().is_none(), "{ext}: {:?}", state.preview.borrow().notice());
                let [_, previous, proposed] = OBSERVED.take().unwrap();
                assert!(previous.contains("1행 1열") && previous.ends_with("보통"));
                assert!(proposed.ends_with("굵게"));
                let revision = state.preview.borrow().page_with_version().unwrap().0.revision;
                assert_eq!(revision, before.revision + u64::from(approved));
            }
            let mut reader = jueony_editor_native::open();
            for (step, bold) in [("edited", true), ("undo", false)] {
                if !bold { menu(owner, MenuCommand::Undo); }
                let copy = scratch.path().join(format!("{step}.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = reader.open_file(copy).unwrap();
                assert_eq!(reader.cell_bold(saved, cell), Ok(bold));
                assert_eq!(reader.cell_bold(saved, neighbor), Ok(false));
                assert_eq!(reader.cell_paragraph(saved, cell), Ok("한🙂"));
                assert_eq!(reader.cell_paragraph(saved, neighbor), Ok("이웃"));
            }
            let undone = state.preview.borrow().page_with_version().unwrap().0;
            menu(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(undone));
            assert_eq!(std::fs::read(source).unwrap(), original);
        }
    });
}
