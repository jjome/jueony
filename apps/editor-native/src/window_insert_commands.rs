use super::*;

impl WindowState {
    pub(super) fn insert_png(&self, hwnd: HWND) {
        if self.preview.borrow().inserts_in_cell() {
            let insertion = self.preview.borrow().picture_or_cell_insertion();
            let Ok((version, at, setup)) = insertion else {
                return self.set_notice(hwnd, "본문에 캐럿을 놓고 그림을 넣으세요.");
            };
            // NR-23 4차: the picture command takes PNG, JPEG, BMP and TIFF files.
            let path = match crate::image_file_dialog::open_picture(hwnd) {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(error) => return show_file_error(hwnd, &error.to_string()),
            };
            self.apply_png_path(hwnd, (version, at, setup), &path);
            return;
        }
        // 그림 넣기 runs its own prompt, which ends before a size is dragged on the page.
        self.file_prompt.set(false);
        self.insert_picture_files(hwnd);
    }

    /// 차트: asks for labelled values, draws a bar chart and inserts it as a picture.
    pub(super) fn insert_chart(&self, hwnd: HWND) {
        let insertion = self.preview.borrow().picture_or_cell_insertion();
        let Ok((version, at, setup)) = insertion else {
            return self.set_notice(hwnd, "본문에 캐럿을 놓고 차트를 넣으세요.");
        };
        let input = crate::story_dialog::edit_single_line(
            hwnd, "차트 만들기", "항목과 값을 쉼표로 구분해 입력하세요 (예: 1분기:120, 2분기:150, 3분기:90)", "1분기:120, 2분기:150, 3분기:90",
        );
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let input = match input {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let Some(items) = crate::chart_image::parse_chart_data(&input) else {
            return self.set_notice(hwnd, "항목:값 형식으로 12개까지 입력하세요. 값은 0 이상의 숫자여야 합니다.");
        };
        let Some(png) = crate::chart_image::render_bar_chart(&items) else {
            return self.set_notice(hwnd, "차트 그림을 만들 수 없습니다.");
        };
        let path = std::env::temp_dir().join(format!("jueony-chart-{}.png", std::process::id()));
        if std::fs::write(&path, &png).is_err() {
            return self.set_notice(hwnd, "차트 그림을 임시 파일로 저장할 수 없습니다.");
        }
        self.apply_png_path(hwnd, (version, at, setup), &path);
        let _ = std::fs::remove_file(&path);
    }

    pub(super) fn insert_table(&self, hwnd: HWND) {
        if self.preview.borrow().can_insert_table_in_cell() {
            return self.insert_table_in_cell(hwnd);
        }
        let base = self.preview.borrow().body_insertion();
        let Ok(base) = base else { return self.set_notice(hwnd, "본문에 캐럿을 놓고 표를 만드세요.") };
        let source_tab = self.active_document_tab();
        let source_tab_epoch = self.manual_model_tab_epoch.get();
        let options = match insert_table_options(hwnd) {
            Ok(Some(options)) => options,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if self.active_document_tab() != source_tab || self.manual_model_tab_epoch.get() != source_tab_epoch
            || self.tsf_is_composing()
        {
            return self.set_notice(hwnd, "표 만들기 창을 열었을 때의 편집 대상이 변경되었습니다.");
        }
        let result = self.preview.borrow_mut().insert_table_with_layout(
            base, options.dimensions, options.width, options.height,
            jueony_editor_native::TablePlacement {
                treat_as_char: options.treat_as_char,
                // 환경 설정 › 개체 › 표 위치 places a table that does not sit in the line as a character.
                position: (!options.treat_as_char).then(crate::phrases::table_position).flatten(),
                // 본문 위치 only means something beside an 어울림 table.
                text_flow: (!options.treat_as_char && crate::phrases::table_position().is_some_and(|[wrap, _, _]| wrap == 0))
                    .then(crate::phrases::table_text_flow).flatten(),
            },
        );
        let look = crate::insert_table_dialog::take_table_look();
        match result {
            Ok(()) => {
                // 표마당 picked in the dialog dresses the new table, whose first cell holds the caret.
                if let Some(look) = look {
                    let mut preview = self.preview.borrow_mut();
                    let dressed = preview.cells_target().map(|target| {
                        preview.edit_cells(&target, &[jueony_editor_native::cell_looks::CellsEdit::Gallery(Box::new(look))])
                    });
                    if !matches!(dressed, Some(Ok(_))) {
                        preview.show_notice("표는 만들었지만 표마당은 적용하지 못했습니다.");
                    }
                }
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(DocumentError::InvalidTableWidth) => self.set_notice(hwnd, "너비가 현재 본문 폭이나 선택한 칸 수에 맞지 않습니다."),
            Err(DocumentError::TableCreationWouldChangeLayout) => self.set_notice(hwnd, "이 크기의 표를 현재 본문에 놓을 수 없습니다."),
            Err(_) => self.set_notice(hwnd, "현재 본문 위치에 표를 만들 수 없습니다."),
        }
    }

    /// 표 안에 표 만들기 (Ctrl+N,T in a cell): Hangul's 표 만들기 window, then the table goes into the
    /// caret's cell, split at the caret.
    pub(super) fn insert_table_in_cell(&self, hwnd: HWND) {
        if self.tsf_is_composing() { return; }
        if !self.preview.borrow().can_insert_table_in_cell() {
            return self.set_notice(hwnd, "셀 블록이 아닌 셀 안에 캐럿을 놓고 표를 만드세요.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 셀에는 표를 만들 수 없습니다.");
        }
        let source_tab = self.active_document_tab();
        let source_tab_epoch = self.manual_model_tab_epoch.get();
        let options = match insert_table_options(hwnd) {
            Ok(Some(options)) => options,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        // 표마당 is not applied to a table in a cell.
        let _ = crate::insert_table_dialog::take_table_look();
        if self.active_document_tab() != source_tab || self.manual_model_tab_epoch.get() != source_tab_epoch
            || self.tsf_is_composing()
        {
            return self.set_notice(hwnd, "표 만들기 창을 열었을 때의 편집 대상이 변경되었습니다.");
        }
        let (rows, columns) = (options.dimensions.rows, options.dimensions.columns);
        self.run_edit_key(hwnd, |preview| {
            if preview.insert_table_in_cell(rows, columns).is_err() {
                preview.show_notice("이 셀에는 표를 만들 수 없습니다. 셀이 좁거나 표가 너무 큽니다.");
            }
        });
    }

    pub(super) fn insert_symbol(&self, hwnd: HWND) {
        if self.tsf_is_composing() { return; }
        // Hangul's 문자표: 넣기 inserts everything collected in 입력 문자 (or the selected glyph).
        let Some(text) = crate::symbol_table_dialog::choose_characters(hwnd) else { return };
        if self.tsf_is_composing() { return; }
        let mut preview = self.preview.borrow_mut();
        let mut inserted = false;
        for symbol in text.chars() {
            inserted |= preview.insert_character(symbol);
        }
        if inserted {
            self.sync_active_tsf(&mut preview);
            invalidate(hwnd);
        }
    }

    pub(super) fn apply_png_path(
        &self, hwnd: HWND, insertion: (DocumentVersion, TextPosition, SectionPageSetup), path: &Path,
    ) {
        let (version, at, setup) = insertion;
        let inserted = read_png(path).and_then(|png| {
            // A PNG keeps its header-based size; other formats are measured by the insertion checks.
            let size = if png.starts_with(b"\x89PNG\r\n\x1a\n") {
                inline_dimensions(&png, setup)?
            } else {
                crate::picture_input::picture_dimensions(&png, setup)?
            };
            let mut preview = self.preview.borrow_mut();
            if preview.inserts_in_cell() {
                if preview.document_version() != version {
                    return Err(DocumentError::StaleVersion);
                }
                return preview.insert_cell_picture(size, &png);
            }
            preview.insert_picture(version, at, size, &png)
        });
        match inserted {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(DocumentError::ImageLimit) => self.set_notice(hwnd, "그림은 16MB 이하이고 가로·세로가 4096픽셀 이하여야 합니다."),
            Err(DocumentError::InvalidImage) => self.set_notice(hwnd, "PNG·JPEG·BMP·TIFF 그림 파일을 읽을 수 없습니다."),
            Err(_) => self.set_notice(hwnd, "현재 본문 위치에 그림을 넣을 수 없습니다."),
        }
    }
}
