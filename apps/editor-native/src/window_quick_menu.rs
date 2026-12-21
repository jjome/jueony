//! 본문·표 셀·셀 블록의 빠른 메뉴와 키 전용 기능의 메뉴 연결 (N019).
//!
//! 수식, 그림, 글상자, 한 셀 크기 메뉴가 받지 않은 문맥 메뉴 요청을 받는다. 항목은 모두
//! 메뉴 줄에 있는 명령이고, 활성 상태는 메뉴 줄과 같은 판정과 한글 명령 대응표를 따른다.
//! 키로만 실행하던 기능(골라 붙이기, 첨자, F3·F5 등)은 편집·보기 메뉴 항목으로도 실행한다.

use super::*;
use crate::hangul_command_map::{CommandFacts, activation_for};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetMenuState, MF_BYCOMMAND, MF_DISABLED, MF_GRAYED, MF_SEPARATOR,
    MF_STRING,
};
#[cfg(not(test))]
use windows::Win32::UI::WindowsAndMessaging::{TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_WORKAREA, TrackPopupMenu};

/// 빠른 메뉴를 고르는 문서 상태.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum QuickContext {
    Body,
    TableCell,
    CellBlock,
    ReadOnlyView,
    /// 개체 선택's box holds drawing objects or pictures.
    Objects,
}

/// `None`은 구분선이다.
pub(super) type QuickItem = Option<(MenuCommand, PCWSTR)>;

const BODY_ITEMS: &[QuickItem] = &[
    Some((MenuCommand::Cut, w!("잘라내기\tCtrl+X"))),
    Some((MenuCommand::Copy, w!("복사\tCtrl+C"))),
    Some((MenuCommand::Paste, w!("붙여넣기\tCtrl+V"))),
    Some((MenuCommand::PasteChoice, w!("골라 붙이기…\tCtrl+Alt+V"))),
    Some((MenuCommand::DeleteSelection, w!("지우기\tCtrl+E"))),
    Some((MenuCommand::SelectAllBody, w!("전체 선택\tCtrl+A"))),
    None,
    Some((MenuCommand::Bold, w!("굵게\tCtrl+B"))),
    Some((MenuCommand::Italic, w!("기울임\tCtrl+I"))),
    Some((MenuCommand::Underline, w!("밑줄\tCtrl+U"))),
    Some((MenuCommand::CharacterStyle, w!("글자 스타일 적용…"))),
    Some((MenuCommand::ParagraphStyle, w!("문단 스타일 적용…"))),
    None,
    Some((MenuCommand::ParagraphLeft, w!("왼쪽 정렬\tCtrl+Shift+L"))),
    Some((MenuCommand::ParagraphCenter, w!("가운데 정렬\tCtrl+Shift+C"))),
    Some((MenuCommand::ParagraphRight, w!("오른쪽 정렬"))),
    Some((MenuCommand::ParagraphJustify, w!("양쪽 정렬"))),
    Some((MenuCommand::NumberBulletDialog, w!("문단 번호 모양…\tCtrl+K,N"))),
    Some((MenuCommand::ParagraphBullet, w!("문단 글머리표…"))),
    Some((MenuCommand::ParagraphTabs, w!("문단 탭 위치…"))),
    Some((MenuCommand::QuickHangingIndent, w!("빠른 내어쓰기\tShift+Tab"))),
    None,
    Some((MenuCommand::CaptureBodyFormat, w!("본문 모양 복사\tAlt+C"))),
    Some((MenuCommand::ApplyBodyFormat, w!("복사한 본문 모양 적용…"))),
    Some((MenuCommand::NormalCharacterShape, w!("보통 모양\tAlt+Shift+C"))),
    None,
    Some((MenuCommand::InsertTable, w!("표 만들기…\tCtrl+N,T"))),
    Some((MenuCommand::InsertSymbol, w!("문자표…\tCtrl+F10"))),
    Some((MenuCommand::InsertCalendarStampNow, w!("날짜/시간 문자열\tCtrl+K,D"))),
    Some((MenuCommand::AddFootnote, w!("새 각주 삽입\tCtrl+N,N"))),
    Some((MenuCommand::AddEndnote, w!("새 미주 삽입\tCtrl+N,E"))),
    Some((MenuCommand::AddBodyBookmark, w!("책갈피 추가\tCtrl+K,B"))),
    None,
    Some((MenuCommand::Find, w!("찾기…\tCtrl+Q,F"))),
    Some((MenuCommand::Replace, w!("바꾸기…\tCtrl+F2"))),
    Some((MenuCommand::ModelRewrite, w!("선택 본문 수정 제안"))),
];

/// Put after the body (or cell) items when the caret is right before or after a 덧말: Hangul
/// 2024's quick menu ends with "덧말 고치기" and "덧말 지우기" (which keeps the 본말) there, after
/// 단어 뜻 알아보기 with no separator (12-15, a private COM instance's menu read by UI Automation).
const RUBY_ITEMS: &[QuickItem] = &[
    Some((MenuCommand::EditRuby, w!("덧말 고치기(&E)..."))),
    Some((MenuCommand::RemoveRuby, w!("덧말 지우기(&J)"))),
];

