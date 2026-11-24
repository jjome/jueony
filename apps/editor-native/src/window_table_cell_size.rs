use super::*;
use crate::page_setup_dialog::{format_mm, parse_mm};
use jueony_editor_native::PageLength;

const TITLE: &str = "표·셀 크기";

impl WindowState {
    pub(super) fn run_table_cell_size(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let captured = self.preview.borrow().table_cell_size_target();
        let Some((target, original)) = captured else {
            return self.set_notice(hwnd, "크기를 바꿀 일반 본문 표의 셀 하나를 선택하세요.");
        };
        let initial = format!("{}, {}", format_mm(original.0), format_mm(original.1));
        self.file_prompt.set(true);
        let edited = crate::story_dialog::edit_single_line(
            hwnd, TITLE, "선택 셀의 열 너비, 행 높이 (mm)", &initial,
        );
        self.file_prompt.set(false);
        let edited = match edited {
            Ok(Some(edited)) => edited,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "표 크기 창을 열었을 때의 대상이 변경되었습니다.");
        }
        let Some(size) = parse_size(&edited) else {
            return self.set_notice(hwnd, "열 너비와 행 높이(mm)를 쉼표로 구분해 입력하세요.");
        };
        self.run_edit_key(hwnd, |preview| match preview.apply_table_cell_size(target, size) {
            Ok(true) => preview.show_notice("열 너비와 행 높이를 적용했습니다."),
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => preview.show_notice("표 크기 창을 열었을 때의 대상이 변경되었습니다."),
            Err(_) => preview.show_notice("이 표에 요청한 크기를 적용할 수 없습니다."),
        });
    }
}

