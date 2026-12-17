use super::*;
use jueony_editor_native::{TablePageBreak, TablePagination};

#[path = "table_pagination_dialog.rs"]
mod dialog;

impl WindowState {
    pub(super) fn prepare_model_assign_titles(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String>
    {
        let id = self.active_document_tab().ok_or("설정할 문서 탭이 없습니다.")?;
        let (context, options) = {
            let preview = self.preview.borrow();
            let context = preview.repeat_titles_context(id.get()).map_err(|error| error.to_string())?;
            let (_, options) = preview.table_pagination_target().ok_or("설정할 본문 표의 셀을 선택하세요.")?;
            (context, options)
        };
        let Some(options) = dialog::choose(hwnd, options).map_err(|error| error.to_string())? else { return Ok(None) };
        if self.active_document_tab() != Some(id) { return Err("설정 중 문서 탭이 바뀌었습니다.".into()); }
        let target = self.preview.borrow().capture_agent_assign_titles(context, options).map_err(|error| {
            if matches!(error, crate::agent_review::AgentEditError::InvalidRange) {
                "제목행 설정을 바꾸세요. 반복하려면 제목행과 본문 행을 남기고 행 단위 나눔을 선택하세요.".to_owned()
            } else {
                error.to_string()
            }
        })?;
        Ok(Some(crate::model_job::OpenAiEditRequest::RepeatTitles(id.get(), target)))
    }

    pub(super) fn prepare_model_table_page_break(&self, hwnd: HWND)
        -> std::result::Result<Option<crate::model_job::OpenAiEditRequest>, String>
    {
        let tab = self.active_document_tab().ok_or("설정할 문서 탭이 없습니다.")?.get();
        let (scope, options) = {
            let preview = self.preview.borrow();
            let scope = preview.agent_page_break_context(tab).map_err(|error| error.to_string())?;
            let (_, options) = preview.table_pagination_target().ok_or("설정할 본문 표의 셀을 선택하세요.")?;
            (scope, options)
        };
        let Some(mode) = dialog::choose_break(hwnd, options).map_err(|error| error.to_string())? else { return Ok(None) };
        let preview = self.preview.borrow();
        if self.active_document_tab().map(|id| id.get()) != Some(tab)
            || preview.agent_page_break_context(tab).ok() != Some(scope)
        {
            return Err("확인한 표의 문서, 쪽 또는 선택이 바뀌었습니다.".into());
        }
        let (review, text) = preview.prepare_agent_table_page_break(tab, mode).map_err(|error| error.to_string())?;
        Ok(Some(crate::model_job::OpenAiEditRequest::TablePageBreak(tab, review, text)))
    }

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
        static TURN_OFF: Cell<bool> = const { Cell::new(false) };
        static OBSERVED: Cell<bool> = const { Cell::new(false) };
    }