const CELL_ITEMS: &[QuickItem] = &[
    Some((MenuCommand::Cut, w!("잘라내기\tCtrl+X"))),
    Some((MenuCommand::Copy, w!("복사\tCtrl+C"))),
    Some((MenuCommand::Paste, w!("붙여넣기\tCtrl+V"))),
    None,
    Some((MenuCommand::ParagraphLeft, w!("왼쪽 정렬\tCtrl+Shift+L"))),
    Some((MenuCommand::ParagraphCenter, w!("가운데 정렬\tCtrl+Shift+C"))),
    Some((MenuCommand::ParagraphRight, w!("오른쪽 정렬"))),
    None,
    Some((MenuCommand::TableCellSize, w!("표·셀 크기…"))),
    Some((MenuCommand::TableCellPadding, w!("셀 안 여백…"))),
    Some((MenuCommand::TableOuterMargin, w!("표 바깥 여백…"))),
    Some((MenuCommand::TableDefaultPadding, w!("표 기본 안 여백…"))),
    Some((MenuCommand::TextDirectionSettings, w!("셀 글자 방향…"))),
    None,
    Some((MenuCommand::InsertTableStrips, w!("줄/칸 추가하기…\tAlt+Insert"))),
    Some((MenuCommand::DeleteTableStrips, w!("줄/칸 지우기…\tAlt+Delete"))),
    Some((MenuCommand::InsertRowAbove, w!("위에 행 넣기"))),
    Some((MenuCommand::InsertRowBelow, w!("아래에 행 넣기"))),
    Some((MenuCommand::InsertColumnLeft, w!("왼쪽에 열 넣기"))),
    Some((MenuCommand::InsertColumnRight, w!("오른쪽에 열 넣기"))),
    Some((MenuCommand::DeleteTableRow, w!("선택한 행 삭제"))),
    Some((MenuCommand::DeleteTableColumn, w!("선택한 열 삭제"))),
    None,
    Some((MenuCommand::MarkMergeStart, w!("병합 시작 셀 지정"))),
    Some((MenuCommand::MergeTableCells, w!("셀 병합\tM"))),
    Some((MenuCommand::SplitTableCells, w!("셀 나누기…"))),
    Some((MenuCommand::SplitTableCell, w!("합친 셀 풀기"))),
    None,
    Some((MenuCommand::CalculateTableCell, w!("표 계산…"))),
    Some((MenuCommand::EditStoredTableFormula, w!("저장 수식과 표시 형식 편집…"))),
    None,
    Some((MenuCommand::SplitTableAtRow, w!("선택한 행 위에서 표 나누기"))),
    Some((MenuCommand::JoinTableWithNext, w!("다음 표 붙이기…"))),
    Some((MenuCommand::TablePagination, w!("표 제목행 및 쪽 나눔…"))),
    None,
    Some((MenuCommand::ToggleCellBlock, w!("셀 블록\tF5"))),
];

const BLOCK_ITEMS: &[QuickItem] = &[
    Some((MenuCommand::Cut, w!("잘라내기\tCtrl+X"))),
    Some((MenuCommand::Copy, w!("복사\tCtrl+C"))),
    Some((MenuCommand::EditCellBlockFocus, w!("현재 셀 편집\tEnter"))),
    Some((MenuCommand::SelectBlockColumns, w!("칸 전체 블록\tF7"))),
    Some((MenuCommand::SelectBlockRows, w!("줄 전체 블록\tF8"))),
    None,
    Some((MenuCommand::MergeTableCells, w!("셀 병합\tM"))),
    Some((MenuCommand::SplitTableCells, w!("셀 나누기…\tS"))),
    Some((MenuCommand::EqualTableRows, w!("선택한 행 높이 같게\tH"))),
    Some((MenuCommand::EqualTableColumns, w!("선택한 열 너비 같게\tW"))),
    Some((MenuCommand::TextDirectionSettings, w!("셀 글자 방향…"))),
    None,
    Some((MenuCommand::AutoFillTable, w!("표 자동 채우기\tA"))),
    Some((MenuCommand::TableBlockSum, w!("블록 합계\tCtrl+Shift+S"))),
    Some((MenuCommand::TableBlockAverage, w!("블록 평균\tCtrl+Shift+A"))),
    Some((MenuCommand::TableBlockProduct, w!("블록 곱\tCtrl+Shift+P"))),
    Some((MenuCommand::SortParagraphs, w!("정렬…"))),
    None,
    Some((MenuCommand::FillTableIntegers, w!("정수 채우기…"))),
    Some((MenuCommand::FillTableDatesDaily, w!("날짜 채우기 (하루씩)…"))),
    Some((MenuCommand::FillTableDatesWeekly, w!("날짜 채우기 (한 주씩)…"))),
    Some((MenuCommand::FillTableDatesMonthly, w!("날짜 채우기 (한 달씩)…"))),
    Some((MenuCommand::FillTableDatesYearly, w!("날짜 채우기 (한 해씩)…"))),
    Some((MenuCommand::FillTableDatesDayInterval, w!("날짜 채우기 (간격 지정)…"))),
    Some((MenuCommand::FillTableFormulas, w!("수식 채우기…"))),
    Some((MenuCommand::FillTableFormulaValues, w!("계산값 채우기…"))),
    Some((MenuCommand::FillTableCopies, w!("같은 값 채우기…"))),
    None,
    Some((MenuCommand::InsertTableStrips, w!("줄/칸 추가하기…\tAlt+Insert"))),
    Some((MenuCommand::DeleteTableStrips, w!("줄/칸 지우기…\tAlt+Delete"))),
    Some((MenuCommand::DeleteTableCells, w!("셀 지우기\tCtrl+E"))),
    None,
    Some((MenuCommand::ToggleCellBlock, w!("셀 블록 넓히기\tF5"))),
];

