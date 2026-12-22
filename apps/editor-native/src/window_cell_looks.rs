use super::*;
use crate::margin_dialog::{INNER, OUTER};
use crate::page_border_dialog::{LINE_KINDS, LINE_WIDTHS};
use crate::preview::CellsTarget;
use jueony_editor_native::cell_looks::{
    CaptionEdit, CellDiagonal, CellFill, CellLook, CellSettings, CellsEdit, TableBorder, TableMargins,
};

thread_local! {
    /// The line the 셀 테두리 commands put on: 테두리 종류, 굵기 and 색 as last chosen.
    static CELL_PEN: Cell<TableBorder> = const { Cell::new(TableBorder { kind: 1, width: 1, color: [0; 3] }) };
}

const NO_CELLS: &str = "표 안에 캐럿을 두거나 셀 블록(F5)을 잡으세요.";

/// The lines a 셀 테두리 command puts on (왼쪽, 오른쪽, 위, 아래, 안쪽 가로, 안쪽 세로).
fn border_sides(command: MenuCommand) -> Option<&'static [usize]> {
    use MenuCommand as M;
    Some(match command {
        M::CellBorderAll | M::CellBorderNone => &[0, 1, 2, 3, 4, 5],
        M::CellBorderOutside => &[0, 1, 2, 3],
        M::CellBorderInside => &[4, 5],
        M::CellBorderInsideHorizontal => &[4],
        M::CellBorderInsideVertical => &[5],
        M::CellBorderTop => &[2],
        M::CellBorderBottom => &[3],
        M::CellBorderLeft => &[0],
        M::CellBorderRight => &[1],
        _ => return None,
    })
}

fn look(look: CellLook) -> CellsEdit {
    CellsEdit::Look(look)
}

fn settings(settings: CellSettings) -> CellsEdit {
    CellsEdit::Settings(settings)
}

impl WindowState {
    /// L (각 셀마다 적용), B (하나의 셀처럼 적용), C and F (셀 배경) and P (표/셀 속성) on an F5 cell
    /// block, as in Hangul.
    pub(super) fn route_cell_look_key(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_B, VK_C, VK_F, VK_L, VK_MENU, VK_P};

