use super::*;
use jueony_editor_native::{CellParagraph, DocumentFormat, Paragraph};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, SW_SHOWNOACTIVATE};

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn g132_witnessed_equal_width_nested_split_menu_reopens_both_formats() {
    use jueony_editor_native::{TableSpanEdit, view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, CellViewResolver}};
    use super::window_table_cell_size::tests::rewrite_table_fixture;

    on_test_desktop("G132EqualWidthNestedSplit", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let xml = rewrite_table_fixture(include_bytes!("../tests/fixtures/g132-nested-span.hwpx"), |mut xml| {
            let document = roxmltree::Document::parse(&xml).unwrap();
            let host = document.root_element().children().filter(|node| node.has_tag_name("p")).next().unwrap();
            let nested = host.descendants().find(|node| node.has_tag_name("tbl")
                && node.ancestors().skip(1).any(|parent| parent.has_tag_name("tbl"))).unwrap();
            let mut widths: Vec<_> = nested.descendants().filter(|node| node.has_tag_name("cellSz"))
                .map(|node| node.attribute_node("width").unwrap().range_value()).collect();
            assert_eq!(widths.len(), 4);
            let end = document.root_element().children().filter(|node| node.has_tag_name("p")).last().unwrap().range().end;
            xml.replace_range(host.range().end..end, "");
            widths.sort_by_key(|range| std::cmp::Reverse(range.start));
            for width in widths { xml.replace_range(width, "9000"); }
            xml
        });
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(&xml).unwrap();
        let left = CellCoordinate { row: 0, column: 0 };
        let right = CellCoordinate { row: 0, column: 1 };
        let seed_layout = editor.page_layout(seed, 0..1).unwrap();
        let root = |page: &DocumentPage, marker: &str| page.text.iter().find(|run| run.text == marker).unwrap().bounds;
        let mark = root(&seed_layout.pages[0], "왼쪽");
        let (path, location, _) = editor.cell_view_resolver(seed).unwrap().hit(0,
            mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
        assert_eq!(path.owners().len(), 1);
        assert!(matches!(location, CellViewLocation::Caret { cell, .. } if cell == left));
        let merged = editor.edit_nested_table_span(seed, &path, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
        let parent = CellTablePath::new(path.root(), &[]).unwrap();
        let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
        let stamp = || state.preview.borrow().page_with_version().unwrap().0;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("witnessed.{ext}"));
            let original = editor.encode_document(merged, format).unwrap();
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(hwnd, input.clone());
            let untouched = editor.open_file(input.clone()).unwrap();
            let before = stamp();
            let baseline = state.preview.borrow().page().unwrap().clone();
            assert_eq!(editor.page_layout(untouched, 0..1).unwrap().total_pages, 1);
            assert!(click_run(&mut state.preview.borrow_mut(), "이웃셀"));
            assert!(!state.preview.borrow().can_edit_table_span(true));
            command(MenuCommand::SplitTableCell);
            assert_eq!(stamp(), before);
            assert!(click_run(&mut state.preview.borrow_mut(), "왼쪽"));
            assert!(state.preview.borrow().can_edit_table_span(true));
            command(MenuCommand::SplitTableCell);
            assert_eq!(stamp().revision, before.revision + 1);
            let edited = state.preview.borrow().page().unwrap().clone();
            assert_eq!(root(&edited, "이웃셀"), root(&baseline, "이웃셀"));
            let output = scratch.path().join(format!("split.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            let reopened = editor.page_layout(saved, 0..1).unwrap();
            assert_eq!(reopened.total_pages, 1);
            assert_eq!(reopened.pages[0], edited);
            let resolver = editor.cell_view_resolver(saved).unwrap();
            for (row, column) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let cell = CellCoordinate { row, column };
                let (_, bounds) = resolver.block(&path, cell, cell).unwrap();
                assert_eq!((bounds[0].width * 75.0).round(), 9000.0);
            }
            assert_eq!(resolver.cell_paragraph(&path, left, 0), Some("왼쪽"));
            assert_eq!(resolver.cell_paragraph(&path, left, 1), Some("오른쪽"));
            assert_eq!(resolver.cell_paragraph(&path, right, 0), Some(""));
            assert_eq!(resolver.cell_paragraph(&parent, right, 0), Some("이웃셀"));
            command(MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &baseline);
            let undone = stamp();
            command(MenuCommand::Undo);
            assert_eq!(stamp(), undone);
            command(MenuCommand::Redo);
            assert_eq!(state.preview.borrow().page().unwrap(), &edited);
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn nested_horizontal_span_menus_round_trip_both_formats() {
    use super::window_tabs_test::shortcut;
    use jueony_editor_native::view_preferences::{CellCoordinate, CellTablePath, CellViewLocation, CellViewResolver};

    on_test_desktop("NestedHorizontalSpan", |_| {
        let export = std::env::var_os("JUEONY_G132_HWND_ARTIFACTS").map(std::path::PathBuf::from);
        if let Some(path) = &export {
            assert!(path.is_absolute() && std::fs::read_dir(path).unwrap().next().is_none());
        }
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let source = editor.open_document(include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
        let captioned_source = editor.open_document(include_bytes!("../tests/fixtures/g132-nested-span-parent-caption.hwpx")).unwrap();
        let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
        let version = || state.preview.borrow().page_with_version().unwrap().0;
        let width = |resolver: &jueony_editor_native::view_preferences::EngineCellViewResolver<'_>, path: &CellTablePath, cell| {
            resolver.block(path, cell, cell).unwrap().1[0].width
        };
        let left = CellCoordinate { row: 0, column: 0 };
        let right = CellCoordinate { row: 0, column: 1 };
        for (format, extension, captioned, source) in [
            (DocumentFormat::Hwp, "hwp", false, source),
            (DocumentFormat::Hwpx, "hwpx", false, source),
            (DocumentFormat::Hwp, "hwp", true, captioned_source),
            (DocumentFormat::Hwpx, "hwpx", true, captioned_source),
        ] {
            let input = scratch.path().join(format!("input-{captioned}.{extension}"));
            let merged_file = scratch.path().join(format!("merged-{captioned}.{extension}"));
            let split_file = scratch.path().join(format!("split-{captioned}.{extension}"));
            let bytes = editor.encode_document(source, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let original = editor.open_document(&bytes).unwrap();
            let layout = editor.page_layout(original, 0..1).unwrap();
            let page = &layout.pages[0];
            let style = |page: &DocumentPage| {
                let run = page.text.iter().find(|run| run.text == "오른쪽").unwrap();
                (run.font_family.clone(), run.font_size, run.font_weight, run.font_slant, run.underline)
            };
            let original_style = style(page);
            let original_resolver = editor.cell_view_resolver(original).unwrap();
            let mark = page.text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
            let (path, location, _) = original_resolver.hit(0, mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).unwrap();
            assert_eq!(path.owners().len(), 1);
            assert!(matches!(location, CellViewLocation::Caret { cell, .. } if cell == left));
            let widths = (width(&original_resolver, &path, left), width(&original_resolver, &path, right));
            assert!(widths.0 < widths.1);
            let neighbor = |page: &DocumentPage| {
                let cell = page.text.iter().find(|run| run.text == "별도이웃표").unwrap().bounds;
                cell.width
            };
            let neighbor_width = neighbor(page);
            let caption = |page: &DocumentPage| {
                page.text.iter().find(|run| run.text == "부모표캡션")
                    .map(|run| (run.font_family.clone(), run.font_size, run.font_weight))
            };
            let original_caption = caption(page);
            assert_eq!(original_caption.is_some(), captioned);
            let neighbor_run = page.text.iter().find(|run| run.text == "별도이웃표").unwrap().bounds;
            let (neighbor_owner, neighbor_location, _) = original_resolver.hit(
                0, neighbor_run.x + neighbor_run.width / 2.0,
                neighbor_run.y + neighbor_run.height / 2.0,
            ).unwrap();
            assert!(matches!(neighbor_location, CellViewLocation::Caret { cell, .. } if cell == left));
            assert_ne!(neighbor_owner.root(), path.root());
            assert!(neighbor_owner.owners().is_empty());
            let parent = CellTablePath::new(path.root(), &[]).unwrap();
            let owners = |editor: &jueony_editor_native::Jueony, version| {
                let view = editor.cell_view_resolver(version).unwrap();
                [
                    view.cell_paragraph(&parent, left, 0).unwrap().to_owned(),
                    view.cell_paragraph(&parent, right, 0).unwrap().to_owned(),
                    view.cell_paragraph(&neighbor_owner, left, 0).unwrap().to_owned(),
                ]
            };
            let original_owners = owners(&editor, original);

            state.open_document_path(hwnd, input.clone());
            let before = version();
            if captioned {
                let _ = click_run(&mut state.preview.borrow_mut(), "부모표캡션");
                assert!(!state.preview.borrow().can_edit_table_span(false));
                assert!(!state.preview.borrow().can_edit_table_span(true));
                command(MenuCommand::MergeTableCells);
                command(MenuCommand::SplitTableCell);
                assert_eq!(version(), before);
            }
            assert!(click_run(&mut state.preview.borrow_mut(), "왼쪽"));
            shortcut(state, hwnd, VK_F5.0, false, false);
            shortcut(state, hwnd, VK_DOWN.0, false, false);
            assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 2);
            assert!(!state.preview.borrow().can_edit_table_span(false));
            command(MenuCommand::MergeTableCells);
            assert_eq!(version(), before);
            command(MenuCommand::Undo);
            assert_eq!(version(), before);
            shortcut(state, hwnd, VK_UP.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert!(state.preview.borrow().can_edit_table_span(false));
            command(MenuCommand::MergeTableCells);
            assert_eq!(version().revision, before.revision + 1);
            command(MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), page);
            let undone = version();
            command(MenuCommand::Undo);
            assert_eq!(version(), undone);
            command(MenuCommand::Redo);
            let live_merged = state.preview.borrow().page().unwrap().clone();
            state.preview.borrow_mut().save_new_file(merged_file.clone()).unwrap();

            let merged = editor.open_document(&std::fs::read(&merged_file).unwrap()).unwrap();
            let resolver = editor.cell_view_resolver(merged).unwrap();
            assert!((width(&resolver, &path, left) - widths.0 - widths.1).abs() < 0.1);
            assert!(!resolver.contains_cell(&path, right));
            let layout = editor.page_layout(merged, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert_eq!(layout.pages, [live_merged.clone()], "{format:?} caption={captioned} merge");
            assert!(layout.pages[0].text.iter().any(|run| run.text == "왼쪽"));
            assert_eq!(style(&layout.pages[0]), original_style);
            assert_eq!(caption(&layout.pages[0]), original_caption);

            assert_eq!(owners(&editor, merged), original_owners);
            let positions = |page: &DocumentPage| ["왼쪽", "오른쪽", "다음본문", "별도이웃표"].map(|marker| {
                let run = page.text.iter().find(|run| run.text == marker).unwrap().bounds;
                (run.x, run.y)
            });
            eprintln!("{format:?} caption={captioned} merged live {:?}; reopened {:?}", positions(&live_merged), positions(&layout.pages[0]));

            state.open_document_path(hwnd, merged_file.clone());
            let before = version();
            let saved_merged = std::fs::read(&merged_file).unwrap();
            assert!(click_run(&mut state.preview.borrow_mut(), "별도이웃표"));
            assert!(!state.preview.borrow().can_edit_table_span(true));
            command(MenuCommand::SplitTableCell);
            assert_eq!(version(), before);
            assert!(click_run(&mut state.preview.borrow_mut(), "왼쪽"));
            shortcut(state, hwnd, VK_F5.0, false, false);
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            assert!(!state.preview.borrow().can_edit_table_span(false));
            let before_repeat = state.preview.borrow().page().unwrap().clone();
            command(MenuCommand::MergeTableCells);
            command(MenuCommand::Undo);
            assert_eq!(version(), before);
            assert_eq!(state.preview.borrow().page().unwrap(), &before_repeat);
            assert_eq!(std::fs::read(&merged_file).unwrap(), saved_merged);
            assert!(click_run(&mut state.preview.borrow_mut(), "왼쪽"));
            assert!(state.preview.borrow().can_edit_table_span(true));
            command(MenuCommand::SplitTableCell);
            assert_eq!(version().revision, before.revision + 1);
            command(MenuCommand::Undo);
            assert_eq!(state.preview.borrow().page().unwrap(), &layout.pages[0]);
            let undone = version();
            command(MenuCommand::Undo);
            assert_eq!(version(), undone);
            command(MenuCommand::Redo);
            let live_split = state.preview.borrow().page().unwrap().clone();
            state.preview.borrow_mut().save_new_file(split_file.clone()).unwrap();
            let split = editor.open_document(&std::fs::read(&split_file).unwrap()).unwrap();
            let resolver = editor.cell_view_resolver(split).unwrap();
            assert_eq!((width(&resolver, &path, left), width(&resolver, &path, right)), widths);
            assert_eq!(resolver.cell_paragraph(&path, left, 0), Some("왼쪽"));
            assert_eq!(resolver.cell_paragraph(&path, left, 1), Some("오른쪽"));
            assert_eq!(resolver.cell_paragraph(&path, right, 0), Some(""));
            let layout = editor.page_layout(split, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1);
            assert_eq!(layout.pages, [live_split], "{format:?} caption={captioned} split");
            assert_eq!(style(&layout.pages[0]), original_style);
            assert_eq!(caption(&layout.pages[0]), original_caption);
            assert_eq!(neighbor(&layout.pages[0]), neighbor_width);
            assert_eq!(owners(&editor, split), original_owners);
            for text in ["바깥본문", "이웃셀", "다음본문", "폭기준", "나머지"] {
                assert!(layout.pages[0].text.iter().any(|run| run.text == text));
            }
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
            if let Some(directory) = &export {
                use std::io::Write;
                assert_eq!(std::fs::read(&merged_file).unwrap(), saved_merged);
                for path in [&input, &merged_file, &split_file] {
                    std::fs::OpenOptions::new().write(true).create_new(true)
                        .open(directory.join(path.file_name().unwrap())).unwrap()
                        .write_all(&std::fs::read(path).unwrap()).unwrap();
                }
            }
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn split_table_repeated_headings_are_read_only_on_the_continuation_page() {
    on_test_desktop("SplitTableCellOwner", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let command = |menu: MenuCommand| {
            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
        };
        let input = |text: &str| {
            for unit in text.encode_utf16() {
                unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(unit))), Some(LPARAM(1))) };
            }
        };
        let click_cell = |table, row| super::window_tabs_test::click_owned_table_cell(&window, table, row, 0);
        let verify_zoom = |index| {
            use jueony_editor_native::view_preferences::ViewPreferences;
            let (version, baseline) = {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                assert_eq!(page.index, index);
                assert_eq!(preview.page_count().unwrap(), 2);
                (version, page.clone())
            };
            let a4 = crate::page::Sheet::A4;
            assert!((baseline.size.width - f64::from(a4.width)).abs() < 0.1);
            assert!((baseline.size.height - f64::from(a4.height)).abs() < 0.1);
            assert_eq!(baseline.tables.len(), 1, "page {} has a single table fragment", index + 1);
            assert!(!baseline.text.is_empty(), "page {} has rendered lines", index + 1);
            let (width, height) = state.document_viewport(hwnd).unwrap();
            let mut first_zoom = 0.0;
            for (menu, preference) in [
                (MenuCommand::ActualSize, ViewPreferences::ActualSize),
                (MenuCommand::FitPage, ViewPreferences::FitPage),
                (MenuCommand::ActualSize, ViewPreferences::ActualSize),
            ] {
                command(menu);
                window.draw_initial_frame().unwrap();
                assert!(state.paint_error.get().is_none());
                let view = state.view.get();
                assert_eq!(view.preference(), preference);
                let preview = state.preview.borrow();
                let placement = view.page(width, height, preview.sheet());
                if preference == ViewPreferences::FitPage {
                    assert!(placement.fit && placement.zoom < first_zoom);
                } else {
                    assert!(!placement.fit);
                    assert_eq!(placement.zoom, 1.0);
                    first_zoom = placement.zoom;
                }
                assert_eq!(preview.page_count().unwrap(), 2);
                assert_eq!(preview.page_with_version(), Some((version, &baseline)),
                    "zoom must preserve every document-space line and cell on page {}", index + 1);
            }
            baseline
        };

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("split.{extension}"));
            command(MenuCommand::New);
            command(MenuCommand::FitPage);
            let start = Paragraph { section: 0, index: 0 };
            assert_eq!(state.preview.borrow().page_count().unwrap(), 1);
            input("본문");
            let (_, insertion) = state.preview.borrow().body_insertion().unwrap();
            assert_eq!((insertion.paragraph, insertion.byte), (start, "본문".len()));
            assert!(super::window_tabs_test::new_table_flow::drive_default_width_table_dialog(
                &window, "12", "2", || command(MenuCommand::InsertTable)));
            let created = {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert_eq!((page.index, page.tables.len(), page.table_cells.len()), (0, 1, 24),
                    "{extension}: create a single complete table before adding more body lines");
                page.table_cells[0].table
            };
            assert_eq!(created.anchor, Paragraph { section: 0, index: 1 });
            for (row, marker) in [(0, "첫제목"), (1, "둘째제목"), (11, "마지막자료")] {
                click_cell(created, row);
                let snapshot = {
                    let preview = state.preview.borrow();
                    preview.text_snapshot().unwrap().paragraph
                };
                assert_eq!(snapshot, jueony_editor_native::DocumentSourceLocation::Cell(
                    CellParagraph { table: created, row, column: 0, paragraph: 0 }));
                input(marker);
            }
            {
                use jueony_editor_native::{TablePageBreak, TablePagination};
                let mut preview = state.preview.borrow_mut();
                let (target, current) = preview.table_pagination_target().unwrap();
                assert_eq!(current, TablePagination {
                    page_break: TablePageBreak::None, header_rows: 0, repeat_header: false,
                });
                assert!(preview.apply_table_pagination(target, TablePagination {
                    page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true,
                }).unwrap());
                assert!(click_run(&mut preview, "본문"));
                assert!(preview.move_body_paragraph_edge(false).is_some());
                let (_, caret) = preview.body_insertion().unwrap();
                assert_eq!((caret.paragraph, caret.byte), (start, 0));
                state.sync_active_tsf(&mut preview);
            }
            for index in 1..=35 {
                input("본문\r");
                let (_, caret) = state.preview.borrow().body_insertion().unwrap();
                assert_eq!((caret.paragraph, caret.byte), (Paragraph { section: 0, index }, 0));
            }
            {
                let mut preview = state.preview.borrow_mut();
                assert_eq!(preview.page_count().unwrap(), 2);
                preview.save_new_file(path.clone()).unwrap();
                preview.open_file(path.clone()).unwrap();
                assert_eq!(preview.preferred_format(), format);
                state.sync_active_tsf(&mut preview);
            }
            let original = std::fs::read(&path).unwrap();
            let first = verify_zoom(0);
            let owner = first.table_cells.iter().find(|cell| (cell.row, cell.column) == (0, 0)).unwrap().table;
            assert_eq!(owner.anchor, Paragraph { section: 0, index: 36 });
            assert_eq!(owner.control, created.control, "{extension}: body input must preserve the table control slot");
            {
                let mut preview = state.preview.borrow_mut();
                assert!(click_run(&mut preview, "첫제목"));
                assert_eq!(preview.text_snapshot().unwrap().text, "첫제목");
            }
            command(MenuCommand::NextPage);
            let continuation = verify_zoom(1);
            assert!(continuation.table_cells.iter().any(|cell|
                cell.table == owner && (cell.row, cell.column) == (11, 0)));
            assert!(continuation.table_cells.iter().all(|cell| cell.table == owner && cell.row >= 2),
                "{extension}: next-page cells must retain their exact source table and exclude duplicate heading owners");
            command(MenuCommand::FitPage);
            {
                let mut preview = state.preview.borrow_mut();
                let before = preview.page_with_version().unwrap().0;
                assert!(!click_run(&mut preview, "첫제목"), "repeated heading must not own a caret");
                assert!(!click_run(&mut preview, "둘째제목"), "second repeated heading must not own a caret");
                assert_eq!(preview.page_with_version().unwrap().0, before);
                assert_eq!(preview.page().unwrap().index, 1);
                assert!(click_run(&mut preview, "마지막자료"), "complete continuation cell must own its caret");
                assert_eq!(preview.text_snapshot().unwrap().text, "마지막자료");
                assert!(preview.toggle_cell_block());
                let last_cell = preview.cell_view_overlay().1.to_vec();
                assert_eq!(last_cell.len(), 1);
                preview.move_cell_view(0, -10);
                assert_eq!(preview.cell_view_overlay().1, last_cell);
                assert!(preview.toggle_cell_block());
                assert_eq!(preview.text_snapshot().unwrap().text, "마지막자료");
                state.sync_active_tsf(&mut preview);
            }
            click_cell(owner, 11);
            let before = {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.paragraph, jueony_editor_native::DocumentSourceLocation::Cell(
                    CellParagraph { table: owner, row: 11, column: 0, paragraph: 0 }));
                assert_eq!(snapshot.text, "마지막자료");
                snapshot.version
            };
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('Z' as usize)), None) };
            let edited = state.preview.borrow().document_version();
            assert_eq!(edited.revision, before.revision + 1, "{extension}: one continuation cell edit");
            let changed = state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            assert_eq!(changed.replace('Z', ""), "마지막자료");
            assert_eq!(changed.matches('Z').count(), 1);

            let mut editor = jueony_editor_native::open();
            for (menu, phase, expected) in [
                (MenuCommand::Undo, "undo", "마지막자료"),
                (MenuCommand::Redo, "redo", changed.as_str()),
            ] {
                let revision = state.preview.borrow().document_version().revision;
                command(menu);
                assert_eq!(state.preview.borrow().document_version().revision, revision + 1);
                let live = verify_zoom(1);
                assert_eq!(live.tables, continuation.tables);
                assert_eq!(live.table_cells, continuation.table_cells);
                assert_eq!(live.text == continuation.text, menu == MenuCommand::Undo,
                    "{extension}/{phase}: continuation lines restore or replay the edit");

                let output = scratch.path().join(format!("{phase}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let version = editor.open_file(output).unwrap();
                let table = editor.tables(version, Paragraph { section: 0, index: 36 }).unwrap()[0];
                assert_eq!(table, owner);
                let cell = |row| CellParagraph { table, row, column: 0, paragraph: 0 };
                assert_eq!(editor.cell_paragraph(version, cell(0)).unwrap(), "첫제목");
                assert_eq!(editor.cell_paragraph(version, cell(1)).unwrap(), "둘째제목");
                assert_eq!(editor.cell_paragraph(version, cell(11)).unwrap(), expected);
                let layout = editor.page_layout(version, 0..2).unwrap();
                assert_eq!(layout.total_pages, 2);
                let [saved_first, saved_second] = layout.pages.as_slice() else { panic!("both A4 pages"); };
                for (saved, onscreen) in [(saved_first, &first), (saved_second, &live)] {
                    assert_eq!(saved.index, onscreen.index);
                    assert_eq!(saved.size, onscreen.size);
                    assert_eq!(saved.tables, onscreen.tables);
                    assert_eq!(saved.table_cells, onscreen.table_cells);
                }
                assert_eq!(saved_first.text, first.text, "{extension}/{phase}: first-page lines");
                assert_eq!(saved_second.text, live.text, "{extension}/{phase}: continuation lines");
                assert_eq!(std::fs::read(&path).unwrap(), original);
            }
            println!("{extension}: native New and Create Table, natural A4 split, two-page zoom, continuation edit plus Undo/Redo and saved geometry");
        }
        crate::profile_directory::MACRO_TEST_PROFILE.take();
    });
}