const READ_ONLY_ITEMS: &[QuickItem] = &[
    Some((MenuCommand::Copy, w!("복사\tCtrl+C"))),
    Some((MenuCommand::SelectAllBody, w!("전체 선택\tCtrl+A"))),
    None,
    Some((MenuCommand::Find, w!("찾기…\tCtrl+Q,F"))),
];

const OBJECT_ITEMS: &[QuickItem] = &[
    Some((MenuCommand::ObjectProperties, w!("개체 속성…\tP"))),
    Some((MenuCommand::ShapeAddText, w!("도형 안에 글자 넣기"))),
    None,
    Some((MenuCommand::GroupObjects, w!("개체 묶기\tG"))),
    Some((MenuCommand::UngroupObjects, w!("개체 풀기\tU"))),
    None,
    Some((MenuCommand::EditChartData, w!("차트 데이터 편집…"))),
    Some((MenuCommand::ChangeChartKind, w!("차트 종류 변경…"))),
    Some((MenuCommand::ChartParts, w!("차트 구성 요소…"))),
    Some((MenuCommand::ChartDesign, w!("차트 레이아웃과 스타일…"))),
    Some((MenuCommand::ChartFormat, w!("차트 요소 서식…"))),
    Some((MenuCommand::ChartSeries, w!("차트 계열과 추세선…"))),
    Some((MenuCommand::EditTextArt, w!("글맵시 고치기…"))),
    None,
    Some((MenuCommand::EditPolygonPoints, w!("다각형 편집"))),
    Some((MenuCommand::TogglePolygonClosed, w!("다각형 열기/닫기"))),
    None,
    Some((MenuCommand::ConnectorToStraight, w!("직선 연결선으로 바꾸기"))),
    Some((MenuCommand::ConnectorToBent, w!("꺾인 연결선으로 바꾸기"))),
    Some((MenuCommand::ConnectorToCurved, w!("구부러진 연결선으로 바꾸기"))),
    None,
    Some((MenuCommand::ObjectTreatAsChar, w!("글자처럼 취급"))),
    Some((MenuCommand::ObjectWrapSquare, w!("어울림"))),
    Some((MenuCommand::ObjectWrapTopBottom, w!("자리 차지"))),
    Some((MenuCommand::ObjectWrapFront, w!("글 앞으로"))),
    Some((MenuCommand::ObjectWrapBehind, w!("글 뒤로"))),
    None,
    Some((MenuCommand::ObjectForward, w!("앞으로"))),
    Some((MenuCommand::ObjectToFront, w!("맨 앞으로"))),
    Some((MenuCommand::ObjectBackward, w!("뒤로"))),
    Some((MenuCommand::ObjectToBack, w!("맨 뒤로"))),
    None,
    Some((MenuCommand::CopyObjectLook, w!("개체 모양 복사…"))),
    Some((MenuCommand::PasteObjectLook, w!("개체 모양 붙이기"))),
    Some((MenuCommand::SetNewObjectLook, w!("새 그리기 속성으로"))),
];

pub(super) const fn quick_items(context: QuickContext) -> &'static [QuickItem] {
    match context {
        QuickContext::Body => BODY_ITEMS,
        QuickContext::TableCell => CELL_ITEMS,
        QuickContext::CellBlock => BLOCK_ITEMS,
        QuickContext::ReadOnlyView => READ_ONLY_ITEMS,
        QuickContext::Objects => OBJECT_ITEMS,
    }
}

/// The quick menu for `context`; with the caret beside a 덧말 (body or cell), its 고치기 and 지우기
/// come last, as in Hangul 2024.
pub(super) fn quick_items_beside_ruby(context: QuickContext, ruby: bool) -> Vec<QuickItem> {
    let ruby = ruby && matches!(context, QuickContext::Body | QuickContext::TableCell);
    quick_items(context).iter().chain(if ruby { RUBY_ITEMS } else { &[] }).copied().collect()
}

struct QuickPopup(HMENU);

impl Drop for QuickPopup {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

impl QuickPopup {
    fn build(items: &[QuickItem]) -> Result<Self> {
        let popup = Self(unsafe { CreatePopupMenu()? });
        for item in items {
            match item {
                Some((command, label)) => unsafe { AppendMenuW(popup.0, MF_STRING, *command as usize, *label)? },
                None => unsafe { AppendMenuW(popup.0, MF_SEPARATOR, 0, PCWSTR::null())? },
            }
        }
        Ok(popup)
    }

    fn enabled(&self, command: MenuCommand) -> bool {
        let state = unsafe { GetMenuState(self.0, command as u32, MF_BYCOMMAND) };
        state != u32::MAX && state & (MF_GRAYED.0 | MF_DISABLED.0) == 0
    }

    #[cfg(not(test))]
    fn track(&self, owner: HWND, point: POINT, items: &[QuickItem]) -> Option<MenuCommand> {
        let selected = unsafe {
            TrackPopupMenu(self.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_WORKAREA,
                point.x, point.y, None, owner, None)
        };
        items.iter().flatten().map(|(command, _)| *command).find(|command| selected.0 as usize == *command as usize)
    }

