//! The windows, keys and mouse of the table commands in `preview/table_ops.rs` and
//! `preview/table_mouse.rs`, and 블록 합계·블록 평균 for text.

use super::*;
use crate::preview::drawn_text_box::set_drawing_outline;
use crate::preview::table_mouse::TableEdge;
use jueony_editor_native::table_ops::TableResize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TableTool {
    Draw,
    Erase,
}

/// What the mouse is doing with a table while its button is down.
#[derive(Clone)]
enum TableDrag {
    /// A border, and which lines move with it.
    Edge(TableEdge, TableResize),
    /// 표 그리기 or 표 지우개.
    Tool,
}

/// Where the button went down: the page point and the message's position.
type Start = ((f64, f64), isize);

thread_local! {
    static TOOL: Cell<Option<TableTool>> = const { Cell::new(None) };
    static DRAG: RefCell<Option<(TableDrag, Start)>> = const { RefCell::new(None) };
    /// Where the pointer last was on the page during a drag.
    static LAST: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
}

/// Whether a table border, 표 그리기 or 표 지우개 is being dragged.
pub(super) fn table_drag_active() -> bool {
    DRAG.with_borrow(Option::is_some)
}

fn set_pointer(shape: PCWSTR) -> bool {
    let Ok(cursor) = (unsafe { LoadCursorW(None, shape) }) else { return false };
    unsafe { windows::Win32::UI::WindowsAndMessaging::SetCursor(Some(cursor)) };
    true
}

/// Whether 표 그리기 or 표 지우개 is on, for its button.
pub(super) fn table_tool_on(tool: TableTool) -> bool {
    TOOL.get() == Some(tool)
}

