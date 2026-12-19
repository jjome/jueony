//! 쪽 메뉴 commands that act on the caret's section or page: 쪽 여백 목록, 단 목록, 줄 번호, moving
//! between columns and 쪽 번호 넣기.
use super::*;
use crate::preview::MarginPreset;
use jueony_editor_native::PageNumberText;

impl WindowState {
    /// Runs one of the commands this module owns.
    pub(super) fn run_section_tool(&self, hwnd: HWND, command: MenuCommand) {
        match command {
            MenuCommand::PageMarginsBasic => self.apply_margin_preset(hwnd, MarginPreset::Basic),
            MenuCommand::PageMarginsNarrow => self.apply_margin_preset(hwnd, MarginPreset::Narrow),
            MenuCommand::PageMarginsNormal => self.apply_margin_preset(hwnd, MarginPreset::Normal),
            MenuCommand::PageMarginsWide => self.apply_margin_preset(hwnd, MarginPreset::Wide),
            MenuCommand::PageMarginsCustom => self.change_page_setup(hwnd),
            MenuCommand::SectionThreeColumns => self.apply_section_columns(hwnd, 3, jueony_editor_native::PageLength(2268)),
            MenuCommand::SectionLeftColumns => self.apply_uneven_columns(hwnd, true),
            MenuCommand::SectionRightColumns => self.apply_uneven_columns(hwnd, false),
            MenuCommand::LineNumbersShow => self.toggle_line_numbers(hwnd, false),
            MenuCommand::LineNumbersSkipParagraph => self.toggle_line_numbers(hwnd, true),
            MenuCommand::MoveToLeftColumn => self.move_to_column(hwnd, false),
            MenuCommand::MoveToRightColumn => self.move_to_column(hwnd, true),
            MenuCommand::InsertCurrentPageNumber => self.insert_page_number(hwnd, PageNumberText::Current, crate::section_dialogs::number_shape()),
            MenuCommand::InsertPageCount => self.insert_page_number(hwnd, PageNumberText::Total, crate::section_dialogs::number_shape()),
            MenuCommand::InsertPageNumberOfCount => {
                self.insert_page_number(hwnd, PageNumberText::CurrentOfTotal, crate::section_dialogs::number_shape());
            }
            MenuCommand::InsertPageNumberDialog => self.open_page_number_dialog(hwnd),
            _ => {}
        }
    }

    /// Whether the command has a check mark in its menu: the margins and the line numbers the
    /// caret's section has now.
    pub(super) fn section_tool_checked(&self, command: MenuCommand) -> bool {
        let Ok(preview) = self.preview.try_borrow() else { return false };
        let margins = |preset| preview.margin_preset() == Some(preset);
        match command {
            MenuCommand::PageMarginsBasic => margins(MarginPreset::Basic),
            MenuCommand::PageMarginsNarrow => margins(MarginPreset::Narrow),
            MenuCommand::PageMarginsNormal => margins(MarginPreset::Normal),
            MenuCommand::PageMarginsWide => margins(MarginPreset::Wide),
            MenuCommand::LineNumbersShow => preview.line_numbers_shown().is_some_and(|settings| settings.enabled),
            MenuCommand::LineNumbersSkipParagraph => preview.paragraph_skips_line_numbers(),
            _ => false,
        }
    }

    fn after_section_edit(&self, hwnd: HWND) {
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        self.refresh_chrome();
        invalidate(hwnd);
    }

    fn section_tool_ready(&self, hwnd: HWND) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && self.drain_tsf(hwnd, true)
    }

    fn apply_margin_preset(&self, hwnd: HWND, preset: MarginPreset) {
        if !self.section_tool_ready(hwnd) {
            return;
        }
        let applied = self.preview.borrow_mut().apply_margin_preset(preset);
        match applied {
            Ok(true) => {
                self.view.set(View::fit());
                self.after_section_edit(hwnd);
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "이 용지에는 고른 여백을 적용할 수 없습니다."),
        }
    }

    fn apply_uneven_columns(&self, hwnd: HWND, narrow_left: bool) {
        if !self.section_tool_ready(hwnd) {
            return;
        }
        let applied = self.preview.borrow_mut().apply_uneven_columns(narrow_left);
        self.after_section_edit(hwnd);
        if applied.is_err() {
            self.set_notice(hwnd, "현재 구역에 이 단 모양을 적용할 수 없습니다.");
        }
    }

    /// 줄 번호 표시, or 현재 문단 건너뜀 with `paragraph`.
    fn toggle_line_numbers(&self, hwnd: HWND, paragraph: bool) {
        if !self.section_tool_ready(hwnd) {
            return;
        }
        let turned = {
            let mut preview = self.preview.borrow_mut();
            if paragraph { preview.toggle_paragraph_line_numbers() } else { preview.toggle_line_numbers() }
        };
        match turned {
            Ok(_) => self.after_section_edit(hwnd),
            Err(_) if paragraph => self.set_notice(hwnd, "본문 문단에 커서를 놓고 줄 번호를 건너뛰세요."),
            Err(_) => self.set_notice(hwnd, "세로쓰기 구역에는 줄 번호를 표시할 수 없습니다."),
        }
    }

    /// 왼쪽 단으로 이동 (Ctrl+Alt+←) and 오른쪽 단으로 이동 (Ctrl+Alt+→).
    fn move_to_column(&self, hwnd: HWND, right: bool) {
        if !self.section_tool_ready(hwnd) {
            return;
        }
        let moved = self.preview.borrow_mut().move_to_adjacent_column(right);
        if let Some(rect) = moved {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.reveal_search_match(hwnd, rect.page_index, [rect; 2]);
            invalidate(hwnd);
        }
    }

    fn open_page_number_dialog(&self, hwnd: HWND) {
        if !self.section_tool_ready(hwnd) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::section_dialogs::choose_page_number(hwnd);
        self.end_file_prompt(hwnd);
        if let Some((what, shape)) = chosen {
            self.insert_page_number(hwnd, what, shape);
        }
    }

    fn insert_page_number(&self, hwnd: HWND, what: PageNumberText, shape: u8) {
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| {
            if preview.insert_page_number_text(what, shape).is_err() {
                preview.show_notice("블록을 풀고 본문에 커서를 놓은 뒤 쪽 번호를 넣으세요.");
            }
        });
    }

    /// 줄 번호 설정.
    pub(super) fn change_section_line_numbers(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_section_line_numbers();
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "세로쓰기 구역에는 줄 번호를 표시할 수 없습니다.");
        };
        if !self.section_tool_ready(hwnd) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::section_dialogs::edit_line_numbers(hwnd, captured.2);
        self.end_file_prompt(hwnd);
        let Some(settings) = chosen else { return };
        let applied = self.preview.borrow_mut().apply_section_line_numbers(captured, settings);
        match applied {
            Ok(true) => self.after_section_edit(hwnd),
            Ok(false) => {}
            Err(jueony_editor_native::DocumentError::StaleVersion) => {
                self.set_notice(hwnd, "창을 연 뒤 구역이나 문서가 바뀌어 줄 번호를 적용하지 않았습니다.");
            }
            Err(_) => self.set_notice(hwnd, "본문과의 간격은 왼쪽 여백보다 좁게 정하세요."),
        }
    }
}