    /// 시험은 모달 메뉴 대신 미리 고른 항목을 쓴다. 꺼진 항목은 고를 수 없다.
    #[cfg(test)]
    fn track(&self, owner: HWND, point: POINT, items: &[QuickItem]) -> Option<MenuCommand> {
        TEST_QUICK_ANCHOR.set(Some((owner, point)));
        let choice = TEST_QUICK_CHOICE.take()?;
        items.iter().flatten().map(|(command, _)| *command).find(|command| *command == choice && self.enabled(*command))
    }
}

#[cfg(test)]
thread_local! {
    static TEST_QUICK_CHOICE: Cell<Option<MenuCommand>> = const { Cell::new(None) };
    static TEST_QUICK_STATES: RefCell<Vec<(MenuCommand, bool)>> = const { RefCell::new(Vec::new()) };
    /// 빠른 메뉴를 띄울 소유 창과 화면 좌표(N023 배율 시험).
    static TEST_QUICK_ANCHOR: Cell<Option<(HWND, POINT)>> = const { Cell::new(None) };
}

impl WindowState {
    /// 대응표의 활성화 판정에 쓰는 현재 문서 상태.
    pub(super) fn command_facts(&self, preview: &Preview) -> CommandFacts {
        let object_selected = preview.has_picture_focus() || preview.selected_equation().is_some()
            || preview.visible_selected_text_box().is_some() || preview.has_rectangle_focus()
            || preview.has_ordered_object_selection();
        let table_cell = preview.cell_has_focus() || preview.cell_view_active() || preview.selected_merged_cell().is_some();
        CommandFacts {
            modal: self.file_prompt.get(),
            composing: self.tsf_is_composing(),
            editable: self.active_document_allows_cell_edit(),
            read_only_view: preview.has_read_only_body_span() || preview.has_read_only_direct_objects(),
            body_text: !table_cell && !object_selected,
            body_selection: preview.has_ctrl_t_body_selection(),
            table_cell,
            cell_caret: preview.cell_has_focus(),
            cell_block: preview.direct_cell_block_for_size_shortcut(),
            object_selected,
        }
    }

    pub(super) fn quick_context(&self, preview: &Preview) -> Option<QuickContext> {
        let facts = self.command_facts(preview);
        if facts.read_only_view {
            Some(QuickContext::ReadOnlyView)
        } else if facts.object_selected {
            // 개체 선택으로 고른 개체는 묶기·풀기 메뉴, 하나만 누른 개체는 수식·그림·글상자 메뉴가 맡는다.
            (preview.has_box_selection() && preview.boxed_table().is_none()).then_some(QuickContext::Objects)
        } else if facts.cell_block {
            Some(QuickContext::CellBlock)
        } else if facts.table_cell {
            Some(QuickContext::TableCell)
        } else {
            Some(QuickContext::Body)
        }
    }

