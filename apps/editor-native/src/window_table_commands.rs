use super::*;

impl WindowState {
    pub(super) fn run_table_fill(&self, hwnd: HWND, kind: TableFillKind) {
        self.run_table_fill_with_interval(hwnd, Some(kind));
    }

    pub(super) fn run_table_fill_with_interval(&self, hwnd: HWND, fixed_kind: Option<TableFillKind>) {
        let date_kind = TableFillKind::Dates(TableDateStep::Days(1));
        let kind = fixed_kind.unwrap_or(date_kind);
        let (title, selection_help) = match kind {
            TableFillKind::Integers => (w!("정수 채우기"), "정수 두 개로 시작하는 셀 범위를 선택하세요. 직사각형에서는 각 행의 왼쪽 두 셀을 사용합니다."),
            TableFillKind::Dates(_) => (w!("날짜 채우기"), "행·열은 선택을 시작한 셀에서, 직사각형은 각 행의 왼쪽 셀에서 날짜를 읽습니다. 날짜 형식은 YYYY-MM-DD, YYYY.MM.DD, YYYY년 MM월 DD일 또는 2024년 02월 29일 (목)입니다."),
            TableFillKind::Copies => (w!("같은 값 채우기"), "행·열은 선택을 시작한 셀의 글자를, 직사각형은 각 행의 왼쪽 셀 글자를 나머지 셀에 복사합니다. 기준 셀은 한 문단의 일반 글자여야 합니다."),
        };
        if self.tsf_is_composing() || self.file_prompt.get() {
            return self.set_notice(hwnd, "현재 셀 채우기를 실행할 수 없습니다.");
        }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에는 셀 채우기를 적용할 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let workspace = if matches!(kind, TableFillKind::Dates(_)) {
            match self.formatting_workspace() {
                Ok(stamp) => Some(stamp),
                Err(_) => return self.set_notice(hwnd, "현재 업무 상태를 확인할 수 없습니다."),
            }
        } else {
            None
        };
        let review_scope_is_current = || {
            self.active_document_tab() == tab && workspace.as_ref().is_none_or(|stamp| {
                self.formatting_workspace().is_ok_and(|current| &current == stamp)
            })
        };
        let writable_source = |preview: &Preview| {
            match preview.view_source() {
                Ok(source) if std::fs::metadata(&source.0).is_ok_and(|metadata| !metadata.permissions().readonly()) => Ok(Some(source)),
                Err(FileError::NoFileBinding) => Ok(None),
                _ => Err(()),
            }
        };
        let Ok(source) = writable_source(&self.preview.borrow()) else {
            return self.set_notice(hwnd, "원본 파일을 확인하거나 수정할 수 없습니다.");
        };
        let kind = if let Some(kind) = fixed_kind {
            kind
        } else {
            let capture = |preview: &Preview| {
                preview.manual_fill_grid_selection(date_kind).or_else(|| preview.table_fill_selection(1))
                    .map(|selection| (preview.read_paragraph_editor_identity(), selection))
            };
            let Some((owner, selection)) = capture(&self.preview.borrow()) else {
                return self.set_notice(hwnd, selection_help);
            };
            self.file_prompt.set(true);
            let input = crate::story_dialog::edit_single_line(
                hwnd, "날짜 채우기 간격", "0이 아닌 정수와 단위를 입력하세요. 예: 14일, 2주, -2개월, 3년. 숫자만 입력하면 일 단위입니다.", "1일",
            );
            self.file_prompt.set(false);
            let text = match input {
                Ok(Some(text)) => text,
                Ok(None) => return self.set_notice(hwnd, "셀 채우기를 취소했습니다."),
                Err(_) => return self.set_notice(hwnd, "날짜 간격 입력 창을 열 수 없습니다."),
            };
            let text = text.trim();
            let (number, unit, scale): (&str, fn(i32) -> TableDateStep, i32) =
                if let Some(number) = text.strip_suffix('주') {
                    (number, TableDateStep::Days, 7)
                } else if let Some(number) = text.strip_suffix("개월") {
                    (number, TableDateStep::Months, 1)
                } else if let Some(number) = text.strip_suffix('년') {
                    (number, TableDateStep::Years, 1)
                } else {
                    (text.strip_suffix('일').unwrap_or(text), TableDateStep::Days, 1)
                };
            let Some(amount) = number.trim().parse::<i32>().ok().filter(|amount| *amount != 0) else {
                return self.set_notice(hwnd, "0이 아닌 정수와 일·주·개월·년 중 하나를 입력하세요.");
            };
            let Some(amount) = amount.checked_mul(scale) else {
                return self.set_notice(hwnd, "날짜 간격이 너무 큽니다.");
            };
            if self.tsf_is_composing() || !review_scope_is_current()
                || !self.active_document_allows_cell_edit()
                || writable_source(&self.preview.borrow()).as_ref() != Ok(&source)
                || !capture(&self.preview.borrow()).is_some_and(|(current_owner, current_selection)| {
                    std::sync::Arc::ptr_eq(&owner, &current_owner) && current_selection == selection
                })
            {
                return self.set_notice(hwnd, "현재 업무, 표 또는 원본 보호 상태가 바뀌었습니다.");
            }
            TableFillKind::Dates(unit(amount))
        };
        let proposal = self.preview.borrow().preview_manual_table_fill(kind);
        let proposal = match proposal {
            Ok(proposal) => proposal,
            Err(DocumentError::InvalidTableDate) => return self.set_notice(
                hwnd, "시작 날짜의 형식과 날짜 범위를 확인하세요. 시작 날짜와 채울 날짜는 1년부터 9999년 사이의 실제 날짜여야 합니다.",
            ),
            Err(_) => return self.set_notice(hwnd, selection_help),
        };
        let count = proposal.values.len();
        let sample = proposal.values.iter().take(8).map(String::as_str).collect::<Vec<_>>().join(", ");
        let suffix = if count > 8 { ", …" } else { "" };
        let interval = match kind {
            TableFillKind::Dates(TableDateStep::Days(amount)) => format!("간격 {amount}일 · "),
            TableFillKind::Dates(TableDateStep::Months(amount)) => format!("간격 {amount}개월 · "),
            TableFillKind::Dates(TableDateStep::Years(amount)) => format!("간격 {amount}년 · "),
            TableFillKind::Integers | TableFillKind::Copies => String::new(),
        };
        let question: Vec<_> = format!("{interval}대상 {count}개 셀을 다음 값으로 채울까요?\n\n{sample}{suffix}")
            .encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(question.as_ptr()), title,
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        if answer == IDNO {
            return self.set_notice(hwnd, "셀 채우기를 취소했습니다.");
        }
        if answer == IDYES && !self.tsf_is_composing() && !self.file_prompt.get() {
            if !review_scope_is_current() {
                return self.set_notice(hwnd, "현재 업무나 문서 탭이 바뀌었습니다. 다시 미리 보세요.");
            }
            if !self.active_document_allows_cell_edit() {
                return self.set_notice(hwnd, "보호된 문서에는 셀 채우기를 적용할 수 없습니다.");
            }
            self.run_edit_key(hwnd, |preview| {
                if !review_scope_is_current() {
                    return preview.show_notice("현재 업무나 문서 탭이 바뀌었습니다. 다시 미리 보세요.");
                }
                if writable_source(preview) != Ok(source) {
                    return preview.show_notice("원본 파일이 바뀌었습니다. 다시 미리 보세요.");
                }
                match preview.apply_table_fill(proposal) {
                    Ok(true) => preview.show_notice("셀 채우기를 적용했습니다."),
                    Ok(false) => preview.show_notice("채울 값이 기존 셀 값과 같습니다."),
                    Err(DocumentError::StaleVersion) => preview.show_notice("선택이 바뀌었습니다. 다시 미리 보세요."),
                    Err(_) => preview.show_notice("선택한 셀을 채울 수 없습니다."),
                }
            });
        }
    }