impl WindowState {
    /// Whether a command may open its window or change the document now.
    fn table_command_ready(&self, hwnd: HWND) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return false;
        }
        self.cancel_text_drag(hwnd);
        if !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "보호된 문서의 표는 바꿀 수 없습니다.");
            return false;
        }
        true
    }

    /// Shows a window of `ask` and then runs `edit` with its answer, in the same document.
    fn ask_then_edit<Answer>(&self, hwnd: HWND, ask: impl FnOnce() -> Option<Answer>, edit: impl FnOnce(&mut Preview, Answer)) {
        let version = self.preview.borrow().document_version();
        let tab = self.active_document_tab();
        self.file_prompt.set(true);
        let answer = ask();
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(answer) = answer else { return };
        if self.active_document_tab() != tab || self.preview.borrow().document_version() != version {
            return self.set_notice(hwnd, "문서가 바뀌어 실행하지 않았습니다.");
        }
        self.run_edit_key(hwnd, |preview| edit(preview, answer));
        self.refresh_file_view(hwnd);
    }

    /// 줄/칸 추가하기 (Alt+Insert).
    pub(super) fn open_insert_table_strips(&self, hwnd: HWND) {
        if !self.table_command_ready(hwnd) {
            return;
        }
        if self.preview.borrow().table_op_target().is_none() {
            return self.set_notice(hwnd, "줄이나 칸을 추가할 표의 셀에 커서를 두세요.");
        }
        self.ask_then_edit(hwnd, || crate::table_strip_dialog::insert(hwnd), |preview, strips| {
            if preview.insert_table_strips(strips.rows, strips.after, strips.count).is_err() {
                preview.show_notice(if strips.rows { "이 표에는 줄을 추가할 수 없습니다." } else { "이 표에는 칸을 추가할 수 없습니다." });
            }
        });
    }

    /// 줄/칸 지우기 (Alt+Delete).
    pub(super) fn open_delete_table_strips(&self, hwnd: HWND) {
        if !self.table_command_ready(hwnd) {
            return;
        }
        if self.preview.borrow().table_op_target().is_none() {
            return self.set_notice(hwnd, "줄이나 칸을 지울 표의 셀에 커서를 두세요.");
        }
        self.ask_then_edit(hwnd, || crate::table_strip_dialog::delete(hwnd), |preview, rows| {
            if preview.delete_table_strips(rows).is_err() {
                preview.show_notice(if rows { "이 표의 줄은 지울 수 없습니다." } else { "이 표의 칸은 지울 수 없습니다." });
            }
        });
    }

    /// 셀 지우기 (Ctrl+E on a block): a block of whole rows or columns asks, as Hangul does, whether
    /// the cells stay; any other block only loses its contents.
    pub(super) fn delete_table_cells(&self, hwnd: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::MB_YESNOCANCEL;
        if !self.table_command_ready(hwnd) {
            return;
        }
        if !self.preview.borrow().table_block_active() {
            return self.set_notice(hwnd, "표에서 F5로 셀 블록을 잡은 뒤 실행하세요.");
        }
        let strips = self.preview.borrow().table_block_strips();
        self.ask_then_edit(hwnd, || {
            let Some(rows) = strips else { return Some(None) };
            let answer = unsafe {
                MessageBoxW(Some(hwnd), w!("셀은 남겨 두고 내용만 지울까요?\n\n예: 내용만 지웁니다.\n아니요: 셀도 함께 지웁니다."), w!("지우기"),
                    MB_YESNOCANCEL | MB_ICONQUESTION)
            };
            if answer == IDYES { Some(None) } else if answer == IDNO { Some(Some(rows)) } else { None }
        }, |preview, strips: Option<bool>| {
            let result = match strips {
                Some(rows) => preview.delete_table_strips(rows),
                None => preview.clear_table_block().map(|_| ()),
            };
            if result.is_err() {
                preview.show_notice("이 셀은 지울 수 없습니다.");
            }
        });
    }

    /// 셀 나누기 (S).
    pub(super) fn open_split_table_cells(&self, hwnd: HWND) {
        if !self.table_command_ready(hwnd) {
            return;
        }
        let Some(several) = self.preview.borrow().table_op_target().map(|target| target.several()) else {
            return self.set_notice(hwnd, "나눌 셀에 커서를 두거나 셀 블록을 잡으세요.");
        };
        self.ask_then_edit(hwnd, || crate::table_strip_dialog::split(hwnd, several), |preview, split| {
            if preview.split_table_cells(split).is_err() {
                preview.show_notice("이 셀은 그렇게 나눌 수 없습니다. 셀이 너무 좁거나 표가 너무 큽니다.");
            }
        });
    }

    /// 블록 합계, 블록 평균 and 블록 곱 on a cell block.
    pub(super) fn put_block_calculation(&self, hwnd: HWND, function: &str) {
        if !self.table_command_ready(hwnd) {
            return;
        }
        if !self.preview.borrow().table_block_active() {
            return self.set_notice(hwnd, "계산할 셀과 결과를 넣을 빈 셀을 함께 셀 블록으로 잡으세요.");
        }
        self.run_edit_key(hwnd, |preview| match preview.put_block_formulas(function) {
            Ok(_) => {}
            Err(DocumentError::InvalidRange) => preview.show_notice("결과를 넣을 빈 셀이나 계산할 숫자가 없습니다."),
            Err(_) => preview.show_notice("이 셀 블록에는 계산식을 넣을 수 없습니다."),
        });
        self.refresh_file_view(hwnd);
    }

    /// 표 자동 채우기 (A).
    pub(super) fn auto_fill_table(&self, hwnd: HWND) {
        if !self.table_command_ready(hwnd) {
            return;
        }
        if !self.preview.borrow().table_op_target().is_some_and(|target| target.block && target.several()) {
            return self.set_notice(hwnd, "채울 셀을 셀 블록으로 잡으세요. 첫 셀에 시작할 값이 있어야 합니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.auto_fill_table_block() {
            Ok(_) => {}
            Err(DocumentError::InvalidRange) => preview.show_notice("블록의 첫 셀이 비었거나 채울 빈 셀이 없습니다."),
            Err(_) => preview.show_notice("이 셀 블록은 자동으로 채울 수 없습니다."),
        });
        self.refresh_file_view(hwnd);
    }

    /// 자동 채우기 내용: the lists, and 채우기 at the caret.
    pub(super) fn open_auto_fill_contents(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let allowed = self.active_document_allows_cell_edit();
        self.ask_then_edit(hwnd, || crate::auto_fill_dialog::choose(hwnd), |preview, items| {
            if !allowed {
                return preview.show_notice("보호된 문서에는 채울 수 없습니다.");
            }
            if preview.table_op_target().is_none() {
                return preview.put_body_lines(&items);
            }
            if preview.fill_table_items(&items).is_err() {
                preview.show_notice("이 표의 셀에는 채울 수 없습니다.");
            }
        });
    }

    /// 정렬 on a cell block; false when there is no block to sort.
    pub(super) fn sort_table_block(&self, hwnd: HWND) -> bool {
        if !self.preview.borrow().table_block_active() {
            return false;
        }
        if !self.table_command_ready(hwnd) {
            return true;
        }
        let Some(rows) = self.preview.borrow().table_sort_rows() else {
            self.set_notice(hwnd, "정렬할 줄을 두 줄 이상 셀 블록으로 잡으세요.");
            return true;
        };
        let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
        self.ask_then_edit(hwnd, || {
            let keys = crate::table_sort_dialog::choose(hwnd, columns);
            (!keys.is_empty()).then_some(keys)
        }, |preview, keys| match preview.sort_table_rows(crate::table_sort_dialog::order(&rows, &keys)) {
            Ok(_) => preview.show_notice(format!("{}줄을 정렬했습니다.", rows.len())),
            Err(_) => preview.show_notice("줄마다 셀 모양이 다른 블록은 정렬할 수 없습니다."),
        });
        true
    }

    /// 블록 합계 and 블록 평균 (도구 > 블록 계산) on selected text: both show 블록 계산 결과.
    pub(super) fn show_text_block_sum(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        let Some((text, end)) = self.preview.borrow().selected_text_to_add_up() else {
            return self.set_notice(hwnd, "계산할 숫자가 든 본문을 먼저 선택하세요. 표에서는 셀 블록의 블록 합계를 쓰세요.");
        };
        let Some(result) = crate::block_sum::sum_and_average(&text) else {
            return self.set_notice(hwnd, "선택한 글에 계산할 숫자가 없습니다.");
        };
        let allowed = self.active_document_allows_cell_edit();
        self.ask_then_edit(hwnd, || crate::block_sum::show(hwnd, result), |preview, value| {
            if !allowed || preview.put_after_selection(end, &value).is_err() {
                preview.show_notice("이 위치에는 결과를 넣을 수 없습니다.");
            }
        });
    }

    /// The block's rows or columns one step larger or smaller, from a key or a menu.
    pub(super) fn step_table_size(&self, hwnd: HWND, (dx, dy): (i32, i32), way: TableResize) {
        if !self.table_command_ready(hwnd) {
            return;
        }
        self.run_edit_key(hwnd, |preview| match preview.resize_table_block(dx, dy, way) {
            Ok(_) => {}
            Err(DocumentError::Unsupported) => preview.show_notice("크기가 고정되었거나 보호된 표는 크기를 바꿀 수 없습니다."),
            Err(_) => preview.show_notice("이 셀의 크기는 바꿀 수 없습니다."),
        });
    }

    /// Keys of a cell block: Ctrl, Alt or Shift with an arrow changes its size, A fills it and
    /// Ctrl+Shift+S·A·P put a sum, an average or a product in. In a cell, Ctrl+Alt with an arrow
    /// changes the size of the cell's row or column.
    pub(super) fn route_table_block_key(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_DOWN, VK_LEFT, VK_MENU, VK_P, VK_RIGHT, VK_S, VK_UP};
        if !matches!(message.message, WM_KEYDOWN | windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN)
            || message.hwnd != hwnd || unsafe { GetFocus() } != hwnd || self.file_prompt.get() || self.tsf_is_composing()
        {
            return false;
        }
        let Ok((block, cell)) = self.preview.try_borrow().map(|preview| (preview.table_block_active(), preview.table_op_target().is_some())) else {
            return false;
        };
        if !block && !cell {
            return false;
        }
        let (control, shift) = (pressed(VK_CONTROL.0), pressed(VK_SHIFT.0));
        let alt = pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0;
        let first = message.lParam.0 & PREVIOUS_KEY_STATE == 0;
        let key = message.wParam.0 as u16;
        let step = match key {
            key if key == VK_LEFT.0 => Some((-1, 0)),
            key if key == VK_RIGHT.0 => Some((1, 0)),
            key if key == VK_UP.0 => Some((0, -1)),
            key if key == VK_DOWN.0 => Some((0, 1)),
            _ => None,
        };
        if let Some(step) = step {
            let way = match (control, alt, shift) {
                (true, false, false) if block => TableResize::Table,
                (false, true, false) if block => TableResize::Neighbour,
                (false, false, true) if block => TableResize::Cells,
                (true, true, false) => TableResize::Table,
                _ => return false,
            };
            // Held down, the key goes on changing the size.
            self.step_table_size(hwnd, step, way);
            return true;
        }
        if !block || alt {
            return false;
        }
        let command = match (control, shift) {
            (false, false) if key == VK_A.0 => MenuCommand::AutoFillTable,
            (true, true) if key == VK_S.0 => MenuCommand::TableBlockSum,
            (true, true) if key == VK_A.0 => MenuCommand::TableBlockAverage,
            (true, true) if key == VK_P.0 => MenuCommand::TableBlockProduct,
            _ => return false,
        };
        if first {
            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
        }
        true
    }

    /// 표 그리기 or 표 지우개 switched on, or off when it was on.
    pub(super) fn toggle_table_tool(&self, hwnd: HWND, tool: TableTool) {
        if TOOL.get() == Some(tool) {
            self.end_table_tool(hwnd);
            return;
        }
        if !self.table_command_ready(hwnd) {
            return;
        }
        TOOL.set(Some(tool));
        self.set_notice(hwnd, match tool {
            TableTool::Draw => "표 그리기: 쪽 위를 끌어 표를 그리고, 표 안을 끌어 줄과 칸을 나누세요. Esc를 누르면 끝납니다.",
            TableTool::Erase => "표 지우개: 지울 선을 따라 끄세요. Esc를 누르면 끝납니다.",
        });
        set_pointer(windows::Win32::UI::WindowsAndMessaging::IDC_CROSS);
    }

    /// Esc, a click beside the table or another document ends the tool; true when one was on.
    pub(super) fn end_table_tool(&self, hwnd: HWND) -> bool {
        let dragging = self.drop_table_drag(hwnd);
        if TOOL.take().is_none() {
            return dragging;
        }
        self.set_notice(hwnd, "표 그리기를 끝냈습니다.");
        set_pointer(IDC_ARROW);
        true
    }

    /// Gives up the drag without changing anything.
    pub(super) fn drop_table_drag(&self, hwnd: HWND) -> bool {
        if DRAG.take().is_none() {
            return false;
        }
        set_drawing_outline(None);
        if unsafe { GetCapture() } == hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
        invalidate(hwnd);
        true
    }

    /// The button goes down with a tool on, or on a cell border.
    pub(super) fn begin_table_drag(&self, hwnd: HWND, keys: WPARAM, lparam: LPARAM) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() || window_draw_text_box::text_box_draw_mode() {
            return false;
        }
        let Some(at) = self.page_point(hwnd, lparam) else {
            if TOOL.get().is_some() {
                self.end_table_tool(hwnd);
            }
            return false;
        };
        let drag = if TOOL.get().is_some() {
            TableDrag::Tool
        } else {
            let Some(edge) = self.preview.try_borrow().ok().and_then(|preview| {
                // Objects chosen on the page keep their own handles.
                (!preview.has_box_selection()).then(|| preview.table_edge_at(at.0, at.1)).flatten()
            }) else { return false };
            if !self.active_document_allows_cell_edit() {
                return false;
            }
            let way = if keys.0 & MK_SHIFT != 0 {
                TableResize::Cells
            } else if keys.0 & MK_CONTROL != 0 {
                TableResize::Table
            } else {
                TableResize::Neighbour
            };
            set_drawing_outline(Some(edge.guide(at)));
            TableDrag::Edge(edge, way)
        };
        if unsafe { GetFocus() } != hwnd {
            let _ = unsafe { SetFocus(Some(hwnd)) };
        }
        LAST.set(at);
        DRAG.replace(Some((drag, (at, lparam.0))));
        let _ = unsafe { SetCapture(hwnd) };
        invalidate(hwnd);
        true
    }

    /// The mouse moves with the button down: the guide line or the drawing follows it.
    pub(super) fn extend_table_drag(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some((drag, (from, _))) = DRAG.with_borrow(Clone::clone) else { return false };
        if let Some(at) = self.page_point(hwnd, lparam) {
            LAST.set(at);
            let outline = match &drag {
                TableDrag::Edge(edge, _) => Some(edge.guide(at)),
                TableDrag::Tool => self.preview.try_borrow().ok()
                    .map(|preview| preview.table_tool_outline(from, at, TOOL.get() == Some(TableTool::Erase))),
            };
            set_drawing_outline(outline);
            invalidate(hwnd);
        }
        true
    }

    /// The button comes up: the border moves, or the line or table is drawn or rubbed out.
    pub(super) fn end_table_drag(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some((drag, (from, position))) = DRAG.take() else { return false };
        let at = self.page_point(hwnd, lparam).unwrap_or(LAST.get());
        set_drawing_outline(None);
        if unsafe { GetCapture() } == hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
        invalidate(hwnd);
        if (at.0 - from.0).abs().max((at.1 - from.1).abs()) < 1.5 {
            // A click puts the caret there; with a tool on, one beside the table ends the tool.
            if matches!(drag, TableDrag::Tool) && !self.preview.try_borrow().is_ok_and(|preview| preview.table_tool_reaches(from)) {
                self.end_table_tool(hwnd);
            }
            self.begin_text_drag(hwnd, WPARAM(0), LPARAM(position));
            self.cancel_text_drag(hwnd);
            return true;
        }
        if !self.table_command_ready(hwnd) {
            return true;
        }
        let erase = TOOL.get() == Some(TableTool::Erase);
        self.run_edit_key(hwnd, |preview| match &drag {
            TableDrag::Edge(edge, way) => {
                if preview.drag_table_edge(edge, (at.0 - from.0, at.1 - from.1), *way).is_err() {
                    preview.show_notice("크기가 고정되었거나 보호된 표는 크기를 바꿀 수 없습니다.");
                }
            }
            TableDrag::Tool if erase => {
                if preview.erase_table_lines(from, at).is_err() {
                    preview.show_notice("이 표의 선은 지울 수 없습니다.");
                }
            }
            TableDrag::Tool => {
                if preview.draw_table(from, at).is_err() {
                    preview.show_notice("이 위치에는 표를 그릴 수 없습니다.");
                }
            }
        });
        self.refresh_file_view(hwnd);
        true
    }

    /// The pointer over a cell border, or with a tool on; true when it was set.
    pub(super) fn table_pointer(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IDC_CROSS, IDC_SIZENS, IDC_SIZEWE};
        const HTCLIENT: u16 = 1;
        if wparam.0 != hwnd.0 as usize || lparam.0 as u16 != HTCLIENT || self.file_prompt.get() || self.text_drag.get().is_some()
            || window_draw_text_box::text_box_draw_mode()
        {
            return false;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() || !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
            return false;
        }
        let client = LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize);
        let Some((x, y)) = self.page_point(hwnd, crate::render::split_translate(client)) else { return false };
        if TOOL.get().is_some() {
            return set_pointer(IDC_CROSS);
        }
        let Ok(preview) = self.preview.try_borrow() else { return false };
        if preview.has_box_selection() {
            return false;
        }
        match preview.table_edge_at(x, y) {
            Some(edge) => set_pointer(if edge.upright() { IDC_SIZEWE } else { IDC_SIZENS }),
            None => false,
        }
    }
}