        if message.message != WM_KEYDOWN || message.hwnd != hwnd
            || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0) || pressed(VK_MENU.0)
            || message.lParam.0 & (1 << 29) != 0 || self.file_prompt.get()
            || !self.canvas_context_ready(hwnd) || !self.document_read_input_ready()
            || self.paint_error.get().is_some()
        {
            return false;
        }
        let command = match message.wParam.0 as u16 {
            key if key == VK_L.0 => MenuCommand::CellLookEach,
            key if key == VK_B.0 => MenuCommand::CellLookAsOne,
            key if key == VK_C.0 || key == VK_F.0 => MenuCommand::CellFillDialog,
            key if key == VK_P.0 => MenuCommand::TableProperties,
            _ => return false,
        };
        if !self.preview.try_borrow().is_ok_and(|preview| preview.cells_target().is_some_and(|target| target.block)) {
            return false;
        }
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
        }
        true
    }

    fn cursor_in(hwnd: HWND) -> POINT {
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        let mut point = super::window_chrome::list_point();
        let _ = unsafe { ScreenToClient(hwnd, &mut point) };
        point
    }

    fn palette_colour(&self, hwnd: HWND) -> Option<[u8; 3]> {
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        let mut point = Self::cursor_in(hwnd);
        let _ = unsafe { ClientToScreen(hwnd, &mut point) };
        self.file_prompt.set(true);
        let colour = crate::color_palette::pick_colour(hwnd, point);
        self.file_prompt.set(false);
        colour
    }

    fn change_cells(&self, hwnd: HWND, target: &CellsTarget, edits: &[CellsEdit], done: &str) {
        self.run_edit_key(hwnd, |preview| match preview.edit_cells(target, edits) {
            Ok(true) if done.is_empty() => {}
            Ok(true) => preview.show_notice(done),
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => preview.show_notice("표가 바뀌어 적용하지 않았습니다. 다시 하세요."),
            Err(DocumentError::InvalidRange) => preview.show_notice("값이 셀 크기나 쓸 수 있는 범위를 벗어나 적용하지 않았습니다."),
            Err(DocumentError::ProtectedDocument) => preview.show_notice("수정 금지 상태이거나 보호 정책을 확인할 수 없습니다."),
            Err(_) => preview.show_notice("이 표에는 적용할 수 없습니다. 보호된 표인지 확인하세요."),
        });
    }

    /// The commands of 셀 테두리, 셀 배경, 셀 정렬, 표·셀 여백 and 캡션.
    pub(super) fn run_cell_command(&self, hwnd: HWND, command: MenuCommand) {
        use MenuCommand as M;
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        // 테두리 종류, 굵기 and 색 choose the line and put it on the cells' drawn edges at once.
        match command {
            M::CellLineKind | M::CellLineWidth => {
                let names: &[&str] = if command == M::CellLineKind { &LINE_KINDS[1..] } else { &LINE_WIDTHS };
                let items: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
                let mut pen = CELL_PEN.get();
                let now = usize::from(if command == M::CellLineKind { pen.kind.max(1) - 1 } else { pen.width });
                let Some(index) = self.chrome_choice(hwnd, Self::cursor_in(hwnd), &items, Some(now)) else { return };
                if command == M::CellLineKind { pen.kind = index as u8 + 1 } else { pen.width = index as u8 }
                CELL_PEN.set(pen);
                return self.repaint_cell_lines(hwnd);
            }
            M::CellLineColour => {
                let Some(color) = self.palette_colour(hwnd) else { return };
                CELL_PEN.set(TableBorder { color, ..CELL_PEN.get() });
                return self.repaint_cell_lines(hwnd);
            }
            _ => {}
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 표와 개체는 바꿀 수 없습니다.");
        }
        if crate::cell_menu::CAPTION_ITEMS.iter().any(|(item, _)| *item == command) {
            return self.run_caption_command(hwnd, command);
        }
        let Some(target) = self.preview.borrow().cells_target() else { return self.set_notice(hwnd, NO_CELLS) };
        if let Some(sides) = border_sides(command) {
            // Hangul 2024 (12-22) toggles: a command whose edges are all drawn already takes them
            // off, the neighbours' shared edges with them.
            let drawn = command != M::CellBorderNone && {
                let state = self.preview.borrow().cells_state(&target);
                state.is_some_and(|state| {
                    let present: Vec<_> = sides.iter().filter_map(|&side| state.look.lines[side]).collect();
                    !present.is_empty() && present.iter().all(|line| line.kind != 0)
                })
            };
            let pen = if command == M::CellBorderNone || drawn { TableBorder::default() } else { CELL_PEN.get() };
            let mut lines = [None; 6];
            for &side in sides {
                lines[side] = Some(pen);
            }
            // 테두리 없음 takes the diagonals away too, as Hangul's does.
            let diagonal = (command == M::CellBorderNone).then(CellDiagonal::default);
            return self.change_cells(hwnd, &target, &[look(CellLook { lines, diagonal, ..CellLook::default() })], "");
        }
        match command {
            M::CellDiagonalDown | M::CellDiagonalUp => {
                // The command puts one diagonal on beside the other, and takes it off again.
                let now = self.preview.borrow().cells_state(&target).and_then(|state| state.look.diagonal).unwrap_or_default();
                let mut wanted = if now.centre != 0 { CellDiagonal::default() } else { now };
                if command == M::CellDiagonalDown {
                    wanted.back_slash = u8::from(wanted.back_slash == 0);
                } else {
                    wanted.slash = u8::from(wanted.slash == 0);
                }
                wanted.line = CELL_PEN.get();
                if (wanted.back_slash, wanted.slash) == (0, 0) {
                    wanted = CellDiagonal::default();
                }
                self.change_cells(hwnd, &target, &[look(CellLook { diagonal: Some(wanted), each: true, ..CellLook::default() })], "");
            }
            M::CellLookEach => self.open_cell_looks(hwnd, true, 0),
            M::CellLookAsOne => self.open_cell_looks(hwnd, false, 0),
            M::CellFillDialog => self.open_cell_looks(hwnd, true, 1),
            M::CellFillColour => {
                let Some(face) = self.palette_colour(hwnd) else { return };
                let fill = Some(CellFill::Colour { face: Some(face), pattern: None });
                self.change_cells(hwnd, &target, &[look(CellLook { fill, each: true, ..CellLook::default() })], "");
            }
            M::CellFillNone => {
                self.change_cells(hwnd, &target, &[look(CellLook { fill: Some(CellFill::None), each: true, ..CellLook::default() })], "");
            }
            M::CellShadeMore => self.change_cells(hwnd, &target, &[CellsEdit::Shade(1)], ""),
            M::CellShadeLess => self.change_cells(hwnd, &target, &[CellsEdit::Shade(-1)], ""),
            M::CellVerticalTop | M::CellVerticalMiddle | M::CellVerticalBottom => {
                let vertical = Some((command as u16 - M::CellVerticalTop as u16) as u8);
                self.change_cells(hwnd, &target, &[settings(CellSettings { vertical, ..CellSettings::default() })], "");
            }
            M::CellMarginNone | M::CellMarginNarrow | M::CellMarginNormal | M::CellMarginWide => {
                let preset = INNER[usize::from(command as u16 - M::CellMarginNone as u16)].1;
                self.change_cells(hwnd, &target, &[settings(CellSettings { padding: Some(Some(preset)), ..CellSettings::default() })], "셀 안 여백을 적용했습니다.");
            }
            M::TableMarginNone | M::TableMarginNarrow | M::TableMarginNormal | M::TableMarginWide => {
                let preset = OUTER[usize::from(command as u16 - M::TableMarginNone as u16)].1;
                self.change_cells(hwnd, &target, &[CellsEdit::Margins(TableMargins { outer: Some(preset), inner: None })], "표 바깥 여백을 적용했습니다.");
            }
            M::CellMarginDialog | M::TableInnerMarginDialog | M::TableMarginDialog => self.open_margins(hwnd, &target, command),
            _ => {
                // The nine 셀 정렬 commands, row by row: 왼쪽, 가운데, 오른쪽. Hangul 2024 (12-22) gives
                // the left ones 양쪽 정렬.
                let place = (command as u16).saturating_sub(M::CellAlignTopLeft as u16);
                if place < 9 {
                    let horizontal = Some([0, 3, 2][usize::from(place % 3)]);
                    let vertical = Some((place / 3) as u8);
                    self.change_cells(hwnd, &target, &[settings(CellSettings { horizontal, vertical, ..CellSettings::default() })], "");
                }
            }
        }
    }

    /// Gives every drawn edge of the cell block the line just chosen.
    fn repaint_cell_lines(&self, hwnd: HWND) {
        let (target, state) = {
            let preview = self.preview.borrow();
            let Some(target) = preview.cells_target().filter(|target| target.block) else { return };
            let Some(state) = preview.cells_state(&target) else { return };
            (target, state)
        };
        if !self.active_document_allows_cell_edit() {
            return;
        }
        let pen = CELL_PEN.get();
        let lines = state.look.lines.map(|line| line.filter(|line| line.kind != 0).map(|_| pen));
        if lines.iter().any(Option::is_some) {
            self.change_cells(hwnd, &target, &[look(CellLook { lines, ..CellLook::default() })], "");
        }
    }

    /// 셀 테두리/배경 on the cell block, the caret's cell or a chosen table.
    pub(super) fn open_cell_looks(&self, hwnd: HWND, each: bool, tab: usize) {
        let captured = {
            let preview = self.preview.borrow();
            preview.cells_target().and_then(|target| preview.cells_state(&target).map(|state| (target, state)))
        };
        let Some((target, state)) = captured else { return self.set_notice(hwnd, NO_CELLS) };
        let document = self.active_document_tab();
        self.file_prompt.set(true);
        let chosen = crate::cell_look_dialog::edit(hwnd, &state, each, target.block, tab);
        self.file_prompt.set(false);
        let Some(chosen) = chosen else { return };
        if self.active_document_tab() != document {
            return self.set_notice(hwnd, "문서가 바뀌어 셀 테두리/배경을 적용하지 않았습니다.");
        }
        let target = if chosen.all { target.whole() } else { target };
        self.change_cells(hwnd, &target, &[look(chosen.look)], "셀 테두리/배경을 적용했습니다.");
    }

    fn open_margins(&self, hwnd: HWND, target: &CellsTarget, command: MenuCommand) {
        let Some(state) = self.preview.borrow().cells_state(target) else { return self.set_notice(hwnd, NO_CELLS) };
        let (inner, outer) = (state.margins.inner.unwrap_or_default(), state.margins.outer.unwrap_or_default());
        let own = state.settings.padding.flatten();
        let document = self.active_document_tab();
        self.file_prompt.set(true);
        let chosen = match command {
            MenuCommand::CellMarginDialog => crate::margin_dialog::edit(hwnd, "셀 안 여백", &INNER, own.unwrap_or(inner), Some(own.is_none())),
            MenuCommand::TableInnerMarginDialog => crate::margin_dialog::edit(hwnd, "모든 셀의 안 여백", &INNER, inner, None),
            _ => crate::margin_dialog::edit(hwnd, "표 바깥 여백", &OUTER, outer, None),
        };
        self.file_prompt.set(false);
        let Some(lengths) = chosen else { return };
        if self.active_document_tab() != document {
            return self.set_notice(hwnd, "문서가 바뀌어 여백을 적용하지 않았습니다.");
        }
        let edit = match command {
            MenuCommand::CellMarginDialog => settings(CellSettings { padding: Some(lengths), ..CellSettings::default() }),
            MenuCommand::TableInnerMarginDialog => CellsEdit::Margins(TableMargins { inner: lengths, outer: None }),
            _ => CellsEdit::Margins(TableMargins { inner: None, outer: lengths }),
        };
        self.change_cells(hwnd, target, &[edit], "여백을 적용했습니다.");
    }

    /// 캡션 at one of its eight places, 캡션 없음 and 캡션 번호 넣기.
    fn run_caption_command(&self, hwnd: HWND, command: MenuCommand) {
        let edit = match command {
            MenuCommand::CaptionNone => CaptionEdit::Remove,
            MenuCommand::CaptionNumber => CaptionEdit::Number,
            _ => CaptionEdit::Place((command as u16 - MenuCommand::CaptionTop as u16) as u8),
        };
        self.run_edit_key(hwnd, |preview| match preview.edit_caption(&edit) {
            Ok(true) => preview.show_notice(match edit {
                CaptionEdit::Remove => "캡션을 없앴습니다.",
                CaptionEdit::Number => "캡션 번호를 넣었습니다.",
                _ => "캡션을 넣었습니다.",
            }),
            Ok(false) if edit == CaptionEdit::Number => preview.show_notice("캡션에 이미 번호가 있습니다."),
            Ok(false) => {}
            Err(_) => preview.show_notice("캡션을 바꿀 개체가 없습니다. 본문의 표·그림·도형을 고르세요. 보호된 개체는 바꿀 수 없습니다."),
        });
    }

    /// 표마당 on the table holding the caret or the chosen table.
    pub(super) fn run_table_gallery(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 표는 바꿀 수 없습니다.");
        }
        let tab = self.active_document_tab();
        let Some(target) = self.preview.borrow().cells_target() else { return self.set_notice(hwnd, NO_CELLS) };
        self.file_prompt.set(true);
        let design = crate::table_look_dialog::choose_table_look(hwnd);
        self.file_prompt.set(false);
        let Some(design) = design else { return };
        if self.active_document_tab() != tab || self.tsf_is_composing() {
            return self.set_notice(hwnd, "표마당 창을 열었을 때의 대상이 변경되었습니다.");
        }
        self.change_cells(hwnd, &target, &[CellsEdit::Gallery(Box::new(design))], "표마당을 적용했습니다.");
    }

    /// A tile of the ribbon's 표 스타일 on the table holding the caret or the chosen table.
    pub(super) fn apply_table_design(&self, hwnd: HWND, design: crate::table_look_dialog::TableLook) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 표는 바꿀 수 없습니다.");
        }
        let Some(target) = self.preview.borrow().cells_target() else { return self.set_notice(hwnd, NO_CELLS) };
        self.change_cells(hwnd, &target, &[CellsEdit::Gallery(Box::new(design))], "표 스타일을 적용했습니다.");
    }

    /// 캡션 편집 for a caption the plain text editor cannot take: one with an automatic number, or
    /// one of an equation or a drawn shape. False when the caption is a plain one.
    pub(super) fn edit_numbered_caption(&self, hwnd: HWND) -> bool {
        let lines = match self.preview.borrow().caption_state() {
            Some(Some((_, lines))) => lines,
            _ => return false,
        };
        let plain = self.preview.borrow().selected_caption_for_edit().is_ok_and(|caption| Some(&caption.original) == lines.last());
        let Some(shown) = lines.last().filter(|_| !plain).cloned() else { return false };
        let tab = self.active_document_tab();
        self.file_prompt.set(true);
        let input = crate::story_dialog::edit_object_caption(hwnd, &shown);
        self.file_prompt.set(false);
        let text = match input {
            Ok(Some(text)) => text,
            Ok(None) => return true,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        if tab != self.active_document_tab() || !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "문서가 바뀌어 캡션 편집을 적용하지 않았습니다.");
            return true;
        }
        let edit = CaptionEdit::Line { paragraph: lines.len() - 1, text };
        self.run_edit_key(hwnd, |preview| {
            if preview.caption_state().flatten().map(|(_, now)| now) != Some(lines) {
                return preview.show_notice("선택한 개체가 바뀌어 캡션 편집을 적용하지 않았습니다.");
            }
            if preview.edit_caption(&edit).is_err() {
                preview.show_notice("이 캡션의 글은 바꿀 수 없습니다.");
            }
        });
        true
    }
}