fn parse_size(value: &str) -> Option<(PageLength, PageLength)> {
    let (width, height) = value.split_once(',')?;
    Some((parse_mm(width)?, parse_mm(height)?))
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::window_tabs_test::{click_table_cell, edit_menu_enabled, shortcut};
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetDlgItem, GetWindowTextW, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW, SW_SHOWNOACTIVATE,
    };

    #[derive(Debug)]
    enum Action {
        Cancel,
        Unchanged((PageLength, PageLength)),
        Input(String),
        Apply,
        MoveSelection,
        EditAndUndo,
        ReplaceEditor,
        SwitchTab(PathBuf),
    }

    thread_local! {
        static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn submit(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), w!("표·셀 크기")) }) else { return; };
        let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return; };
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let action = ACTION.with_borrow_mut(Option::take).unwrap();
        let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
        let command = match action {
            Action::Cancel => {
                assert!(unsafe { SetDlgItemTextW(dialog, 610, w!("40, 9")) }.is_ok());
                IDCANCEL
            }
            Action::Unchanged(size) => {
                let mut units = [0; 64];
                let len = unsafe { GetWindowTextW(edit, &mut units) };
                assert_eq!(parse_size(&String::from_utf16_lossy(&units[..len as usize])), Some(size));
                IDOK
            }
            Action::Input(text) => {
                let units: Vec<_> = text.encode_utf16().chain([0]).collect();
                assert!(unsafe { SetDlgItemTextW(dialog, 610, PCWSTR(units.as_ptr())) }.is_ok());
                IDOK
            }
            action => {
                assert!(unsafe { SetDlgItemTextW(dialog, 610, w!("40, 9")) }.is_ok());
                match action {
                    Action::MoveSelection => {
                        let mut preview = state.preview.borrow_mut();
                        preview.move_cell_view(1, 0);
                        assert!(preview.table_cell_size_target().is_none());
                    }
                    Action::EditAndUndo => {
                        assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                        state.preview.borrow_mut().restore_history(false);
                        select_marker(&mut state.preview.borrow_mut());
                    }
                    Action::ReplaceEditor => {
                        let input = state.preview.borrow().file_path().unwrap().to_path_buf();
                        let prior = state.preview.borrow().page_with_version().unwrap().0;
                        let mut next = Preview::new().unwrap();
                        next.open_file(input).unwrap();
                        select_marker(&mut next);
                        assert_eq!(next.page_with_version().unwrap().0, prior);
                        state.preview.replace(next);
                    }
                    Action::SwitchTab(input) => assert!(state.create_document_tab(owner, Some(input))),
                    _ => {}
                }
                IDOK
            }
        };
        let _ = unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
    }

    fn select_marker(preview: &mut Preview) {
        let bounds = preview.page().unwrap().text.iter().find(|run| run.text == "선택").unwrap().bounds;
        preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
    }

    fn command(hwnd: HWND, command: MenuCommand) {
        let _ = unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
    }

    fn open_dialog(window: &Window, action: Action) {
        ACTION.replace(Some(action));
        let hwnd = window.hwnd;
        assert_ne!(unsafe { SetTimer(Some(hwnd), 246, 20, Some(submit)) }, 0);
        command(hwnd, MenuCommand::TableCellSize);
        let _ = unsafe { KillTimer(Some(hwnd), 246) };
        assert!(ACTION.with_borrow(Option::is_none), "pending {:?}, notice {:?}",
            ACTION.with_borrow(|pending| format!("{pending:?}")), window.state.preview.borrow().notice());
    }

    // G050's exact-height fixture has a common height equal to the sum of its declared rows.
    fn match_table_height_to_rows(bytes: &[u8], height: u32) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
        let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let options = SimpleFileOptions::default().compression_method(entry.compression());
            output.start_file(&name, options).unwrap();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            if name == "Contents/section0.xml" {
                let mut xml = String::from_utf8(data).unwrap();
                let table = xml.find("<hp:tbl ").unwrap();
                let size = table + xml[table..].find("<hp:sz ").unwrap();
                let start = size + xml[size..].find(" height=\"").unwrap() + " height=\"".len();
                let end = start + xml[start..].find('"').unwrap();
                xml.replace_range(start..end, &height.to_string());
                data = xml.into_bytes();
            }
            output.write_all(&data).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn native_hwpx_table_size_axes_match_saved_model_and_rendered_cells() {
        on_test_desktop("HwpxTableAxes", |_| {
            let mut editor = jueony_editor_native::open();
            let anchor = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let mut seed = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(24003),
            ).unwrap().version;
            let table = editor.tables(seed, anchor).unwrap()[0];
            let coordinates = [(0, 0, "선택"), (0, 1, "오른쪽"), (1, 0, "아래"), (1, 1, "이웃")];
            for (row, column, replacement) in coordinates {
                let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                seed = editor.replace_cell_text(ReplaceCellText {
                    version: seed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join("source.hwpx");
            let total_height = (0..2).map(|row| {
                editor.table_cell_size(seed, CellParagraph { table, row, column: 0, paragraph: 0 }).unwrap().1.0
            }).sum();
            let bytes = match_table_height_to_rows(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), total_height);
            std::fs::write(&source, &bytes).unwrap();
            let merged = editor.edit_table_span(seed, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
            let merged_bytes = editor.encode_document(merged, DocumentFormat::Hwpx).unwrap();
            let merged_path = scratch.path().join("merged.hwpx");
            std::fs::write(&merged_path, &merged_bytes).unwrap();
            let baseline = editor.open_document(&bytes).unwrap();
            let table = editor.tables(baseline, anchor).unwrap()[0];
            let cells = coordinates.map(|(row, column, _)| CellParagraph { table, row, column, paragraph: 0 });
            let original_model = cells.map(|cell| editor.table_cell_size(baseline, cell).unwrap());

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            state.open_document_path(hwnd, source.clone());
            click_table_cell(&window, 0, 0, false);
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let live_bounds = || state.preview.borrow().page().unwrap().table_cells.clone();
            let original_version = version();
            let original_bounds = live_bounds();
            for invalid in ["40", "40.1251, 40", "-40, 40", "40, 0", "999, 40", "40, 999"] {
                open_dialog(&window, Action::Input(invalid.into()));
                assert_eq!(version(), original_version, "{invalid}");
                assert_eq!(live_bounds(), original_bounds, "{invalid}");
            }
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), original_version);

            let (initial_width, initial_height) = original_model[0];
            for (name, input, width, height) in [
                ("width", format!("40.125, {}", format_mm(initial_height)), PageLength(11374), initial_height),
                ("height", format!("{}, 40", format_mm(initial_width)), initial_width, PageLength(11339)),
                ("height-fractional", format!("{}, 31.125", format_mm(initial_width)), initial_width, PageLength(8823)),
            ] {
                state.open_document_path(hwnd, source.clone());
                click_table_cell(&window, 0, 0, false);
                let before = version();
                open_dialog(&window, Action::Input(input));
                assert_eq!(version().revision, before.revision + 1, "{name}: {:?}", state.preview.borrow().notice());
                let applied = live_bounds();
                assert_ne!(applied, original_bounds);
                command(hwnd, MenuCommand::Undo);
                let undone = version();
                assert_eq!(live_bounds(), original_bounds);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), undone);
                command(hwnd, MenuCommand::Redo);
                assert_eq!(live_bounds(), applied);

                let output = scratch.path().join(format!("{name}.hwpx"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = editor.open_file(output).unwrap();
                let saved_table = editor.tables(saved, anchor).unwrap()[0];
                let layout = editor.page_layout(saved, 0..1).unwrap();
                let reopened = &layout.pages[0].table_cells;
                assert_eq!(*reopened, applied);
                for (index, (row, column, content)) in coordinates.into_iter().enumerate() {
                    let addr = CellParagraph { table: saved_table, row, column, paragraph: 0 };
                    let expected = (if column == 0 { width } else { original_model[index].0 },
                        if row == 0 { height } else { original_model[index].1 });
                    assert_eq!(editor.table_cell_size(saved, addr), Ok(expected));
                    assert_eq!(editor.cell_paragraph(saved, addr), Ok(content));
                    let bounds = reopened.iter().find(|cell| (cell.row, cell.column) == (row, column)).unwrap().bounds;
                    let before = original_bounds.iter().find(|cell| (cell.row, cell.column) == (row, column)).unwrap().bounds;
                    const DIP_PER_HWP_UNIT: f64 = 96.0 / 7200.0;
                    let expected_width = if name == "width" && column == 0 { f64::from(width.0) * DIP_PER_HWP_UNIT } else { before.width };
                    let expected_height = if name != "width" && row == 0 { f64::from(height.0) * DIP_PER_HWP_UNIT } else { before.height };
                    assert!((bounds.width - expected_width).abs() < 0.05, "{name} ({row}, {column}): width {} vs {expected_width}", bounds.width);
                    assert!((bounds.height - expected_height).abs() < 0.05, "{name} ({row}, {column}): height {} vs {expected_height}", bounds.height);
                }
                println!("{name}: model ({}, {}), live/reopened geometry and other axes match", width.0, height.0);
            }
            state.open_document_path(hwnd, merged_path.clone());
            click_table_cell(&window, 1, 0, false);
            let merged_version = version();
            let before = live_bounds();
            assert!(!edit_menu_enabled(hwnd, MenuCommand::TableCellSize));
            command(hwnd, MenuCommand::TableCellSize);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), merged_version);
            assert_eq!(live_bounds(), before);
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            assert_eq!(std::fs::read(merged_path).unwrap(), merged_bytes);
        });
    }

    #[test]
    #[ignore = "requires permission to create an inactive Win32 desktop"]
    fn native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats() {
        on_test_desktop("TableCellSize", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let mut source = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(24003),
            ).unwrap().version;
            let table = editor.tables(source, anchor).unwrap()[0];
            let entries = [(0, 0, "선택"), (1, 0, "같은 열"), (0, 1, "같은 행"), (1, 1, "이웃")];
            for (row, column, replacement) in entries {
                let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                source = editor.replace_cell_text(ReplaceCellText {
                    version: source, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("source.{ext}"));
                let other = scratch.path().join(format!("other.{ext}"));
                let output = scratch.path().join(format!("result.{ext}"));
                let bytes = editor.encode_document(source, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                std::fs::write(&other, &bytes).unwrap();

                let version = || state.preview.borrow().page_with_version().unwrap().0;
                let editor_size = |editor: &jueony_editor_native::Jueony, version, row, column| {
                    let table = editor.tables(version, anchor).unwrap()[0];
                    editor.table_cell_size(version, CellParagraph { table, row, column, paragraph: 0 }).unwrap()
                };
                assert!(state.create_document_tab(hwnd, Some(input.clone())));
                select_marker(&mut state.preview.borrow_mut());
                let original = version();
                let selected_size = || state.preview.borrow().table_cell_size_target().unwrap().1;
                let initial = selected_size();
                let baseline = editor.open_document(&bytes).unwrap();
                let before_sizes = entries.map(|(row, column, _)| editor_size(&editor, baseline, row, column));
                assert_eq!(initial, before_sizes[0]);
                assert!(before_sizes[0].0 != parse_mm("40").unwrap());
                for action in [Action::Cancel, Action::Unchanged(initial)] {
                    open_dialog(&window, action);
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), original);
                    assert_eq!(selected_size(), initial);
                }

                open_dialog(&window, Action::ReplaceEditor);
                let notice = || state.preview.borrow().notice().map(str::to_owned);
                let stale = Some("표 크기 창을 열었을 때의 대상이 변경되었습니다.".to_owned());
                assert_eq!(notice(), stale);
                assert_eq!(version(), original);
                assert_eq!(selected_size(), initial);
                shortcut(state, hwnd, VK_F5.0, false, false);
                open_dialog(&window, Action::MoveSelection);
                assert_eq!(notice(), stale);
                assert_eq!(version(), original);
                select_marker(&mut state.preview.borrow_mut());
                open_dialog(&window, Action::EditAndUndo);
                assert_eq!(notice(), stale);
                assert_eq!(version().revision, original.revision + 2);
                assert_eq!(selected_size(), initial);
                command(hwnd, MenuCommand::Redo);
                assert_eq!(version().revision, original.revision + 3);
                command(hwnd, MenuCommand::Undo);
                click_table_cell(&window, 0, 0, false);
                let tab = state.active_document_tab();
                open_dialog(&window, Action::SwitchTab(other.clone()));
                assert_eq!(notice(), stale);
                assert_ne!(state.active_document_tab(), tab);
                let other_version = version();
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), other_version);
                click_table_cell(&window, 0, 0, false);
                assert_eq!(selected_size(), initial);

                state.open_document_path(hwnd, input.clone());
                click_table_cell(&window, 0, 0, false);
                let before = version();
                open_dialog(&window, Action::Apply);
                assert_eq!(version().revision, before.revision + 1, "{ext}: {:?}", notice());
                let applied = (PageLength(11339), PageLength(2551));
                assert_eq!(selected_size(), applied);
                command(hwnd, MenuCommand::Undo);
                let undone = version();
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), undone);
                click_table_cell(&window, 0, 0, false);
                assert_eq!(selected_size(), initial);
                command(hwnd, MenuCommand::Redo);
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                for ((row, column, expected), (width, height)) in entries.into_iter().zip(before_sizes) {
                    let table = editor.tables(reopened, anchor).unwrap()[0];
                    assert_eq!(editor.cell_paragraph(reopened, CellParagraph { table, row, column, paragraph: 0 }).unwrap(), expected);
                    assert_eq!(editor_size(&editor, reopened, row, column),
                        (if column == 0 { applied.0 } else { width }, if row == 0 { applied.1 } else { height }));
                }
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                assert_eq!(std::fs::read(other).unwrap(), bytes);
                println!("{ext}: exact modal units, cancel, stale editor/selection/version/tab, one Undo/Redo and reopen");
            }
        });
    }
}