    pub(super) fn run_table_span_command(&self, hwnd: HWND, edit: impl FnOnce(&mut Preview)) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 셀 구조를 바꾸세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, edit);
    }

    /// 문자열을 표로: checks the body block, asks for Hangul's 분리 방법, then converts.
    pub(super) fn run_text_to_table(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if self.preview.borrow().text_table_selection().is_none() {
            return self.set_notice(hwnd, crate::preview::TEXT_TABLE_SELECTION);
        }
        let tab = self.active_document_tab();
        self.file_prompt.set(true);
        let choice = crate::table_conversion_dialog::choose_text_to_table(hwnd);
        self.file_prompt.set(false);
        unsafe { let _ = SetFocus(Some(hwnd)); }
        let Some((delimiter, keep)) = choice else { return };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 문서가 변경되었습니다.");
        }
        self.run_table_span_command(hwnd, |preview| preview.convert_tabular_text(delimiter, keep));
    }

    /// 표를 문자열로: checks the body table, asks for Hangul's 분리 방법, then converts.
    pub(super) fn run_table_to_text(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if self.preview.borrow().table_to_text_target().is_none() {
            return self.set_notice(hwnd, crate::preview::TABLE_TO_TEXT_TARGET);
        }
        let tab = self.active_document_tab();
        self.file_prompt.set(true);
        let choice = crate::table_conversion_dialog::choose_table_to_text(hwnd);
        self.file_prompt.set(false);
        unsafe { let _ = SetFocus(Some(hwnd)); }
        let Some(delimiter) = choice else { return };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 문서가 변경되었습니다.");
        }
        self.run_table_span_command(hwnd, |preview| preview.convert_table_to_text(delimiter));
    }

    pub(super) fn edit_table_row(&self, hwnd: HWND, below: bool) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 표에 행을 넣으세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| preview.insert_table_row(below));
    }

    /// 표/셀 속성 for the chosen table or the one holding the caret, opened on `tab` (0 기본,
    /// 2 테두리, 3 배경); what changed is applied when 설정 is pressed.
    pub(super) fn open_table_properties(&self, hwnd: HWND, tab: usize) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let captured = self.preview.borrow().table_properties();
        let Some((target, strict)) = captured else {
            return self.set_notice(hwnd, "속성을 볼 본문 표를 고르거나 표 안에 캐럿을 두세요.");
        };
        let (cells, caption) = {
            let preview = self.preview.borrow();
            let cells = preview.cells_target().and_then(|cells| preview.cells_state(&cells).map(|state| (cells, state)));
            (cells, preview.caption_state().flatten().map(|(place, _)| place))
        };
        // P on a cell block opens 셀, whose settings go to the block.
        let tab = if tab == 0 && cells.as_ref().is_some_and(|(cells, _)| cells.block) { 5 } else { tab };
        // Margins the table's own editor does not take go with the cells' edits.
        let margins = cells.as_ref().map(|(_, state)| state.margins).unwrap_or_default();
        let before = crate::preview::TableProperties {
            outer: strict.outer.or(margins.outer), padding: strict.padding.or(margins.inner), ..strict
        };
        let document = self.active_document_tab();
        self.file_prompt.set(true);
        let description = self.preview.borrow().table_description(target);
        let chosen = crate::table_property_dialog::edit(
            hwnd, tab, before, description, caption, cells.as_ref().map(|(_, state)| state.clone()),
        );
        self.file_prompt.set(false);
        let Some(crate::table_property_dialog::Edited { properties: mut after, description, picture, caption, cells: mut edits }) = chosen else { return };
        if self.active_document_tab() != document {
            return self.set_notice(hwnd, "문서가 바뀌어 표 속성을 적용하지 않았습니다.");
        }
        let margins = jueony_editor_native::cell_looks::TableMargins {
            inner: after.padding.filter(|_| strict.padding.is_none() && after.padding != before.padding),
            outer: after.outer.filter(|_| strict.outer.is_none() && after.outer != before.outer),
        };
        if margins != Default::default() {
            edits.push(jueony_editor_native::cell_looks::CellsEdit::Margins(margins));
            after.outer = if margins.outer.is_some() { before.outer } else { after.outer };
            after.padding = if margins.inner.is_some() { before.padding } else { after.padding };
        }
        // The cells go first, while the cell block they were read from is still there; a refused
        // part leaves the rest alone, as the table's own settings do.
        let refused = Cell::new(false);
        if let Some((cells, _)) = cells.filter(|_| !edits.is_empty()) {
            self.run_edit_key(hwnd, |preview| if let Err(error) = preview.edit_cells(&cells, &edits) {
                refused.set(true);
                preview.show_notice(if error == jueony_editor_native::DocumentError::InvalidRange {
                    "셀 크기나 안 여백이 쓸 수 있는 범위를 벗어나 적용하지 않았습니다."
                } else {
                    "이 셀에는 고른 속성을 적용할 수 없습니다."
                });
            });
        }
        if let Some(caption) = caption.filter(|_| !refused.get()) {
            self.run_edit_key(hwnd, |preview| if preview.edit_caption(&caption).is_err() {
                refused.set(true);
                preview.show_notice("이 표의 캡션은 바꿀 수 없습니다.");
            });
        }
        if refused.get() {
            return;
        }
        let Some((target, _)) = self.preview.borrow().table_properties() else { return };
        self.run_edit_key(hwnd, |preview| match preview.apply_table_properties(target, before, after) {
            Ok(true) => preview.show_notice("표 속성을 적용했습니다."),
            Ok(false) => {}
            Err(jueony_editor_native::DocumentError::StaleVersion) => preview.show_notice("표가 바뀌어 속성을 적용하지 않았습니다."),
            Err(jueony_editor_native::DocumentError::InvalidRange) => {
                preview.show_notice("표와 바깥 여백이 본문 영역을 넘거나 안 여백이 셀보다 커서 적용하지 않았습니다.");
            }
            Err(_) => preview.show_notice("이 표에는 고른 속성 가운데 일부를 적용할 수 없습니다."),
        });
        // 배경 그림 goes after the other settings too: a new picture, or a new 채우기 유형.
        if let Some(mode) = after.picture.filter(|mode| picture.is_some() || before.picture != Some(*mode)) {
            self.run_edit_key(hwnd, |preview| match preview.apply_table_picture(target, picture.as_deref(), mode) {
                Ok(_) => {}
                Err(jueony_editor_native::DocumentError::InvalidRange) => preview.show_notice("이 그림은 표 배경으로 넣을 수 없습니다."),
                Err(_) => preview.show_notice("이 표에는 배경 그림을 넣을 수 없습니다."),
            });
        }
        // 개체 설명문 goes after the other settings, as its own edit.
        if let Some(text) = description {
            self.run_edit_key(hwnd, |preview| {
                if preview.apply_table_description(target, &text).is_err() {
                    preview.show_notice("이 표의 개체 설명문은 바꿀 수 없습니다.");
                }
            });
        }
    }

    /// 문서 끼워 넣기 (Ctrl+O): asks for an HWP or HWPX file and puts its body in at the caret.
    pub(super) fn insert_document_file(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if !self.preview.borrow().can_insert_document() {
            return self.set_notice(hwnd, "본문 캐럿 자리에만 끼워 넣을 수 있습니다. 블록을 풀고 본문에 캐럿을 두세요.");
        }
        let document = self.active_document_tab();
        self.file_prompt.set(true);
        let chosen = crate::file_dialog::open_documents_to_insert(hwnd);
        self.file_prompt.set(false);
        let paths = match chosen {
            Ok(Some(paths)) if !paths.is_empty() => paths,
            Ok(_) => return,
            Err(_) => return self.set_notice(hwnd, "문서 끼워 넣기 창을 열 수 없습니다."),
        };
        if self.active_document_tab() != document {
            return self.set_notice(hwnd, "문서가 바뀌어 끼워 넣지 않았습니다.");
        }
        let mut files = Vec::with_capacity(paths.len());
        for path in &paths {
            let name = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            match std::fs::read(path) {
                Ok(bytes) => files.push((bytes, name)),
                Err(_) => return self.set_notice(hwnd, format!("고른 문서를 읽을 수 없습니다: {name}")),
            }
        }
        self.file_prompt.set(true);
        let name = files[0].1.clone();
        let options = crate::section_dialogs::choose_insert_options(hwnd, &name);
        self.end_file_prompt(hwnd);
        let Some(options) = options else { return };
        if self.active_document_tab() != document {
            return self.set_notice(hwnd, "문서가 바뀌어 끼워 넣지 않았습니다.");
        }
        // The choices are asked once; each file's bookmark has its own name.
        let documents: Vec<_> = files.into_iter().map(|(bytes, name)| {
            let mut options = options.clone();
            options.bookmark = options.bookmark.map(|_| name.trim().to_owned()).filter(|name| !name.is_empty());
            (bytes, options)
        }).collect();
        self.run_edit_key(hwnd, |preview| match preview.insert_document_with(&documents) {
            Ok(()) if documents.len() > 1 => preview.show_notice(format!("문서 {}개를 끼워 넣었습니다.", documents.len())),
            Ok(()) => preview.show_notice("문서를 끼워 넣었습니다."),
            Err(_) if documents.len() > 1 => preview.show_notice("읽을 수 없거나 커서 자리에 끼워 넣을 수 없는 문서가 있어 하나도 끼워 넣지 않았습니다."),
            Err(_) => preview.show_notice("이 문서를 읽을 수 없거나 커서 자리에 끼워 넣을 수 없습니다."),
        });
    }

    /// 표 뒤집기 for the chosen table or the one holding the caret.
    pub(super) fn open_table_flip(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if self.preview.borrow().table_op_target().is_none() && self.preview.borrow().boxed_table().is_none() {
            return self.set_notice(hwnd, "뒤집을 표를 고르거나 표 안에 캐럿을 두세요.");
        }
        let document = self.active_document_tab();
        self.file_prompt.set(true);
        let chosen = crate::table_flip_dialog::choose(hwnd);
        self.file_prompt.set(false);
        let Some((flip, margins)) = chosen else { return };
        if self.active_document_tab() != document {
            return self.set_notice(hwnd, "문서가 바뀌어 표를 뒤집지 않았습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.flip_whole_table(flip, margins) {
            Ok(true) => preview.show_notice("표를 뒤집었습니다."),
            Ok(false) => preview.show_notice("뒤집어도 표가 그대로입니다."),
            Err(_) => preview.show_notice("크기가 고정되었거나 보호된 표는 뒤집을 수 없습니다."),
        });
    }

    pub(super) fn edit_table_column(&self, hwnd: HWND, side: TableColumnSide) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 표에 열을 넣으세요.");
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| preview.insert_table_column(side));
    }
}