    #[test]
    #[ignore = "requires permission to create an inactive Win32 desktop"]
    fn native_table_pagination_menu_cancels_applies_and_reopens_both_formats() {
        on_test_desktop("TablePagination", |desktop| {
            use windows::Win32::Foundation::HANDLE;
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut std::ffi::c_void)) }.as_bool());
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
                let enabled = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
                assert_eq!(editor.table_pagination(reopened, table).unwrap(), enabled);
                let pages = editor.page_layout(reopened, 0..2).unwrap().pages;
                assert_eq!(pages.len(), 2);
                for page in pages {
                    for label in ["첫제목", "둘째제목"] {
                        assert!(page.text.iter().any(|run| run.text == label));
                    }
                }
                assert_stored_cell_content(&editor, reopened, table);
                let encoded = editor.encode_document(reopened, format).unwrap();
                // Hangul 2024 splits tables with title rows (12-17); it refuses only the first row.
                assert!(editor.split_table_at_row(reopened, table, 0).is_err());
                assert!(editor.edit_table_span(reopened, table, jueony_editor_native::TableSpanEdit::Merge {
                    start: (0, 0), end: (0, 1),
                }).is_err());
                assert_eq!(editor.encode_document(reopened, format).unwrap(), encoded);
                let marker = state.preview.borrow().page().unwrap().text.iter()
                    .find(|run| run.text == "첫제목").unwrap().bounds;
                state.preview.borrow_mut().begin_text_drag(marker.x + marker.width / 2.0, marker.y + marker.height / 2.0).unwrap();
                let before_off = version();
                TURN_OFF.set(true);
                CHANGE.set(Some(true));
                OBSERVED.set(false);
                assert_ne!(unsafe { SetTimer(Some(hwnd), 240, 25, Some(drive)) }, 0);
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::TablePagination as usize)), None); }
                unsafe { let _ = KillTimer(Some(hwnd), 240); }
                TURN_OFF.set(false);
                assert!(OBSERVED.get());
                assert_eq!(version().revision, before_off.revision + 1);
                let disabled = TablePagination { repeat_header: false, ..enabled };
                let off_path = scratch.path().join(format!("off.{extension}"));
                state.preview.borrow_mut().save_new_file(off_path.clone()).unwrap();
                let off = editor.open_file(off_path).unwrap();
                assert_eq!(editor.table_pagination(off, table).unwrap(), disabled);
                assert_stored_cell_content(&editor, off, table);
                let off_pages = editor.page_layout(off, 0..2).unwrap().pages;
                assert_eq!(off_pages.len(), 2);
                for label in ["첫제목", "둘째제목"] {
                    assert_eq!(off_pages.iter().flat_map(|page| &page.text).filter(|run| run.text == label).count(), 1);
                }
                let off_revision = version().revision;
                unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
                assert_eq!(version().revision, off_revision + 1);
                let undo_path = scratch.path().join(format!("undo-off.{extension}"));
                state.preview.borrow_mut().save_new_file(undo_path.clone()).unwrap();
                let restored = editor.open_file(undo_path).unwrap();
                assert_eq!(editor.table_pagination(restored, table).unwrap(), enabled);
                assert_stored_cell_content(&editor, restored, table);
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
            for (fixture, anchor) in [
                (include_bytes!("../tests/fixtures/split-merged-heading.hwpx").as_slice(), 36),
                (include_bytes!("../tests/fixtures/object-stories.hwpx").as_slice(), 1),
            ] {
                let mut editor = jueony_editor_native::open();
                let seed = editor.open_document(fixture).unwrap();
                for format in [jueony_editor_native::DocumentFormat::Hwp, jueony_editor_native::DocumentFormat::Hwpx] {
                    let bytes = editor.encode_document(seed, format).unwrap();
                    let version = editor.open_document(&bytes).unwrap();
                    let table = editor.tables(version, jueony_editor_native::Paragraph { section: 0, index: anchor }).unwrap()[0];
                    let before = editor.encode_document(version, format).unwrap();
                    let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 1, repeat_header: true };
                    assert_eq!(editor.set_table_pagination(version, table, options), Err(DocumentError::Unsupported));
                    assert_eq!(editor.encode_document(version, format).unwrap(), before);
                    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
                }
            }
        });
    }

    fn assert_stored_cell_content(editor: &jueony_editor_native::Jueony, version: DocumentVersion, table: jueony_editor_native::TableAddress) {
        use jueony_editor_native::CellParagraph;
        for row in 0..12 {
            for column in 0..2 {
                let text = match (row, column) {
                    (0, 0) => "첫제목",
                    (1, 0) => "둘째제목",
                    (11, 0) => "마지막자료",
                    _ => "",
                };
                assert_eq!(editor.cell_paragraph(version, CellParagraph { table, row, column, paragraph: 0 }), Ok(text));
            }
        }
        let outside = CellParagraph { table, row: 12, column: 0, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(version, outside), Err(DocumentError::InvalidRange));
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
        if TURN_OFF.get() {
            let enabled = unsafe { SendMessageW(repeat, BM_GETCHECK, None, None) }.0 == 1;
            OBSERVED.set(row_mode && count == 2 && enabled);
            unsafe {
                SendMessageW(repeat, BM_CLICK, None, None);
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
            }
            return;
        }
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