    /// `WM_CONTEXTMENU`의 마지막 처리기. 오른쪽 단추, Shift+F10과 메뉴 키를 받는다.
    pub(super) fn quick_context_menu(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> bool {
        if input.0 != hwnd.0 as usize || self.file_prompt.get() || !self.canvas_context_ready(hwnd)
            || self.paint_error.get().is_some()
        {
            return false;
        }
        let point = if position.0 == -1 {
            self.caret_screen_point(hwnd).or_else(|| self.document_anchor_point(hwnd))
        } else {
            // 쪽 바깥의 오른쪽 단추는 받지 않는다.
            self.canvas_context_anchor(hwnd, input, position).filter(|point| {
                self.preview.try_borrow().is_ok_and(|preview| self.canvas_context_page_point(hwnd, *point, &preview).is_some())
            })
        };
        let Some(point) = point else { return false };
        let capture = || -> Option<(QuickContext, DocumentVersion)> {
            let preview = self.preview.try_borrow().ok()?;
            Some((self.quick_context(&preview)?, preview.document_version()))
        };
        let Some((context, version)) = capture() else { return false };
        // Beside a 덧말, in the body or a cell, Hangul's quick menu ends with its 고치기 and 지우기.
        let ruby = self.preview.try_borrow().is_ok_and(|preview| preview.caret_beside_ruby());
        let items = quick_items_beside_ruby(context, ruby);
        let items = items.as_slice();
        let Ok(popup) = QuickPopup::build(items) else {
            self.set_notice(hwnd, "빠른 메뉴를 열 수 없습니다.");
            return true;
        };
        self.refresh_quick_popup(&popup, context, items);
        let tab_epoch = self.manual_model_tab_epoch.get();

        self.file_prompt.set(true);
        let chosen = popup.track(hwnd, point, items);
        self.end_file_prompt(hwnd);
        if let Some(command) = chosen {
            let current = self.canvas_context_ready(hwnd) && self.manual_model_tab_epoch.get() == tab_epoch
                && capture() == Some((context, version));
            if current {
                self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
            } else {
                self.set_notice(hwnd, "메뉴를 연 뒤 문서나 선택이 바뀌었습니다.");
            }
        }
        true
    }

    /// 현재 캐럿의 아래쪽 끝을 화면 좌표로 돌려준다. 보이지 않으면 `None`.
    pub(super) fn caret_screen_point(&self, hwnd: HWND) -> Option<POINT> {
        let preview = self.preview.try_borrow().ok()?;
        let snapshot = preview.tsf_text_snapshot().ok()?;
        let caret = preview.active_caret_at(snapshot.caret).ok()?;
        if preview.page()?.index != caret.page_index {
            return None;
        }
        let size = self.document_client_size(hwnd)?;
        let scale = dpi(hwnd);
        let viewport = viewport_in_screen(hwnd, size, scale, self.document_client_left(hwnd))?;
        let tabs = self.tab_height.get();
        let point = ClientPoint::visible_page_point(
            (size.width, size.height.checked_sub(tabs)?), scale, self.view.get(), preview.sheet(),
            (caret.x, caret.y + caret.height),
        )?;
        Some(POINT {
            x: viewport.left.checked_add(point.x)?,
            y: viewport.top.checked_add(i32::try_from(tabs).ok()?)?.checked_add(point.y)?,
        })
    }

    /// 캐럿이 보이지 않을 때 쓰는 문서 영역의 왼쪽 위 기준점.
    pub(super) fn document_anchor_point(&self, hwnd: HWND) -> Option<POINT> {
        let size = self.document_client_size(hwnd)?;
        let scale = dpi(hwnd);
        let viewport = viewport_in_screen(hwnd, size, scale, self.document_client_left(hwnd))?;
        let inset = i32::try_from(24 * scale / 96).ok()?;
        Some(POINT {
            x: viewport.left.checked_add(inset)?,
            y: viewport.top.checked_add(i32::try_from(self.tab_height.get()).ok()?)?.checked_add(inset)?,
        })
    }

    /// 키로만 실행하던 기능의 메뉴 항목과 대응표 창.
    pub(super) fn run_hangul_menu_command(&self, hwnd: HWND, command: MenuCommand) {
        use jueony_editor_native::BodyScript;

        match command {
            MenuCommand::PasteChoice => self.open_paste_choice(hwnd),
            MenuCommand::DeleteSelection if self.preview.try_borrow().is_ok_and(|preview| preview.table_block_active()) =>
                self.delete_table_cells(hwnd),
            MenuCommand::DeleteSelection => {
                if !self.tsf_is_composing() {
                    self.run_edit_key(hwnd, Preview::erase_selection);
                }
            }
            MenuCommand::FindNext => self.repeat_document_find(hwnd, false),
            MenuCommand::ToggleCellBlock => {
                if !self.tsf_is_composing() {
                    self.run_edit_key(hwnd, |preview| { preview.press_cell_block(); });
                }
            }
            MenuCommand::ExpandBlockSelection => {
                if !self.tsf_is_composing() {
                    self.run_edit_key(hwnd, Preview::expand_block_selection);
                }
            }
            MenuCommand::BodySuperscript => self.run_body_format_shortcut(hwnd, |preview| {
                preview.change_selected_body_script(Some(BodyScript::Superscript));
            }),
            MenuCommand::BodySubscript => self.run_body_format_shortcut(hwnd, |preview| {
                preview.change_selected_body_script(Some(BodyScript::Subscript));
            }),
            MenuCommand::BodySizeLarger => self.run_body_format_shortcut(hwnd, |preview| {
                preview.adjust_selected_body_size(100);
            }),
            MenuCommand::BodySizeSmaller => self.run_body_format_shortcut(hwnd, |preview| {
                preview.adjust_selected_body_size(-100);
            }),
            MenuCommand::ZoomIn => self.change_view(hwnd, |view, width, height, sheet| view.change_zoom(1.0, width, height, sheet)),
            MenuCommand::ZoomOut => self.change_view(hwnd, |view, width, height, sheet| view.change_zoom(-1.0, width, height, sheet)),
            // 화면을 굴리며 이동 (Hangul's MoveScrollUp/Down, no key of its own): the screen rolls a
            // line and the caret stays, unlike Ctrl+Up/Down, which go to the next paragraph.
            MenuCommand::ScrollLineUp => self.change_view(hwnd, |view, width, height, sheet| view.scroll(0.0, -1.0, width, height, sheet)),
            MenuCommand::ScrollLineDown => self.change_view(hwnd, |view, width, height, sheet| view.scroll(0.0, 1.0, width, height, sheet)),
            MenuCommand::RecalcPageCount => self.recalc_page_count(hwnd),
            MenuCommand::NextDocumentTab => self.cycle_document_tab(hwnd, false),
            MenuCommand::PreviousDocumentTab => self.cycle_document_tab(hwnd, true),
            MenuCommand::ShowShortcutMatrix => self.show_reference_table(
                hwnd, "단축키 일람", "영역별 단축키 동작입니다. 방향키로 넘겨 읽습니다.",
                &crate::shortcut_matrix::shortcut_matrix_text(),
            ),
            MenuCommand::ShowHangulCommandMap => self.show_reference_table(
                hwnd, "한글 명령 대응표", "한글 2024 명령과 Jueony 명령의 대응입니다. 방향키로 넘겨 읽습니다.",
                &crate::hangul_command_map::command_map_text(),
            ),
            MenuCommand::SelectBlockColumns | MenuCommand::SelectBlockRows => {
                if !self.tsf_is_composing() {
                    let columns = command == MenuCommand::SelectBlockColumns;
                    self.run_edit_key(hwnd, |preview| { preview.extend_direct_cell_block_line(columns); });
                }
            }
            MenuCommand::QuickHangingIndent => self.run_body_format_shortcut(hwnd, Preview::quick_hanging_indent),
            MenuCommand::NormalCharacterShape => self.run_body_format_shortcut(hwnd, Preview::set_plain_selected_character_shape),
            MenuCommand::InsertColumnBreak => self.insert_column_break(hwnd),
            MenuCommand::InsertMultiColumnBreak => self.insert_column_settings_break(hwnd),
            MenuCommand::MultiColumnBreakDialog => self.insert_multi_column_break(hwnd),
            MenuCommand::PreviousCaretPosition => self.jump_caret_history(hwnd, true),
            MenuCommand::NextCaretPosition => self.jump_caret_history(hwnd, false),
            MenuCommand::ToggleBasicToolbar => self.toggle_tool_bar(hwnd, crate::customize::BASIC),
            MenuCommand::ToggleFormatToolbar => self.toggle_tool_bar(hwnd, crate::customize::FORMAT),
            MenuCommand::CustomizeToolbars => self.customize_toolbars(hwnd),
            _ => {}
        }
    }

    /// Ctrl+Shift+Enter: 쪽 나누기와 같은 보호·조합·대상 검사를 거친 단 나누기.
    fn insert_column_break(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 단을 나누세요.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 단을 나눌 수 없습니다.");
        }
        self.cancel_text_drag(hwnd);
        self.run_body_format_shortcut(hwnd, |preview| {
            if preview.insert_column_break() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    /// Ctrl+Alt+Enter: 한글처럼 묻지 않고 지금 단 설정 그대로 캐럿 뒤에 새 단 영역을 연다.
    fn insert_column_settings_break(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 단 설정을 나누세요.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 단 설정을 나눌 수 없습니다.");
        }
        self.cancel_text_drag(hwnd);
        self.run_body_format_shortcut(hwnd, |preview| {
            if preview.insert_column_settings_break() {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    /// 다단 설정 나누기 창(메뉴): 캐럿 뒤를 새 단 영역으로 나눈다. 단 수와 간격을 묻고, 지금
    /// 영역이 다단이면 한 단을, 한 단이면 두 단을 먼저 제안한다.
    fn insert_multi_column_break(&self, hwnd: HWND) {
        if self.tsf_is_composing() {
            return self.set_notice(hwnd, "한글 조합을 마친 뒤 다단 설정을 나누세요.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에서는 다단 설정을 나눌 수 없습니다.");
        }
        // N020: 입력 창을 열기 전에 남은 한글 입력을 반영하고, 이미 다른 입력 창이 열려 있으면
        // 두 번째 창을 띄우지 않는다. 창이 열린 동안에는 같은 표시로 다른 명령·입력을 막는다.
        if self.file_prompt.get() || !self.drain_tsf(hwnd, false) || self.tsf_is_composing() {
            return;
        }
        self.cancel_text_drag(hwnd);
        let captured = self.preview.borrow().multi_column_break_target();
        let Ok((target, (count, gap))) = captured else {
            return self.set_notice(hwnd, "개체나 필드가 없는 본문 문단에 캐럿을 놓고 다단 설정을 나누세요.");
        };
        let proposal = if count >= 2 {
            (1, jueony_editor_native::PageLength(0))
        } else {
            (2, if gap.0 == 0 { jueony_editor_native::PageLength(1200) } else { gap })
        };
        self.file_prompt.set(true);
        let value = crate::story_dialog::edit_single_line(
            hwnd, "다단 설정 나누기", "새 단 영역의 단 수(1–255), 간격(HWPUNIT, 1단이면 0)",
            &format!("{}, {}", proposal.0, proposal.1.0),
        );
        // 적용 경로는 열린 입력 창이 없을 때만 돈다. 창을 닫은 뒤 바로 표시를 내린다.
        self.end_file_prompt(hwnd);
        let value = match value {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "다단 설정 나누기 창을 열 수 없습니다."),
        };
        let Some((count, gap)) = parse_section_columns(&value) else {
            return self.set_notice(hwnd, "단 수와 간격을 쉼표로 구분한 정수로 입력하세요. 1단의 간격은 0입니다.");
        };
        self.run_body_format_shortcut(hwnd, |preview| {
            if preview.insert_captured_multi_column_break(target, count, gap) {
                let mut view = self.view.get();
                view.reset_scroll();
                self.view.set(view);
            }
        });
    }

    fn show_reference_table(&self, hwnd: HWND, title: &str, label: &str, text: &str) {
        if self.file_prompt.replace(true) {
            return;
        }
        if self.drain_tsf(hwnd, false) && !self.tsf_is_composing() {
            if let Err(error) = crate::story_dialog::inspect_text(hwnd, title, label, text) {
                self.set_notice(hwnd, error.to_string());
            }
        } else {
            self.set_notice(hwnd, "한글 입력 조합을 마친 뒤 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    /// N047: 설치 폴더에 함께 배포한 라이선스·제3자 고지 파일을 읽기 전용으로 보여 준다.
    pub(super) fn show_license_notice(&self, hwnd: HWND, view: crate::license_notices::NoticeView) {
        let text = crate::license_notices::install_folder()
            .and_then(|folder| crate::license_notices::notice_text(view, &folder));
        match text {
            Ok(text) => self.show_reference_table(hwnd, view.title(), "설치본에 함께 배포한 원문입니다. 방향키로 넘겨 읽습니다.", &text),
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    /// 편집 메뉴에 새로 넣은 키 전용 기능의 활성 상태. `prepare_edit_menu`가 부른다.
    pub(super) fn refresh_hangul_edit_items(&self, menu: HMENU, preview: Option<&Preview>) {
        for (command, available) in self.hangul_edit_item_states(preview) {
            command.set_available(menu, available);
        }
    }

    /// 편집 메뉴와 빠른 메뉴가 함께 쓰는 새 항목의 활성 상태.
    pub(super) fn hangul_edit_item_states(&self, preview: Option<&Preview>) -> [(MenuCommand, bool); 18] {
        let mut states = [
            MenuCommand::PasteChoice, MenuCommand::DeleteSelection, MenuCommand::FindNext, MenuCommand::ToggleCellBlock,
            MenuCommand::ExpandBlockSelection, MenuCommand::BodySuperscript, MenuCommand::BodySubscript,
            MenuCommand::BodySizeLarger, MenuCommand::BodySizeSmaller, MenuCommand::SelectBlockColumns,
            MenuCommand::SelectBlockRows, MenuCommand::QuickHangingIndent, MenuCommand::NormalCharacterShape,
            MenuCommand::InsertColumnBreak, MenuCommand::PreviousCaretPosition, MenuCommand::NextCaretPosition,
            MenuCommand::InsertMultiColumnBreak, MenuCommand::MultiColumnBreakDialog,
        ].map(|command| (command, false));
        let Some(preview) = preview else { return states };
        let facts = CommandFacts { modal: false, ..self.command_facts(preview) };
        let holds = |command: MenuCommand| activation_for(command).is_none_or(|activation| activation.holds(facts));
        let document = preview.document_version().document;
        let searched = self.find_inputs.try_borrow().is_ok_and(|inputs| {
            !inputs.query.is_empty() && inputs.last_search.is_some_and(|(searched, _)| searched == document)
        }) || super::window_story_tools::repeats_go_to();
        let format = holds(MenuCommand::BodySuperscript);
        let block = facts.editable && !facts.composing && preview.direct_cell_block_for_size_shortcut();
        let history = |back| !facts.read_only_view && super::window_hangul_shortcuts::caret_history_has(document, back);
        for (command, available) in &mut states {
            *available = match *command {
                MenuCommand::PasteChoice => (holds(*command) && preview.can_paste_choice()) || (!cfg!(test) && facts.editable && preview.can_paste_piece()),
                MenuCommand::FindNext => searched && !facts.read_only_view,
                MenuCommand::ToggleCellBlock => holds(*command) && (preview.cell_has_focus() || preview.cell_view_active()),
                MenuCommand::ExpandBlockSelection => holds(*command) && !preview.cell_view_active() && preview.text_snapshot().is_ok(),
                MenuCommand::BodySuperscript | MenuCommand::BodySubscript | MenuCommand::BodySizeLarger
                | MenuCommand::BodySizeSmaller => format,
                MenuCommand::SelectBlockColumns | MenuCommand::SelectBlockRows => block,
                MenuCommand::QuickHangingIndent => holds(*command) && preview.can_quick_hanging_indent(),
                MenuCommand::NormalCharacterShape => holds(*command),
                MenuCommand::InsertColumnBreak => holds(*command) && preview.can_insert_column_break(),
                MenuCommand::InsertMultiColumnBreak | MenuCommand::MultiColumnBreakDialog => holds(*command) && preview.can_insert_multi_column_break(),
                MenuCommand::PreviousCaretPosition => history(true),
                MenuCommand::NextCaretPosition => history(false),
                _ => holds(*command),
            };
        }
        states
    }

    /// 임의 명령 목록의 켜짐 상태. 도구 상자가 빠른 메뉴와 같은 판정을 쓰도록 한다.
    pub(super) fn command_states(&self, commands: &[MenuCommand]) -> Option<Vec<bool>> {
        if self.file_prompt.get() {
            return Some(vec![false; commands.len()]);
        }
        let items: Vec<QuickItem> = commands.iter().map(|command| Some((*command, w!("·")))).collect();
        let popup = QuickPopup::build(&items).ok()?;
        let context = self.preview.try_borrow().ok()
            .and_then(|preview| self.quick_context(&preview))
            .unwrap_or(QuickContext::Body);
        self.refresh_quick_popup(&popup, context, &items);
        Some(commands.iter().map(|command| popup.enabled(*command)).collect())
    }

    /// 메뉴 줄의 편집 메뉴와 같은 판정으로 항목을 켜고 끈다.
    fn refresh_quick_popup(&self, popup: &QuickPopup, context: QuickContext, items: &[QuickItem]) {
        let Ok(preview) = self.preview.try_borrow() else { return };
        crate::document_menu::refresh_edit_popup(popup.0, Some(&*preview), || self.active_document_allows_cell_edit());
        let facts = self.command_facts(&preview);
        // 열려 있는 동안의 판정이므로 메뉴 자체는 대화상자로 치지 않는다.
        let facts = CommandFacts { modal: false, ..facts };
        MenuCommand::Paste.set_available(popup.0, facts.editable
            && (WindowsClipboard::paste_format().is_some_and(|format| preview.can_paste_format(format))
                || (!cfg!(test) && crate::clipboard::holds_anything() && preview.can_paste_piece())));
        MenuCommand::PasteChoice.set_available(popup.0, facts.editable
            && (preview.can_paste_choice() || (!cfg!(test) && preview.can_paste_piece())));
        let insertion = facts.editable && preview.body_insertion().is_ok();
        MenuCommand::AddFootnote.set_available(popup.0, insertion);
        MenuCommand::AddEndnote.set_available(popup.0, insertion);
        MenuCommand::ApplyBodyFormat.set_available(popup.0, facts.editable && preview.review_format_copy().is_ok());
        MenuCommand::GroupObjects.set_available(popup.0, facts.editable && preview.boxed_object_count() >= 2);
        MenuCommand::UngroupObjects.set_available(popup.0, facts.editable && preview.boxed_group().is_some());
        for command in [MenuCommand::EditPolygonPoints, MenuCommand::TogglePolygonClosed, MenuCommand::ConnectorToStraight,
            MenuCommand::ConnectorToBent, MenuCommand::ConnectorToCurved] {
            command.set_available(popup.0, facts.editable && self.object_tool_available(command).unwrap_or(true));
        }
        for command in [MenuCommand::EditChartData, MenuCommand::ChangeChartKind, MenuCommand::ChartParts, MenuCommand::ChartDesign,
            MenuCommand::ChartFormat, MenuCommand::ChartSeries, MenuCommand::EditTextArt] {
            command.set_available(popup.0, facts.editable && self.drawn_content_available(command).unwrap_or(true));
        }
        if context == QuickContext::CellBlock {
            // 셀 블록의 복사는 표 전체 선택에서만 클립보드에 쓴다.
            MenuCommand::Copy.set_available(popup.0, preview.selected_whole_table_for_copy().is_some());
        }
        for (command, available) in self.hangul_edit_item_states(Some(&*preview)) {
            if !available {
                command.set_available(popup.0, false);
            }
        }
        for (command, _) in items.iter().flatten() {
            let allowed = match context {
                // 읽기 선택에서는 메뉴 명령 처리기가 받는 명령만 켠다.
                QuickContext::ReadOnlyView => {
                    independent_section_selection_menu(*command)
                        || (preview.has_read_only_body_span()
                            && matches!(command, MenuCommand::Copy | MenuCommand::SelectAllBody))
                }
                _ => activation_for(*command).is_none_or(|activation| activation.holds(facts)),
            };
            if !allowed {
                command.set_available(popup.0, false);
            }
        }
        #[cfg(test)]
        TEST_QUICK_STATES.set(items.iter().flatten().map(|(command, _)| (*command, popup.enabled(*command))).collect());
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) fn choose_quick_item_in_test(command: MenuCommand) {
    TEST_QUICK_CHOICE.set(Some(command));
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) fn quick_states_in_test() -> Vec<(MenuCommand, bool)> {
    TEST_QUICK_STATES.take()
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) fn quick_anchor_in_test() -> Option<(HWND, POINT)> {
    TEST_QUICK_ANCHOR.take()
}

#[cfg(test)]
mod item_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn n019_quick_menus_list_installed_commands_once_per_context() {
        for context in [QuickContext::Body, QuickContext::TableCell, QuickContext::CellBlock, QuickContext::ReadOnlyView, QuickContext::Objects] {
            let items = quick_items(context);
            let mut seen = HashSet::new();
            assert!(items.first().is_some_and(Option::is_some) && items.last().is_some_and(Option::is_some));
            for pair in items.windows(2) {
                assert!(pair[0].is_some() || pair[1].is_some(), "{context:?} has adjacent separators");
            }
            for (command, _) in items.iter().flatten() {
                assert!(seen.insert(*command as u16), "{context:?} lists {command:?} twice");
                assert_eq!(MenuCommand::from_window_message(WPARAM(*command as usize), LPARAM(0)), Some(*command));
            }
            let popup = QuickPopup::build(items).unwrap();
            for (command, _) in items.iter().flatten() {
                assert!(popup.enabled(*command), "{command:?} starts enabled before the state refresh");
            }
        }
    }

    /// Hangul 2024 (12-15, its quick menu read by UI Automation in a private COM instance, the
    /// caret right after and right before a 덧말): the menu ends with 덧말 고치기 and 덧말 지우기.
    #[test]
    fn a_rubys_items_end_the_quick_menu_beside_it() {
        for context in [QuickContext::Body, QuickContext::TableCell] {
            let items = quick_items_beside_ruby(context, true);
            let commands: Vec<MenuCommand> = items.iter().flatten().map(|(command, _)| *command).collect();
            assert_eq!(commands[commands.len() - 2..], [MenuCommand::EditRuby, MenuCommand::RemoveRuby], "{context:?}");
            assert_eq!(items.len(), quick_items(context).len() + 2);
            assert_eq!(items[..quick_items(context).len()], *quick_items(context));
            assert!(QuickPopup::build(&items).is_ok());
            assert_eq!(quick_items_beside_ruby(context, false), quick_items(context));
        }
        for context in [QuickContext::CellBlock, QuickContext::ReadOnlyView, QuickContext::Objects] {
            assert_eq!(quick_items_beside_ruby(context, true), quick_items(context));
        }
    }

    #[test]
    fn n019_read_only_quick_menu_only_offers_commands_the_dispatcher_accepts() {
        for (command, _) in READ_ONLY_ITEMS.iter().flatten() {
            assert!(
                independent_section_selection_menu(*command)
                    || matches!(command, MenuCommand::Copy | MenuCommand::SelectAllBody),
                "{command:?} is refused while a read-only selection is active",
            );
        }
    }
}
