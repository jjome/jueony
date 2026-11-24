use super::*;
use jueony_editor_native::{TablePageBreak, TablePagination};

#[path = "table_pagination_dialog.rs"]
mod dialog;

impl WindowState {
    pub(super) fn run_table_pagination(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let target = self.preview.borrow().table_pagination_target();
        let Some((target, current)) = target else {
            return self.set_notice(hwnd, "설정할 본문 표의 셀을 선택하세요.");
        };
        self.file_prompt.set(true);
        let accepted = dialog::choose(hwnd, current);
        self.file_prompt.set(false);
        let options = match accepted {
            Ok(Some(options)) => options,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "표 설정 창을 열 수 없습니다."),
        };
        self.run_edit_key(hwnd, |preview| {
            match preview.apply_table_pagination(target, options) {
                Ok(true) => preview.show_notice("표 제목행과 쪽 나눔을 적용했습니다."),
                Ok(false) => {}
                Err(DocumentError::StaleVersion) => preview.show_notice("표 선택이 바뀌었습니다."),
                Err(_) => preview.show_notice("이 표 구조 또는 제목행 범위에 설정을 적용할 수 없습니다."),
            }
        });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetDlgItem, GetDlgItemInt, GetWindow, IDCANCEL, IDOK, SendMessageW,
        SetDlgItemInt, SW_SHOWNOACTIVATE, BM_CLICK, BM_GETCHECK,
    };

    thread_local! {
        static CHANGE: Cell<Option<bool>> = const { Cell::new(None) };
        static OBSERVED: Cell<bool> = const { Cell::new(false) };
    }

    #[test]
    #[ignore = "requires permission to create an inactive Win32 desktop"]
    fn native_table_pagination_menu_cancels_applies_and_reopens_both_formats() {
        on_test_desktop("TablePagination", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();

            for (format, extension) in [(jueony_editor_native::DocumentFormat::Hwp, "hwp"), (jueony_editor_native::DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("source.{extension}"));
                let output = scratch.path().join(format!("result.{extension}"));
                let bytes = split_fixture(extension);
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let marker = state.preview.borrow().page().unwrap().text.iter()
                    .find(|run| run.text == "첫제목").unwrap().bounds;
                state.preview.borrow_mut().begin_text_drag(marker.x + marker.width / 2.0, marker.y + marker.height / 2.0).unwrap();
                let version = || state.preview.borrow().page_with_version().unwrap().0;
                let original = version();
                let initial = state.preview.borrow().table_pagination_target().unwrap().1;
                assert_eq!(initial, TablePagination { page_break: TablePageBreak::Row, header_rows: 0, repeat_header: false });
                for apply in [false, true] {
                    CHANGE.set(Some(apply));
                    OBSERVED.set(false);
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 240, 25, Some(drive)) }, 0);
                    let _ = unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::TablePagination as usize)), None) };
                    let _ = unsafe { KillTimer(Some(hwnd), 240) };
                    assert!(OBSERVED.get());
                    assert_eq!(version().revision, original.revision + u64::from(apply),
                        "{extension}: {:?}", state.preview.borrow().notice());
                    if !apply {
                        assert_eq!(state.preview.borrow().table_pagination_target().unwrap().1, initial);
                        state.preview.borrow_mut().restore_history(false);
                        assert_eq!(version(), original);
                    }
                }
                let mut preview = state.preview.borrow_mut();
                let applied = version_of(&preview);
                preview.restore_history(false);
                assert_eq!(version_of(&preview).revision, applied.revision + 1);
                let undone = version_of(&preview);
                preview.restore_history(false);
                assert_eq!(version_of(&preview), undone);
                preview.restore_history(true);
                preview.save_new_file(output.clone()).unwrap();
                drop(preview);

                let mut editor = jueony_editor_native::open();
                let reopened = editor.open_document(&std::fs::read(output).unwrap()).unwrap();
                let table = editor.tables(reopened, jueony_editor_native::Paragraph { section: 0, index: 36 }).unwrap()[0];
                assert_eq!(editor.table_pagination(reopened, table).unwrap(),
                    TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true });
                let pages = editor.page_layout(reopened, 0..2).unwrap().pages;
                assert_eq!(pages.len(), 2);
                for page in pages {
                    for label in ["첫제목", "둘째제목"] {
                        assert!(page.text.iter().any(|run| run.text == label));
                    }
                }
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                let mut current = reopened;
                for page_break in [TablePageBreak::None, TablePageBreak::Cell, TablePageBreak::Row] {
                    let options = TablePagination { page_break, ..initial };
                    let updated = editor.set_table_pagination(current, table, options).unwrap();
                    assert_eq!(editor.set_table_pagination(updated, table, options).unwrap(), updated);
                    let encoded = editor.encode_document(updated, format).unwrap();
                    assert_eq!(editor.set_table_pagination(updated, table, TablePagination { header_rows: 13, ..options }), Err(DocumentError::Unsupported));
                    assert_eq!(editor.set_table_pagination(current, table, options), Err(DocumentError::StaleVersion));
                    assert!(editor.encode_document(updated, format).unwrap() == encoded);
                    let parsed = editor.open_document(&encoded).unwrap();
                    assert_eq!(editor.table_pagination(parsed, table).unwrap(), options);
                    current = editor.undo(updated).unwrap();
                }
            }
        });
    }

    fn version_of(preview: &Preview) -> DocumentVersion {
        preview.page_with_version().unwrap().0
    }

    fn split_fixture(extension: &str) -> Vec<u8> {
        use rhwp_wrap::*;
        let mut doc = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문" }).unwrap();
        let at = TextPosition { paragraph: first, byte: "본문".len() };
        doc.apply(DocumentEdit::InsertTable { at, rows: 12, columns: 2 }).unwrap();
        let table = doc.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
        for (row, value) in [(0, "첫제목"), (1, "둘째제목"), (11, "마지막자료")] {
            let paragraph = CellParagraph { table, row, column: 0, paragraph: 0 };
            doc.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, value).unwrap();
        }
        doc.set_table_pagination(table, TablePagination { page_break: TablePageBreak::Row, header_rows: 0, repeat_header: false }).unwrap();
        for _ in 0..35 {
            doc.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: 0 } }).unwrap();
            doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문" }).unwrap();
        }
        doc.encode(if extension == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx }).unwrap()
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
        let Ok(hwnd) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if hwnd == owner { return; }
        let Some(apply) = CHANGE.take() else {
            let _ = unsafe { SendMessageW(hwnd, WM_CLOSE, None, None) };
            return;
        };
        let Ok(repeat) = (unsafe { GetDlgItem(Some(hwnd), dialog::REPEAT) }) else {
            let _ = unsafe { SendMessageW(hwnd, WM_CLOSE, None, None) };
            return;
        };
        let row_mode = unsafe { GetDlgItem(Some(hwnd), dialog::ROW) }.ok()
            .is_some_and(|button| unsafe { SendMessageW(button, BM_GETCHECK, None, None) }.0 == 1);
        let count = unsafe { GetDlgItemInt(hwnd, dialog::ROWS, None, false) };
        unsafe {
            SendMessageW(repeat, BM_CLICK, None, None);
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
            let still_open = GetDlgItem(Some(hwnd), dialog::ROWS).is_ok();
            OBSERVED.set(row_mode && count == 0 && still_open);
            let _ = SetDlgItemInt(hwnd, dialog::ROWS, 2, false);
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(if apply { IDOK.0 } else { IDCANCEL.0 } as usize)), None);
        }
    }
}