fn click_run(preview: &mut Preview, marker: &str) -> bool {
    let bounds = preview.page().unwrap().text.iter().find(|run| run.text == marker).unwrap().bounds;
    preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some()
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn merged_header_copy_cannot_select_its_source_or_consume_undo() {
    on_test_desktop("SplitMergedHeading", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let fixture = editor.open_document(include_bytes!("../tests/fixtures/split-merged-heading.hwpx")).unwrap();

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("merged-header.{extension}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let original = editor.open_document(&bytes).unwrap();
            let normalized = editor.encode_document(original, format).unwrap();
            let before = {
                state.open_document_path(hwnd, input.clone());
                let mut preview = state.preview.borrow_mut();
                assert_eq!(preview.page_count().unwrap(), 2);
                assert!(preview.page().unwrap().merged_cells.iter().any(|cell| cell.row == 0 && cell.column == 0));
                assert!(click_run(&mut preview, "병합제목"), "the source can be selected as a merged cell");
                assert!(!preview.cell_has_focus(), "the merged heading must not become a plain text cell");

                assert!(preview.browse_page(PageDirection::Next).unwrap());
                let page = preview.page().unwrap();
                let repeated = page.text.iter().find(|run| run.text == "병합제목").unwrap().bounds;
                assert!(!page.merged_cells.iter().any(|cell| cell.row == 0));
                let resolver = editor.cell_view_resolver(original).unwrap();
                let hit = resolver.hit(1, repeated.x + repeated.width / 2.0, repeated.y + repeated.height / 2.0);
                assert!(hit.is_none(), "an alternate hit route must reject the copy");
                let before = preview.page_with_version().unwrap().0;
                assert!(!click_run(&mut preview, "병합제목"));
                assert!(!preview.can_edit_table_span(true));
                preview.edit_table_span(true);
                assert_eq!(preview.page_with_version().unwrap().0, before);
                assert!(click_run(&mut preview, "마지막자료"));
                state.sync_active_tsf(&mut preview);
                before
            };
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('Z' as usize)), None) };

            let undo_path = scratch.path().join(format!("merged-undo.{extension}"));
            let result_path = scratch.path().join(format!("merged-edit.{extension}"));
            {
                let mut preview = state.preview.borrow_mut();
                let edited = preview.page_with_version().unwrap().0;
                assert_eq!(edited.revision, before.revision + 1);
                preview.restore_history(false);
                assert_eq!(preview.page_with_version().unwrap().0.revision, edited.revision + 1);
                let undone = preview.page_with_version().unwrap().0;
                preview.restore_history(false);
                assert_eq!(preview.page_with_version().unwrap().0, undone);
                preview.save_new_file(undo_path.clone()).unwrap();
                assert_eq!(std::fs::read(undo_path).unwrap(), normalized);
                preview.restore_history(true);
                assert_eq!(preview.page_with_version().unwrap().0.revision, edited.revision + 2);
                preview.save_new_file(result_path.clone()).unwrap();
            }
            let reopened = editor.open_document(&std::fs::read(result_path).unwrap()).unwrap();
            let layout = editor.page_layout(reopened, 0..2).unwrap();
            let table = editor.tables(reopened, Paragraph { section: 0, index: 36 }).unwrap()[0];
            assert!(layout.pages[0].merged_cells.iter().any(|cell| cell.table == table && cell.row == 0));
            assert!(layout.pages[1].text.iter().any(|run| run.text == "병합제목"));
            assert!(!layout.pages[1].merged_cells.iter().any(|cell| cell.row == 0));
            let cell = CellParagraph { table, row: 11, column: 0, paragraph: 0 };
            let changed = editor.cell_paragraph(reopened, cell).unwrap();
            assert_eq!(changed.replace('Z', ""), "마지막자료");
            assert_eq!(changed.matches('Z').count(), 1);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn nested_header_copy_rejects_focus_and_blocks_unsupported_formula_fill() {
    on_test_desktop("SplitNestedHeading", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let fixture_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/split-nested-heading.hwpx");
        let fixture = editor.open_document(&std::fs::read(fixture_path).unwrap()).unwrap();

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let input = scratch.path().join(format!("nested.{extension}"));
            let bytes = editor.encode_document(fixture, format).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            let original = editor.open_document(&bytes).unwrap();
            let normalized = editor.encode_document(original, format).unwrap();
            let resolver = editor.cell_view_resolver(original).unwrap();
            state.open_document_path(hwnd, input.clone());
            let (before, nested_offset) = {
                let mut preview = state.preview.borrow_mut();
                assert_eq!(preview.page_count().unwrap(), 2);
                let page = preview.page().unwrap();
                let outer = page.text.iter().find(|run| run.text == "상위제목").unwrap().bounds;
                let inner = page.text.iter().find(|run| run.text == "중첩제목").unwrap().bounds;
                let nested_offset = (inner.x + inner.width / 2.0 - outer.x, inner.y + inner.height / 2.0 - outer.y);
                assert!(click_run(&mut preview, "중첩제목"), "original nested cell must accept focus");
                assert!(preview.cell_view_active());
                drop(preview);
                unsafe { SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_F5.0 as usize)), None) };
                assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 1);
                unsafe { SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(VK_F5.0 as usize)), None) };
                let mut preview = state.preview.borrow_mut();
                state.sync_active_tsf(&mut preview);
                (preview.page_with_version().unwrap().0, nested_offset)
            };
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('Z' as usize)), None) };

            let result = scratch.path().join(format!("nested-formula.{extension}"));
            {
                let mut preview = state.preview.borrow_mut();
                assert_eq!(preview.page_with_version().unwrap().0, before);
                assert!(preview.browse_page(PageDirection::Next).unwrap());
                let page = preview.page().unwrap();
                let repeated = page.text.iter().find(|run| run.text == "상위제목").unwrap().bounds;
                // The engine repeats the outer text and omits embedded controls.
                // Probe the nested cell's corresponding point in that header.
                assert!(!page.text.iter().any(|run| run.text == "중첩제목"));
                let (x, y) = (repeated.x + nested_offset.0, repeated.y + nested_offset.1);
                assert!(resolver.hit(1, x, y).is_none());
                assert!(preview.begin_text_drag(x, y).is_none());
                assert!(!preview.toggle_cell_block());
                assert!(preview.formula_fill_target().is_none());
                preview.restore_history(false);
                assert_eq!(preview.page_with_version().unwrap().0, before);

                let bounds = preview.page().unwrap().table_cells.iter()
                    .find(|cell| (cell.row, cell.column) == (10, 1)).unwrap().bounds;
                preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
                assert!(preview.toggle_cell_block());
                preview.move_cell_view(0, 1);
                assert_eq!(preview.cell_view_overlay().1.len(), 2);
                let target = preview.formula_fill_target().unwrap();
                let template = "=A11+$A$11";
                let unsupported = jueony_editor_native::DocumentError::Unsupported;
                assert_eq!(preview.preview_formula_fill(target, template), Err(unsupported));
                assert_eq!(preview.apply_formula_fill(target, template, "2셀  =A11+A11 → =A12+A11"),
                    Err(unsupported));
                assert_eq!(preview.page_with_version().unwrap().0, before);
                preview.restore_history(false);
                preview.restore_history(true);
                assert_eq!(preview.page_with_version().unwrap().0, before);
                preview.save_new_file(result.clone()).unwrap();
            }
            let saved = std::fs::read(result).unwrap();
            assert_eq!(saved, normalized);
            let table = editor.tables(original, Paragraph { section: 0, index: 36 }).unwrap()[0];
            let request = jueony_editor_native::TableFormulaFill {
                first: CellParagraph { table, row: 10, column: 1, paragraph: 0 },
                through: (11, 1),
                template: "=A11+$A$11",
                precision: jueony_editor_native::TablePrecision::TwoDecimals,
                group_thousands: false,
            };
            assert_eq!(editor.fill_table_formulas(original, request),
                Err(jueony_editor_native::DocumentError::Unsupported));
            assert_eq!(editor.encode_document(original, format).unwrap(), normalized);
            let reopened = editor.open_document(&saved).unwrap();
            let layout = editor.page_layout(reopened, 0..2).unwrap();
            assert_eq!(layout.pages.len(), 2);
            for page in &layout.pages {
                assert!(page.text.iter().any(|run| run.text == "상위제목"));
            }
            assert!(layout.pages[0].text.iter().any(|run| run.text == "중첩제목"));
            assert!(!layout.pages[1].text.iter().any(|run| run.text == "중첩제목"));
            for value in ["4.00", "6.00"] {
                assert!(!layout.pages[1].text.iter().any(|run| run.text == value));
            }
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    });
}
