use super::*;
use crate::document_tabs::DocumentTabId;
use crate::page_setup_dialog::{format_mm, parse_mm};
use crate::preview::table_cell_size::TableCellTarget;
use jueony_editor_native::PageLength;

const TITLE: &str = "표·셀 크기";
const MERGED_NUMBER: &str = "병합 셀 문단 선택";
const MERGED_REPLACE: &str = "병합 셀 문단 교체";
const MERGED_STALE: &str = "병합 셀 문단을 선택했을 때의 대상이 변경되었습니다.";
const MANUAL_SUBDIVISION_CHOICES: &str = "행×열을 입력하세요. 각 축은 1~8이며, 1x1은 제외합니다.";

struct TableCellSizeContext {
    tab: Option<DocumentTabId>,
    point: POINT,
    target: TableCellTarget,
}

pub(super) fn parse_manual_subdivision(choice: &str) -> Option<(u16, u16)> {
    let [rows @ b'1'..=b'9', b'x', columns @ b'1'..=b'9'] = choice.trim().as_bytes() else {
        return None;
    };
    let (rows, columns) = (u16::from(*rows - b'0'), u16::from(*columns - b'0'));
    jueony_editor_native::supports_body_cell_subdivision_dimensions(rows, columns).then_some((rows, columns))
}

impl WindowState {
    pub(super) fn run_join_table_with_next(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let proposed = self.preview.borrow().next_table_join_target();
        let Some((target, rear)) = proposed else {
            return self.set_notice(hwnd, "붙일 수 있는 다음 표가 있는 일반 본문 표의 셀을 선택하세요.");
        };
        let end = rear.anchor.index + 1;
        let prompt: Vec<u16> = format!("본문 문단 {}의 표에 문단 {end}의 다음 표를 붙일까요?\n사이의 빈 구분 문단 {}이 제거됩니다.", end - 2, end - 1)
            .encode_utf16().chain([0]).collect();
        self.file_prompt.set(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("다음 표 붙이기"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        self.file_prompt.set(false);
        if answer != IDYES {
            return;
        }
        if tab != self.active_document_tab() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "표를 선택했을 때의 대상이 변경되었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.join_selected_with_next(target, rear) {
            Ok(()) => (),
            Err(DocumentError::StaleVersion) => preview.show_notice("표를 선택했을 때의 대상이 변경되었습니다."),
            Err(_) => preview.show_notice("다음 표의 구조나 위치가 달라 붙일 수 없습니다."),
        });
    }

    pub(super) fn run_split_table_at_row(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let target = self.preview.borrow().manual_table_row_split_target();
        let Some(target) = target else {
            return self.set_notice(hwnd, "나눌 HWP 또는 HWPX 표의 둘째 행 셀을 선택하세요.");
        };
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "잠긴 문서는 편집할 수 없습니다.");
        }
        let current_source = self.preview.borrow().view_source();
        let source = match current_source {
            Ok(source) => Some(source),
            Err(jueony_editor_native::FileError::NoFileBinding) => None,
            Err(_) => return self.set_notice(hwnd, "원본 문서를 다시 여세요."),
        };
        self.file_prompt.set(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), w!("선택한 행 위에서 표를 두 개로 나눌까요?"),
                w!("표 나누기"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        self.file_prompt.set(false);
        if answer != IDYES {
            return;
        }
        if tab != self.active_document_tab() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "표를 선택했을 때의 대상이 변경되었습니다.");
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "잠긴 문서는 편집할 수 없습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            let unchanged = match preview.view_source() {
                Ok(current) => Some(&current) == source.as_ref(),
                Err(jueony_editor_native::FileError::NoFileBinding) => source.is_none(),
                Err(_) => false,
            };
            if !unchanged {
                return preview.show_notice("표를 선택했을 때의 대상이 변경되었습니다.");
            }
            match preview.split_manually_selected_table_at_row(target) {
                Ok(()) => (),
                Err(DocumentError::StaleVersion) => preview.show_notice("표를 선택했을 때의 대상이 변경되었습니다."),
                Err(_) => preview.show_notice("선택한 표는 이 위치에서 나눌 수 없습니다."),
            }
        });
    }

    pub(super) fn run_body_cell_subdivision(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        if self.preview.borrow().preferred_format() == jueony_editor_native::DocumentFormat::Hwp {
            return self.run_hwp_cell_subdivision(hwnd);
        }
        let target = self.preview.borrow().body_cell_subdivision_target();
        let Some(target) = target else {
            return self.set_notice(hwnd, "HWPX 본문의 비병합 셀에 캐럿을 놓으세요.");
        };
        self.file_prompt.set(true);
        let choice = crate::story_dialog::edit_single_line(hwnd, "셀 행·열 분할",
            MANUAL_SUBDIVISION_CHOICES, "");
        self.file_prompt.set(false);
        unsafe { let _ = SetFocus(Some(hwnd)); }
        let choice = match choice {
            Ok(Some(choice)) => choice,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some((rows, columns)) = parse_manual_subdivision(&choice) else {
            return self.set_notice(hwnd, MANUAL_SUBDIVISION_CHOICES);
        };
        if tab != self.active_document_tab() {
            return self.set_notice(hwnd, "선택한 셀이 변경되었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.subdivide_selected_body_cell(target, rows, columns) {
            Ok(()) => preview.show_notice("선택한 셀을 나눴습니다."),
            Err(DocumentError::StaleVersion) => preview.show_notice("선택한 셀이 변경되었습니다."),
            Err(_) => preview.show_notice("선택한 표 또는 셀은 이 분할을 지원하지 않습니다."),
        });
    }

    fn run_hwp_cell_subdivision(&self, hwnd: HWND) {
        let Some(scope) = self.subdivision_thirds_scope() else {
            return self.set_notice(hwnd, "편집 가능한 HWP 문서 탭에서 셀을 선택하세요.");
        };
        let sealed = self.preview.borrow().capture_hwp_subdivision_selection(scope.clone());
        let Ok(sealed) = sealed else {
            return self.set_notice(hwnd, "HWP 본문의 비병합 셀에 캐럿을 놓으세요.");
        };
        self.file_prompt.set(true);
        let choice = crate::story_dialog::edit_single_line(hwnd, "셀 행·열 분할",
            MANUAL_SUBDIVISION_CHOICES, "");
        self.file_prompt.set(false);
        unsafe { let _ = SetFocus(Some(hwnd)); }
        let choice = match choice {
            Ok(Some(choice)) => choice,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some((rows, columns)) = parse_manual_subdivision(&choice)
            .filter(|&(rows, columns)| crate::agent_review::agent_cell_subdivision::supports_hwp_subdivision(rows, columns))
        else {
            return self.set_notice(hwnd, MANUAL_SUBDIVISION_CHOICES);
        };
        if self.subdivision_thirds_scope().as_ref() != Some(&scope) {
            return self.set_notice(hwnd, "선택한 셀 또는 업무가 변경되었습니다.");
        }
        self.run_edit_key(hwnd, |preview| match preview.apply_manual_hwp_subdivision(sealed, rows, columns) {
            Ok(()) => preview.show_notice("선택한 셀을 나눴습니다."),
            Err(error) => preview.show_notice(error.to_string()),
        });
    }

    pub(super) fn run_merged_primary_paragraph(&self, hwnd: HWND, field_text: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        const SOURCE_PROTECTED: &str = "병합 셀을 편집할 원본을 확인할 수 없거나 수정이 금지되어 있습니다.";
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, SOURCE_PROTECTED);
        }
        let tab = self.active_document_tab();
        let writable_source = |preview: &Preview| match preview.view_source() {
            Ok(source) if std::fs::metadata(&source.0).is_ok_and(|metadata| !metadata.permissions().readonly()) => Ok(Some(source)),
            Err(FileError::NoFileBinding) => Ok(None),
            _ => Err(()),
        };
        let Ok(source) = writable_source(&self.preview.borrow()) else {
            return self.set_notice(hwnd, SOURCE_PROTECTED);
        };
        let source_is_current = || self.active_document_tab() == tab
            && self.active_document_allows_cell_edit()
            && writable_source(&self.preview.borrow()).as_ref() == Ok(&source);
        let target = self.preview.borrow().merged_paragraph_target();
        let Some(target) = target else {
            return self.set_notice(hwnd, "교체할 문단이 있는 병합 셀을 선택하세요.");
        };
        let ask = |title, label, initial| {
            self.file_prompt.set(true);
            let result = crate::story_dialog::edit_single_line(hwnd, title, label, initial);
            self.file_prompt.set(false);
            result
        };
        let number = match ask(MERGED_NUMBER, "교체할 문단 번호 (첫 문단은 1)", "1") {
            Ok(Some(number)) => number,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !source_is_current() {
            return self.set_notice(hwnd, MERGED_STALE);
        }
        let number = number.trim();
        let paragraph = number.bytes().all(|byte| byte.is_ascii_digit())
            .then(|| number.parse::<usize>().ok()?.checked_sub(1)).flatten();
        let Some(paragraph) = paragraph else {
            return self.set_notice(hwnd, "문단 번호 하나를 양의 정수로 입력하세요.");
        };
        if field_text {
            let old = match ask("누름틀 밖 원문", "문단에서 한 번만 나오는 누름틀 밖 문구를 입력하세요.", "") {
                Ok(Some(old)) => old,
                Ok(None) => return,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            };
            if !source_is_current() || self.tsf_is_composing() {
                return self.set_notice(hwnd, MERGED_STALE);
            }
            let captured = self.preview.borrow().capture_agent_field_tail(&target, paragraph, &old);
            let Ok(captured) = captured else {
                return self.set_notice(hwnd, "지정한 문단에서 보호된 누름틀과 겹치지 않는 문구 하나를 확인할 수 없습니다.");
            };
            let replacement = match ask("누름틀 밖 교체 문구", "원문과 같은 길이의 교체 문구를 입력하세요.", &old) {
                Ok(Some(text)) => text,
                Ok(None) => return,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            };
            if !source_is_current() || self.tsf_is_composing() {
                return self.set_notice(hwnd, MERGED_STALE);
            }
            let review = self.preview.borrow().review_local_merged_field_text(&target, captured, replacement);
            let (review, comparison) = match review {
                Ok(review) => review,
                Err(crate::agent_review::AgentEditError::InvalidReplacement) =>
                    return self.set_notice(hwnd, "원문과 같은 길이의 교체 문구를 입력하세요."),
                Err(_) => return self.set_notice(hwnd, "사본에서 누름틀과 문서 배치의 보존을 확인할 수 없습니다."),
            };
            self.file_prompt.set(true);
            let answer = crate::model_dialog::confirm_local_merged_field_text(hwnd, &comparison.before, &comparison.after);
            self.file_prompt.set(false);
            match answer {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            }
            if !source_is_current() || self.tsf_is_composing() {
                return self.set_notice(hwnd, MERGED_STALE);
            }
            self.run_edit_key(hwnd, |preview| {
                if writable_source(preview).as_ref() != Ok(&source)
                    || super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                        != super::document_tab_session::TabProtection::Unprotected
                {
                    return preview.show_notice(SOURCE_PROTECTED);
                }
                match preview.apply_local_merged_field_text(&target, review) {
                    Ok(()) => preview.show_notice("누름틀 밖 문구를 교체했습니다."),
                    Err(_) => preview.show_notice("누름틀과 문서 배치의 보존을 확인할 수 없어 변경하지 않았습니다."),
                }
            });
            return;
        }
        let original = self.preview.borrow().merged_paragraph_original(&target, paragraph).map(str::to_owned);
        let original = match original {
            Ok(original) => original,
            Err(DocumentError::StaleVersion) => return self.set_notice(hwnd, MERGED_STALE),
            Err(_) => return self.set_notice(hwnd, "선택한 병합 셀에서 그 문단을 교체할 수 없습니다."),
        };
        let replacement = match ask(MERGED_REPLACE, "표시된 원문을 확인하고 교체할 문장을 입력하세요.", &original) {
            Ok(Some(replacement)) => replacement,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !source_is_current() || self.tsf_is_composing() {
            return self.set_notice(hwnd, MERGED_STALE);
        }
        self.run_edit_key(hwnd, |preview| {
            if writable_source(preview).as_ref() != Ok(&source)
                || super::window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                    != super::document_tab_session::TabProtection::Unprotected
            {
                return preview.show_notice(SOURCE_PROTECTED);
            }
            match preview.apply_merged_paragraph(&target, paragraph, &original, &replacement) {
                Ok(true) => preview.show_notice("선택한 병합 셀의 문단을 교체했습니다."),
                Ok(false) => {}
                Err(DocumentError::StaleVersion) => preview.show_notice(MERGED_STALE),
                Err(DocumentError::ProtectedDocument) => preview.show_notice(SOURCE_PROTECTED),
                Err(_) => preview.show_notice("이 문단에 교체 내용을 적용할 수 없습니다."),
            }
        });
    }

    pub(super) fn run_delete_table_strip(&self, hwnd: HWND, by_row: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        self.run_edit_key(hwnd, |preview| preview.delete_table_strip(by_row));
    }

    pub(super) fn run_equal_table_sizes(&self, hwnd: HWND, by_rows: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let target = {
            let preview = self.preview.borrow();
            if by_rows { preview.equal_rows_target() } else { preview.equal_columns_target() }
        };
        let Some(target) = target else {
            return self.set_notice(hwnd, if by_rows {
                "한 쪽 일반 HWPX 표에서 높이가 다른 행 두 개 이상을 전체 열에 걸쳐 선택하세요."
            } else {
                "한 쪽 일반 HWPX 표에서 너비가 다른 열 두 개 이상을 전체 행에 걸쳐 선택하세요."
            });
        };
        self.run_edit_key(hwnd, |preview| {
            let result = if by_rows { preview.apply_equal_rows(target) } else { preview.apply_equal_columns(target) };
            match result {
                Ok(true) => preview.show_notice(if by_rows { "선택한 행의 높이를 같게 했습니다." } else { "선택한 열의 너비를 같게 했습니다." }),
                Ok(false) => {}
                Err(DocumentError::StaleVersion) => preview.show_notice("선택한 표의 대상이 변경되었습니다."),
                Err(_) if by_rows => preview.show_notice("선택한 행에 내용이 들어가는 높이를 적용할 수 없습니다."),
                Err(_) => preview.show_notice("선택한 열의 너비를 바꿀 수 없습니다."),
            }
        });
    }

    /// 자릿점 넣기·빼기 on the F5 block, as one undo step.
    pub(super) fn run_thousands_separators(&self, hwnd: HWND, insert: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let target = self.preview.borrow().thousands_separator_target();
        let Some(target) = target else {
            return self.set_notice(hwnd, "표에서 F5로 셀 블록을 잡은 뒤 실행하세요.");
        };
        self.run_edit_key(hwnd, |preview| match preview.apply_thousands_separators(target, insert) {
            Ok(_) => {}
            Err(DocumentError::StaleVersion) => preview.show_notice("선택한 표의 대상이 변경되었습니다."),
            Err(_) => preview.show_notice(if insert { "자릿점을 넣을 수 없습니다." } else { "자릿점을 뺄 수 없습니다." }),
        });
    }

    pub(super) fn run_table_cell_size(&self, hwnd: HWND) {
        self.run_table_cell_size_for(hwnd, None);
    }

    pub(super) fn table_cell_size_context_menu(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> bool {
        let point = if position.0 == -1 {
            self.table_cell_keyboard_context_point(hwnd, input)
        } else {
            self.canvas_context_anchor(hwnd, input, position)
        };
        let Some(point) = point else { return false };
        let Some((target, _)) = self.capture_table_cell_size_context(hwnd, point, None) else { return false };
        let context = TableCellSizeContext { tab: self.active_document_tab(), point, target };
        self.file_prompt.set(true);
        let selected = super::window_equation_context::choose_canvas_context_action(
            hwnd, point, MenuCommand::TableCellSize, w!("표·셀 크기…"),
        );
        self.end_file_prompt(hwnd);
        match selected {
            Ok(true) => self.run_table_cell_size_for(hwnd, Some(context)),
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "표의 문맥 메뉴를 열 수 없습니다."),
        }
        true
    }

    fn table_cell_keyboard_context_point(&self, hwnd: HWND, input: WPARAM) -> Option<POINT> {
        if input.0 != hwnd.0 as usize || self.file_prompt.get() || !self.canvas_context_ready(hwnd) {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        let center = preview.table_cell_context_center()?;
        let size = self.document_client_size(hwnd)?;
        let scale = dpi(hwnd);
        let viewport = viewport_in_screen(hwnd, size, scale, self.document_client_left(hwnd))?;
        let tabs = self.tab_height.get();
        let point = ClientPoint::visible_page_point(
            (size.width, size.height.checked_sub(tabs)?), scale, self.view.get(), preview.sheet(), center,
        )?;
        Some(POINT {
            x: viewport.left.checked_add(point.x)?,
            y: viewport.top.checked_add(i32::try_from(tabs).ok()?)?.checked_add(point.y)?,
        })
    }

    fn capture_table_cell_size_context(
        &self, hwnd: HWND, point: POINT, expected: Option<&TableCellTarget>,
    ) -> Option<(TableCellTarget, (PageLength, PageLength))> {
        let preview = self.preview.try_borrow().ok()?;
        let (x, y) = self.canvas_context_page_point(hwnd, point, &preview)?;
        let captured = preview.table_cell_size_context_target(x, y)?;
        if expected.is_some_and(|target| preview.verify_table_cell_target(target).is_err())
            || self.document_protection.get() != document_tab_session::TabProtection::Unprotected
            || window_tabs::document_protection(&self.tab_protection_store(), preview.file_path())
                != document_tab_session::TabProtection::Unprotected
        {
            return None;
        }
        Some(captured)
    }

    fn run_table_cell_size_for(&self, hwnd: HWND, context: Option<TableCellSizeContext>) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let captured = match &context {
            Some(context) if context.tab == tab && self.canvas_context_ready(hwnd) => {
                self.capture_table_cell_size_context(hwnd, context.point, Some(&context.target))
            }
            Some(_) => None,
            None => self.preview.borrow().table_cell_size_target(),
        };
        let Some((target, original)) = captured else {
            return self.set_notice(hwnd, if context.is_some() {
                "표 크기 메뉴를 연 뒤 대상이 변경되었습니다."
            } else {
                "크기를 바꿀 일반 본문 표의 셀 하나를 선택하세요."
            });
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

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "../tests/support/cell_subdivision_fixture.rs"]
mod subdivision_fixture;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[test]
fn native_a051_subdivision_menu() {
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindow, SendMessageW, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK};
    use jueony_editor_native::DocumentFormat;

    unsafe extern "system" fn choose(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
        let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            let choice = match timer {
                0x513 => "1x2",
                0x514 => "2x1",
                0x515 | 0x511 => "1x3",
                0x516 => "9x3",
                0x517 => "3x1",
                0x518 => "2x3",
                0x519 => "3x2",
                0x51A => "3x3",
                _ => "2x2",
            };
            for unit in choice.encode_utf16() {
                SendMessageW(edit, WM_CHAR, Some(WPARAM(unit.into())), None);
            }
            let button = if timer == 0x511 { IDCANCEL } else { IDOK };
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
        }
    }

    window_tabs_test::on_worker_desktop("native_a051_subdivision_menu", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let dir = tempfile::tempdir().unwrap();
        let source = subdivision_fixture::fixture(9001, false);
        let menu = |command: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
        };
        let state = &window.state;
        let mut editor = jueony_editor_native::open();
        for (timer, rows, columns) in [(0x513, 1u16, 2u16), (0x514, 2, 1), (0x512, 2, 2), (0x515, 1, 3), (0x517, 3, 1), (0x518, 2, 3), (0x519, 3, 2), (0x51A, 3, 3)] {
            let file = dir.path().join(format!("split-{rows}-{columns}.hwpx"));
            std::fs::write(&file, &source).unwrap();
            state.open_document_path(hwnd, file.clone());
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let target = state.preview.borrow().body_cell_subdivision_target().unwrap();
            window_tabs_test::click_table_cell(&window, 0, 1, false);
            assert_eq!(state.preview.borrow_mut().subdivide_selected_body_cell(target, rows, columns), Err(DocumentError::StaleVersion));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x511, 25, Some(choose)) }, 0);
            menu(MenuCommand::SubdivideBodyCell);
            assert!(state.preview.borrow().is_current_version(target.0));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x516, 25, Some(choose)) }, 0);
            menu(MenuCommand::SubdivideBodyCell);
            assert_eq!(state.preview.borrow().notice(), Some(MANUAL_SUBDIVISION_CHOICES));
            assert!(state.preview.borrow().is_current_version(target.0));
            let initial = editor.open_document(&source).unwrap();
            let original_layout = editor.page_layout(initial, 0..1).unwrap();
            assert_ne!(unsafe { SetTimer(Some(hwnd), timer, 25, Some(choose)) }, 0);
            menu(MenuCommand::SubdivideBodyCell);
            assert_eq!(state.preview.borrow().notice(), Some("선택한 셀을 나눴습니다."));
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, target.0.revision + 1);
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert!(std::fs::read(&file).unwrap() == source);
            menu(MenuCommand::Save);
            let saved = editor.open_file(file.clone()).unwrap();
            assert_eq!(editor.cell_paragraph(saved, target.1.paragraph).unwrap(), "한😀");
            let page = &editor.page_layout(saved, 0..1).unwrap().pages[0];
            assert_eq!(page.table_cells.len() + page.merged_cells.len(), usize::from(rows * columns) + 3);
            assert_eq!(page.tables, original_layout.pages[0].tables);
            if rows == 3 || columns == 3 {
                let units = |length: f64| (length * 75.0).round() as i64;
                let original_page = &original_layout.pages[0];
                let before = original_page.table_cells.iter().find(|cell| (cell.row, cell.column) == (0, 0)).unwrap();
                let (height, width) = (units(before.bounds.height), units(before.bounds.width));
                let (row_parts, column_parts) = (i64::from(rows), i64::from(columns));
                for row in 0..rows {
                    for column in 0..columns {
                        let part = page.table_cells.iter().find(|cell| (cell.row, cell.column) == (row, column)).unwrap();
                        assert_eq!(units(part.bounds.height), height / row_parts + if row == 0 { height % row_parts } else { 0 });
                        assert_eq!(units(part.bounds.width), width / column_parts + if column == 0 { width % column_parts } else { 0 });
                        if (row, column) != (0, 0) {
                            assert_eq!(editor.cell_paragraph(saved, jueony_editor_native::CellParagraph {
                                row, column, ..target.1.paragraph
                            }), Ok(""));
                        }
                    }
                }
                for before in original_page.table_cells.iter().filter(|cell| (cell.row, cell.column) != (0, 0)) {
                    let row = if before.row == 0 { 0 } else { before.row + rows - 1 };
                    let column = if before.column == 0 { 0 } else { before.column + columns - 1 };
                    let after = page.table_cells.iter().chain(&page.merged_cells)
                        .find(|cell| (cell.row, cell.column) == (row, column)).unwrap();
                    assert_eq!(after.bounds, before.bounds);
                }
                let run = |page: &jueony_editor_native::DocumentPage| page.text.iter()
                    .find(|run| run.text.contains('한')).map(|run| (run.font_weight, run.font_size)).unwrap();
                assert_eq!(run(page), run(original_page));
            }
            menu(MenuCommand::Undo);
            let restored = state.preview.borrow().page_with_version().unwrap().0;
            assert_eq!(state.preview.borrow_mut().subdivide_selected_body_cell(target, rows, columns), Err(DocumentError::StaleVersion));
            menu(MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(restored));
            menu(MenuCommand::Save);
            let restored = editor.open_file(file).unwrap();
            assert_eq!(editor.page_layout(restored, 0..1).unwrap().pages[0].table_cells.len(), 4);
        }

        let zone = dir.path().join("zone.hwpx");
        let zone_bytes = subdivision_fixture::fixture(3500, true);
        std::fs::write(&zone, &zone_bytes).unwrap();
        state.open_document_path(hwnd, zone.clone());
        window_tabs_test::click_table_cell(&window, 0, 0, false);
        assert!(state.preview.borrow().body_cell_subdivision_target().is_some());
        let version = state.preview.borrow().page_with_version().unwrap().0;
        assert_ne!(unsafe { SetTimer(Some(hwnd), 0x515, 25, Some(choose)) }, 0);
        menu(MenuCommand::SubdivideBodyCell);
        assert!(state.preview.borrow().is_current_version(version));
        assert_eq!(state.preview.borrow().notice(), Some("선택한 표 또는 셀은 이 분할을 지원하지 않습니다."));
        assert!(std::fs::read(zone).unwrap() == zone_bytes);

        let original = editor.open_document(&source).unwrap();
        let hwp = dir.path().join("protected.hwp");
        let bytes = editor.encode_document(original, DocumentFormat::Hwp).unwrap();
        std::fs::write(&hwp, &bytes).unwrap();
        state.open_document_path(hwnd, hwp.clone());
        window_tabs_test::click_table_cell(&window, 0, 0, false);
        assert!(state.preview.borrow().body_cell_subdivision_target().is_none());
        menu(MenuCommand::SubdivideBodyCell);
        assert!(std::fs::read(hwp).unwrap() == bytes);
    });
}

fn parse_size(value: &str) -> Option<(PageLength, PageLength)> {
    let (width, height) = value.split_once(',')?;
    Some((parse_mm(width)?, parse_mm(height)?))
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) mod tests {
    use super::*;
    use super::super::window_body_font::tests::drive_single_item_popup;
    use super::super::window_tabs_test::{click_table_cell, edit_menu_enabled, shortcut, table_cell_pointer};
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TableSpanEdit, TextPosition};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetDlgItem, GetWindowTextW, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW, SW_SHOWNOACTIVATE,
    };

    #[derive(Debug)]
    enum Action {
        Cancel,
        Unchanged((PageLength, PageLength)),
        Input(String),
        MoveSelection,
        EditAndUndo,
        ReplaceEditor,
        ReplaceSource(PathBuf, Vec<u8>),
        ReplaceSourceIdentity(PathBuf),
        LockSource(PathBuf),
        SwitchTab(PathBuf),
    }

    thread_local! {
        static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
        static SIZE_SOURCE_LOCK: RefCell<Option<std::fs::File>> = const { RefCell::new(None) };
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
                        let (input, prior, identity, size) = {
                            let preview = state.preview.borrow();
                            (preview.file_path().unwrap().to_path_buf(), preview.page_with_version().unwrap().0,
                                preview.read_paragraph_editor_identity(), preview.table_cell_size_target().unwrap().1)
                        };
                        let mut next = Preview::new().unwrap();
                        next.open_file(input).unwrap();
                        select_marker(&mut next);
                        let current = next.page_with_version().unwrap().0;
                        assert_ne!(current.document, prior.document);
                        assert_eq!(current.revision, prior.revision);
                        assert!(!Arc::ptr_eq(&next.read_paragraph_editor_identity(), &identity));
                        assert_eq!(next.table_cell_size_target().unwrap().1, size);
                        state.preview.replace(next);
                    }
                    Action::ReplaceSource(path, bytes) => std::fs::write(path, bytes).unwrap(),
                    Action::ReplaceSourceIdentity(path) => {
                        let displaced = path.with_extension("displaced");
                        std::fs::rename(&path, &displaced).unwrap();
                        std::fs::copy(displaced, path).unwrap();
                    }
                    Action::LockSource(path) => {
                        use std::os::windows::fs::OpenOptionsExt;
                        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
                        SIZE_SOURCE_LOCK.replace(Some(lock));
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
        open_dialog_with(window, action, || command(window.hwnd, MenuCommand::TableCellSize));
    }

    fn open_dialog_with(window: &Window, action: Action, trigger: impl FnOnce()) {
        ACTION.replace(Some(action));
        let hwnd = window.hwnd;
        assert_ne!(unsafe { SetTimer(Some(hwnd), 246, 20, Some(submit)) }, 0);
        trigger();
        let _ = unsafe { KillTimer(Some(hwnd), 246) };
        assert!(ACTION.with_borrow(Option::is_none), "pending {:?}, notice {:?}",
            ACTION.with_borrow(|pending| format!("{pending:?}")), window.state.preview.borrow().notice());
    }

    // G050's exact-height fixture has a common height equal to the sum of its declared rows.
    fn match_table_height_to_rows(bytes: &[u8], height: u32) -> Vec<u8> {
        replace_table_dimension(bytes, "height", height)
    }

    fn replace_table_dimension(bytes: &[u8], attribute: &str, length: u32) -> Vec<u8> {
        rewrite_table_fixture(bytes, |mut xml| {
            let table = xml.find("<hp:tbl ").unwrap();
            let size = table + xml[table..].find("<hp:sz ").unwrap();
            let key = format!(" {attribute}=\"");
            let start = size + xml[size..].find(&key).unwrap() + key.len();
            let end = start + xml[start..].find('"').unwrap();
            xml.replace_range(start..end, &length.to_string());
            xml
        })
    }

    pub(in crate::window) fn rewrite_table_fixture(bytes: &[u8], rewrite: impl Fn(String) -> String) -> Vec<u8> {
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
                data = rewrite(String::from_utf8(data).unwrap()).into_bytes();
            }
            output.write_all(&data).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    fn repeat_first_two_rows_in_merged_fixture(bytes: &[u8]) -> Vec<u8> {
        rewrite_table_fixture(bytes, |mut xml| {
            let parsed = roxmltree::Document::parse(&xml).unwrap();
            let table = parsed.descendants().find(|node| node.has_tag_name(
                ("http://www.hancom.co.kr/hwpml/2011/paragraph", "tbl"))).unwrap();
            let mut edits = vec![(table.attribute_node("pageBreak").unwrap().range_value(), "CELL"),
                (table.attribute_node("repeatHeader").unwrap().range_value(), "1")];
            for cell in table.descendants().filter(|node| node.tag_name().name() == "tc") {
                let address = cell.children().find(|node| node.tag_name().name() == "cellAddr").unwrap();
                if address.attribute("rowAddr").unwrap().parse::<u16>().unwrap() < 2 {
                    edits.push((cell.attribute_node("header").unwrap().range_value(), "1"));
                }
            }
            edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
            for (range, value) in edits { xml.replace_range(range, value); }
            xml
        })
    }

    #[test]
    fn native_a049_menu_confirms_cancels_and_reopens() {
        use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_ENABLEDPOPUP, GW_OWNER, IDNO, IDYES, KillTimer, SetTimer};
        unsafe extern "system" fn confirmation(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
                return;
            }
            let button = if timer == 4901 { IDNO } else { IDYES };
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
            }
        }

        on_test_desktop("A049TableJoin", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let input = scratch.path().join("pair.hwpx");
            let mut editor = jueony_editor_native::open();
            let original = editor.open_document(include_bytes!("../tests/fixtures/a048-exact-split.hwpx")).unwrap();
            let front = editor.tables(original, Paragraph { section: 0, index: 0 }).unwrap()[0];
            let (split, rear) = editor.split_table_at_row(original, front, 1).unwrap();
            let bytes = editor.encode_document(split, DocumentFormat::Hwpx).unwrap();
            std::fs::write(&input, &bytes).unwrap();
            state.open_document_path(hwnd, input.clone());
            let menu = MenuCommand::JoinTableWithNext;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let original = version();
            let point = |column| {
                let region = state.preview.borrow().page().unwrap().table_cells.iter()
                    .find(|region| region.table == front && region.column == column).unwrap().bounds;
                state.preview.borrow_mut().begin_text_drag(region.x + region.width / 2.0, region.y + region.height / 2.0);
            };
            point(0);
            let (target, next) = state.preview.borrow().next_table_join_target().unwrap();
            assert_eq!(next, rear);
            point(1);
            assert_eq!(state.preview.borrow_mut().join_selected_with_next(target, next), Err(DocumentError::StaleVersion));
            assert!(edit_menu_enabled(hwnd, menu));
            unsafe { assert_ne!(SetTimer(Some(hwnd), 4901, 15, Some(confirmation)), 0); }
            command(hwnd, menu);
            assert_eq!(version(), original);
            unsafe { assert_ne!(SetTimer(Some(hwnd), 4902, 15, Some(confirmation)), 0); }
            command(hwnd, menu);
            assert_eq!(version().revision, original.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 1);
            assert!(!edit_menu_enabled(hwnd, menu));
            let output = scratch.path().join("joined.hwpx");
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output).unwrap();
            assert_eq!(editor.cell_paragraph(saved, CellParagraph { table: front, row: 1, column: 0, paragraph: 0 }), Ok("뒤🦀"));
            shortcut(state, hwnd, VK_Z.0, true, false);
            assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 2);
            assert_eq!(std::fs::read(input).unwrap(), bytes);

            use crate::agent_edit_controller::ReviewDecision;
            for (allow, move_cell) in [(false, false), (true, true), (true, false)] {
                point(0);
                let before = version();
                let sealed = state.preview.borrow().capture_agent_join_tables(state.active_document_tab().map(|tab| tab.get())).unwrap();
                let (id, text) = state.model_session.prepare_join_tables(&state.preview.borrow(), sealed, state.active_document_tab().map(|tab| tab.get())).unwrap();
                assert!(text.after.contains("빈 구분 문단"));
                assert_eq!(version(), before);
                let decision = state.model_session.resolve_document_review(id, Ok(allow));
                if allow {
                    assert!(matches!(decision, ReviewDecision::Queue));
                    if move_cell { point(1); }
                    state.apply_queued_agent_review(hwnd, id);
                }
                if !allow || move_cell {
                    assert_eq!(version(), before);
                } else {
                    assert_eq!(version().revision, before.revision + 1);
                    let path = scratch.path().join("agent-joined.hwpx");
                    state.preview.borrow_mut().save_new_file(path.clone()).unwrap();
                    let saved = editor.open_file(path).unwrap();
                    let cell = CellParagraph { table: front, row: 1, column: 0, paragraph: 0 };
                    assert_eq!(editor.cell_paragraph(saved, cell), Ok("뒤🦀"));
                    shortcut(state, hwnd, VK_Z.0, true, false);
                    assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 2);
                }
            }
            let cell = CellParagraph { table: rear, row: 0, column: 0, paragraph: 0 };
            let (width, height) = editor.table_cell_size(split, cell).unwrap();
            let changed = editor.set_table_cell_size(split, cell, (PageLength(width.0 - 500), height)).unwrap();
            let incompatible = scratch.path().join("incompatible.hwpx");
            std::fs::write(&incompatible, editor.encode_document(changed, DocumentFormat::Hwpx).unwrap()).unwrap();
            state.open_document_path(hwnd, incompatible);
            point(0);
            let unchanged = version();
            assert!(!edit_menu_enabled(hwnd, menu));
            command(hwnd, menu);
            assert_eq!(version(), unchanged);
        });
    }

    #[test]
    fn native_a048_menu_confirms_cancels_and_reopens() {
        use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_ENABLEDPOPUP, GW_OWNER, IDNO, IDYES, KillTimer, SetTimer};
        thread_local! {
            static CHANGE_SOURCE: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = std::cell::RefCell::new(None);
        }
        unsafe extern "system" fn confirmation(owner: HWND, _: u32, timer: usize, _: u32) {
            let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
                return;
            }
            let button = if timer == 4801 { IDNO } else { IDYES };
            if let Some(change) = CHANGE_SOURCE.with(|action| action.take()) {
                change();
            }
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
            }
        }

        super::super::window_tabs_test::on_worker_desktop("native_a048_menu_confirms_cancels_and_reopens", || {
            use crate::profile_directory::{ProfileArea, ProfileDirectory};
            use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&profile).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
                WorkspaceCommand::CreateWorkspace { name: "N008 잠금 검증" }
            ).unwrap() else { panic!("workspace"); };
            let root = scratch.path().join("work");
            std::fs::create_dir(&root).unwrap();
            workspaces.set_work_root(workspace, Some(&root)).unwrap();
            let work_root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.view_profile.replace(Some(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap()));
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let source = rhwp_wrap::open_document(include_bytes!("../tests/fixtures/a048-exact-split.hwpx")).unwrap();
            let [merged, lower] = [0, 1].map(|row| {
                let mut document = rhwp_wrap::open_document(include_bytes!("../tests/fixtures/a048-exact-split.hwpx")).unwrap();
                let table = document.tables_in_paragraph(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
                document.merge_table_cells(table, (row, 0), (row, 1)).unwrap();
                document
            });
            let menu = MenuCommand::SplitTableAtRow;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            for (source, name, format, suffix) in [
                (&source, "plain", rhwp_wrap::DocumentFormat::Hwp, "hwp"),
                (&source, "plain", rhwp_wrap::DocumentFormat::Hwpx, "hwpx"),
                (&merged, "merged", rhwp_wrap::DocumentFormat::Hwp, "hwp"),
                (&merged, "merged", rhwp_wrap::DocumentFormat::Hwpx, "hwpx"),
                (&lower, "lower", rhwp_wrap::DocumentFormat::Hwp, "hwp"),
                (&lower, "lower", rhwp_wrap::DocumentFormat::Hwpx, "hwpx"),
            ] {
                let input = scratch.path().join(format!("source-{name}.{suffix}"));
                let bytes = source.encode(format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let original = version();
                if name == "plain" {
                    click_table_cell(&window, 0, 1, false);
                    assert!(!edit_menu_enabled(hwnd, menu));
                    command(hwnd, menu);
                    assert_eq!(version(), original);
                }
                let select = || click_table_cell(&window, 1, u16::from(name != "lower"), name == "lower");
                select();
                assert_eq!(state.preview.borrow().table_row_split_target().is_some(), name != "lower");
                let moved = state.preview.borrow().manual_table_row_split_target().unwrap();
                click_table_cell(&window, if name == "lower" { 0 } else { 1 }, 0, false);
                assert_eq!(state.preview.borrow_mut().split_manually_selected_table_at_row(moved), Err(DocumentError::StaleVersion));
                select();
                assert!(edit_menu_enabled(hwnd, menu));
                unsafe { assert_ne!(SetTimer(Some(hwnd), 4801, 15, Some(confirmation)), 0); }
                command(hwnd, menu);
                assert_eq!(version(), original);
                unsafe { assert_ne!(SetTimer(Some(hwnd), 4802, 15, Some(confirmation)), 0); }
                command(hwnd, menu);
                assert_eq!(version().revision, original.revision + 1, "{:?}", state.preview.borrow().notice());
                assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 2);
                assert!(!edit_menu_enabled(hwnd, menu));
                let output = scratch.path().join(format!("split-{name}.{suffix}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = rhwp_wrap::open_document(&std::fs::read(&output).unwrap()).unwrap();
                let layout = reopened.layout(rhwp_wrap::PageRange(0..1)).unwrap();
                assert_eq!(layout.pages[0].merged_cells.len(), usize::from(name != "plain"));
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(output).unwrap();
                let rear = reader.tables(saved, Paragraph { section: 0, index: 2 }).unwrap()[0];
                if name == "lower" {
                    let page = reader.page_layout(saved, 0..1).unwrap();
                    assert_eq!(page.pages[0].merged_cells[0].table, rear);
                    assert_eq!(reader.merged_primary_paragraph(saved, CellParagraph {
                        table: rear, row: 0, column: 0, paragraph: 0,
                    }), Ok("뒤🦀"));
                } else {
                    assert_eq!(reader.cell_paragraph(saved, CellParagraph {
                        table: rear, row: 0, column: 0, paragraph: 0,
                    }), Ok("뒤🦀"));
                }
                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 1);
                let undone = version();
                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(version(), undone);
                assert_eq!(std::fs::read(input).unwrap(), bytes.as_slice());
                if name == "lower" {
                    let locked = root.join(format!("protected.{suffix}"));
                    std::fs::write(&locked, &bytes).unwrap();
                    state.open_document_path(hwnd, locked.clone());
                    select();
                    let unchanged = version();
                    assert!(state.active_document_allows_cell_edit());
                    let (late_root, late_profile) = (work_root.clone(), profile.clone());
                    CHANGE_SOURCE.with(|action| action.replace(Some(Box::new(move || {
                        WorkspaceMutations::for_workspace(&late_root, &late_profile, workspace).unwrap()
                            .protect_directory(&FolderRelativePath::root(), true).unwrap();
                    }))));
                    unsafe { assert_ne!(SetTimer(Some(hwnd), 4802, 15, Some(confirmation)), 0); }
                    command(hwnd, menu);
                    assert!(!state.active_document_allows_cell_edit());
                    assert_eq!(version(), unchanged);
                    assert_eq!(std::fs::read(locked).unwrap(), bytes);
                    WorkspaceMutations::for_workspace(&work_root, &profile, workspace).unwrap()
                        .protect_directory(&FolderRelativePath::root(), false).unwrap();
                    for identical in [false, true] {
                        let input = scratch.path().join(format!("source-late-{identical}.{suffix}"));
                        std::fs::write(&input, &bytes).unwrap();
                        state.open_document_path(hwnd, input.clone());
                        select();
                        let unchanged = version();
                        assert!(edit_menu_enabled(hwnd, menu));
                        let replacement = bytes.clone();
                        CHANGE_SOURCE.with(|action| action.replace(Some(Box::new(move || {
                            if identical {
                                let parked = input.with_extension("original");
                                std::fs::rename(&input, parked).unwrap();
                            }
                            let contents = if identical { replacement.as_slice() } else { b"externally changed" };
                            std::fs::write(input, contents).unwrap();
                        }))));
                        unsafe { assert_ne!(SetTimer(Some(hwnd), 4802, 15, Some(confirmation)), 0); }
                        command(hwnd, menu);
                        assert_eq!(version(), unchanged);
                        assert_eq!(state.preview.borrow().page().unwrap().tables.len(), 1);
                        assert!(state.preview.borrow().view_source().is_err());
                    }
                }
            }

            for (ext, source) in [
                ("hwp", include_bytes!("../tests/fixtures/g098-vertical-row.hwp").as_slice()),
                ("hwpx", include_bytes!("../tests/fixtures/g098-vertical-row.hwpx").as_slice()),
            ] {
                let outside = scratch.path().join(format!("unsupported.{ext}"));
                std::fs::write(&outside, source).unwrap();
                state.open_document_path(hwnd, outside.clone());
                click_table_cell(&window, 1, 1, false);
                let unchanged = version();
                assert!(!edit_menu_enabled(hwnd, menu));
                command(hwnd, menu);
                assert_eq!(version(), unchanged);
                assert_eq!(std::fs::read(outside).unwrap(), source);
            }
        });
    }

    #[test]
    fn native_g098_vertical_rows_dispatch_and_round_trip() {
        on_test_desktop("G098VerticalRows", |desktop| {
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
            let hwp = include_bytes!("../tests/fixtures/g098-vertical-row.hwp").as_slice();
            let hwpx = include_bytes!("../tests/fixtures/g098-vertical-row.hwpx").as_slice();
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let page = || state.preview.borrow().page().unwrap().clone();
            let units = |height: f64| (height * 75.0).round() as u32;
            let delete = MenuCommand::DeleteTableRow;
            let insert = MenuCommand::InsertRowAbove;
            let mismatched_hwpx = match_table_height_to_rows(hwpx, 4900);
            let mut reader = jueony_editor_native::open();
            let mismatched = reader.open_document(&mismatched_hwpx).unwrap();
            let mismatched_hwp = reader.encode_document(mismatched, DocumentFormat::Hwp).unwrap();
            for (ext, bytes) in [("hwp", mismatched_hwp), ("hwpx", mismatched_hwpx)] {
                let input = scratch.path().join(format!("unknown-height.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                click_table_cell(&window, 1, 1, false);
                let before = version();
                let original = page();
                assert_eq!(original.merged_cells.len(), 1);
                assert!(!edit_menu_enabled(hwnd, delete));
                command(hwnd, delete);
                command(hwnd, insert);
                assert_eq!(version(), before);
                assert_eq!(page(), original);
                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(version(), before);
                assert_eq!(std::fs::read(input).unwrap(), bytes);
            }
            for (ext, original, inserting) in [("hwp", hwp, false), ("hwp", hwp, true), ("hwpx", hwpx, false), ("hwpx", hwpx, true)] {
                let input = scratch.path().join(format!("input-{inserting}.{ext}"));
                std::fs::write(&input, original).unwrap();
                state.open_document_path(hwnd, input.clone());
                if inserting {
                    let unselected = version();
                    command(hwnd, insert);
                    assert_eq!(version(), unselected);
                }
                click_table_cell(&window, 0, 1, false);
                let opened = version();
                let old_page = page();
                assert_eq!(old_page.merged_cells.len(), 1);
                assert_eq!(units(old_page.merged_cells[0].bounds.height), 4800);
                assert!(!edit_menu_enabled(hwnd, delete));
                command(hwnd, delete);
                assert_eq!(version(), opened, "{ext}: the occupied top row stays");
                assert_eq!(page().table_cells, old_page.table_cells);
                // N007: a new first row above the vertical merge crosses no span. The crossing-row
                // insertion leaves it to the merged grid edit, which adds the row with the height
                // of the row it displaces and moves the merge down whole. One Undo restores it.
                command(hwnd, insert);
                assert_eq!(version().revision, opened.revision + 1, "{ext}: {:?}", state.preview.borrow().notice());
                let above = page();
                assert_eq!(above.merged_cells.len(), 1, "{ext}");
                assert_eq!((above.merged_cells[0].row, above.merged_cells[0].column), (1, 0), "{ext}: the merge moved down");
                assert_eq!(units(above.merged_cells[0].bounds.height), 4800, "{ext}: the merge keeps its rows");
                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(page().table_cells, old_page.table_cells, "{ext}: undone");
                assert_eq!(page().merged_cells, old_page.merged_cells, "{ext}: undone");
                let before = version();

                click_table_cell(&window, 1, 1, false);
                if inserting {
                    use std::os::windows::fs::OpenOptionsExt;
                    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&input).unwrap();
                    command(hwnd, insert);
                    assert_eq!(version(), before);
                    assert_eq!(page(), old_page);
                    drop(lock);
                    let moved = scratch.path().join(format!("insert-moved.{ext}"));
                    std::fs::rename(&input, &moved).unwrap();
                    std::fs::write(&input, original).unwrap();
                    command(hwnd, insert);
                    assert_eq!(version(), before);
                    assert_eq!(page(), old_page);
                    assert_eq!(state.preview.borrow().notice(), Some("디스크의 원본 파일이 바뀌어 행을 넣지 않았습니다."));
                    std::fs::rename(&input, scratch.path().join(format!("insert-replaced.{ext}"))).unwrap();
                    std::fs::rename(moved, &input).unwrap();
                }
                assert!(edit_menu_enabled(hwnd, delete));
                command(hwnd, if inserting { insert } else { delete });
                assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
                let edited = page();
                assert_eq!(edited.merged_cells.len(), usize::from(inserting));
                assert_eq!(edited.table_cells.len(), if inserting { 3 } else { 2 });
                let (old, new) = (old_page.tables[0], edited.tables[0]);
                assert_eq!((old.x, old.y, old.width), (new.x, new.y, new.width));
                assert_eq!(units(new.height), if inserting { 7600 } else { 2000 });
                let row_heights = edited.table_cells.iter().filter(|cell| cell.column == 1)
                    .map(|cell| units(cell.bounds.height)).collect::<Vec<_>>();
                if inserting {
                    assert_eq!(row_heights, [2000, 2800, 2800]);
                    assert_eq!(units(edited.merged_cells[0].bounds.height), row_heights.iter().sum::<u32>());
                } else {
                    assert_eq!(row_heights, [2000]);
                    assert!(edited.table_cells.iter().all(|cell| units(cell.bounds.height) == 2000));
                }

                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(page().table_cells, old_page.table_cells);
                assert_eq!(page().merged_cells, old_page.merged_cells);
                let undone = version();
                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(version(), undone);
                shortcut(state, hwnd, VK_Z.0, true, true);
                assert_eq!(page().table_cells, edited.table_cells);
                assert_eq!(page().merged_cells, edited.merged_cells);

                let output = scratch.path().join(format!("output-{inserting}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(output.clone()).unwrap();
                let table = reader.tables(saved, Paragraph { section: 0, index: 0 }).unwrap()[0];
                let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
                assert_eq!(reader.cell_paragraph(saved, cell(0, 1)), Ok("위🦀"));
                if inserting {
                    assert_eq!(reader.cell_paragraph(saved, cell(1, 1)), Ok(""));
                    assert_eq!(reader.cell_paragraph(saved, cell(2, 1)), Ok("아래🗑"));
                } else {
                    assert_eq!(reader.cell_paragraph(saved, cell(0, 0)), Ok("병합🙂"));
                }
                let saved_layout = reader.page_layout(saved, 0..1).unwrap();
                assert_eq!(saved_layout.total_pages, 1);
                let saved_page = &saved_layout.pages[0];
                assert_eq!(saved_page.text, edited.text);
                assert_eq!(saved_page.tables, edited.tables);
                assert_eq!(saved_page.table_cells, edited.table_cells);
                assert_eq!(saved_page.merged_cells, edited.merged_cells);
                assert_eq!(std::fs::read(input).unwrap(), original);
                if inserting {
                    let inserted_bytes = std::fs::read(&output).unwrap();
                    state.open_document_path(hwnd, output.clone());
                    let before_reverse = version();
                    let inserted_page = page();
                    for row in [0, 2] {
                        click_table_cell(&window, row, 1, false);
                        assert!(!edit_menu_enabled(hwnd, delete));
                        command(hwnd, delete);
                        shortcut(state, hwnd, VK_Z.0, true, false);
                        assert_eq!(version(), before_reverse);
                        assert_eq!(page(), inserted_page);
                    }
                    click_table_cell(&window, 1, 1, false);
                    assert!(edit_menu_enabled(hwnd, delete));
                    command(hwnd, delete);
                    assert_eq!(version().revision, before_reverse.revision + 1, "{:?}", state.preview.borrow().notice());
                    let reversed_page = page();
                    assert_eq!(reversed_page.tables, old_page.tables);
                    assert_eq!(reversed_page.table_cells, old_page.table_cells);
                    assert_eq!(reversed_page.merged_cells, old_page.merged_cells);
                    assert_eq!(reversed_page.text, old_page.text);
                    shortcut(state, hwnd, VK_Z.0, true, false);
                    assert_eq!(page(), inserted_page);
                    let undone = version();
                    shortcut(state, hwnd, VK_Z.0, true, false);
                    assert_eq!(version(), undone);
                    shortcut(state, hwnd, VK_Z.0, true, true);
                    assert_eq!(page(), reversed_page);
                    let reverse_copy = scratch.path().join(format!("reverse.{ext}"));
                    state.preview.borrow_mut().save_new_file(reverse_copy.clone()).unwrap();
                    let reopened = reader.open_file(reverse_copy).unwrap();
                    let saved = reader.page_layout(reopened, 0..1).unwrap();
                    assert_eq!(saved.total_pages, 1);
                    assert_eq!(saved.pages[0], reversed_page);
                    assert_eq!(reader.cell_paragraph(reopened, cell(0, 1)), Ok("위🦀"));
                    assert_eq!(reader.cell_paragraph(reopened, cell(1, 1)), Ok("아래🗑"));
                    assert_eq!(std::fs::read(output).unwrap(), inserted_bytes);
                    println!("{ext}: HWND reverse, adjacent layout, same-format reopen and Undo/Redo verified");
                }
            }
            let inserted = std::fs::read(scratch.path().join("output-true.hwpx")).unwrap();
            let protected_hwpx = subdivision_fixture::protect_first_cell(&inserted);
            let protected_doc = reader.open_document(&protected_hwpx).unwrap();
            let protected_hwp = reader.encode_document(protected_doc, DocumentFormat::Hwp).unwrap();
            for (ext, bytes) in [("hwp", protected_hwp), ("hwpx", protected_hwpx)] {
                let input = scratch.path().join(format!("protected-reverse.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                click_table_cell(&window, 1, 1, false);
                let before = version();
                let original = page();
                assert!(!edit_menu_enabled(hwnd, delete));
                command(hwnd, delete);
                shortcut(state, hwnd, VK_Z.0, true, false);
                assert_eq!(version(), before);
                assert_eq!(page(), original);
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                println!("{ext}: protected merged neighbor refused without edit or Undo");
            }
        });
    }

    #[test]
    fn native_n007_repeated_row_menu_uses_current_table_and_preserves_history() {
        use super::super::window_tabs_test::click_owned_table_cell;
        use jueony_editor_native::{TablePageBreak, TablePagination, open};

        on_test_desktop("N007RepeatedRowMenu", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph, byte: 0 };
            let blank = editor.create_document().unwrap();
            let body = editor.paste_body(blank, at, at, "\n별도 본문").unwrap().version;
            let created = editor.insert_table_with_width(body, at, 4, 2, PageLength(18000)).unwrap();
            let table = created.table;
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let texts = [["제목 A", "제목 B"], ["제목 C", "제목 D"], ["본문 A", "본문 B"], ["본문 C", "본문 D"]];
            let mut version = created.version;
            for (row, cells) in texts.iter().enumerate() {
                for (column, text) in cells.iter().enumerate() {
                    version = editor.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph: cell(row as u16, column as u16), bytes: 0..0 },
                        replacement: text,
                    }).unwrap().version;
                }
            }
            let plain = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
            let heading = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
            let repeated = editor.set_table_pagination(version, table, heading).unwrap();
            let repeated_bytes = editor.encode_document(repeated, DocumentFormat::Hwpx).unwrap();
            let multi = editor.open_document(&repeated_bytes).unwrap();
            let other_anchor = (1..=4).map(|index| Paragraph { section: 0, index })
                .find(|&p| editor.paragraph(multi, p) == Ok("별도 본문")).unwrap();
            let multi = editor.insert_table_with_width(multi, TextPosition { paragraph: other_anchor, byte: 0 },
                1, 2, PageLength(14000)).unwrap();
            let mut merged = Vec::new();
            for (start, end) in [((0, 0), (0, 1)), ((1, 0), (2, 0))] {
                let plain = editor.open_document(&plain).unwrap();
                let span = editor.edit_table_span(plain, table, TableSpanEdit::Merge { start, end }).unwrap();
                let bytes = editor.encode_document(span, DocumentFormat::Hwpx).unwrap();
                merged.push(editor.open_document(&repeat_first_two_rows_in_merged_fixture(&bytes)).unwrap());
            }
            let menu = MenuCommand::DeleteTableRow;
            let current = || {
                let preview = state.preview.borrow();
                let (version, page) = preview.page_with_version().unwrap();
                (version, page.clone())
            };
            let reject = || {
                assert!(!edit_menu_enabled(hwnd, menu));
                let before = current();
                command(hwnd, menu);
                assert_eq!(current(), before);
            };
            let load = |editor: &mut jueony_editor_native::Jueony, version, format, ext, name| {
                let path = scratch.path().join(format!("{name}.{ext}"));
                let bytes = editor.encode_document(version, format).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                (path, bytes)
            };
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (index, &fixture) in merged.iter().enumerate() {
                    let (source, bytes) = load(&mut editor, fixture, format, ext, if index == 0 { "horizontal" } else { "vertical" });
                    let stored = editor.open_file(source.clone()).unwrap();
                    assert_eq!(editor.table_pagination(stored, table).unwrap(), heading);
                    assert_eq!(current().1.merged_cells.len(), 1);
                    click_table_cell(&window, 0, 0, index == 0);
                    reject();
                    click_table_cell(&window, 2, 1, false);
                    reject();
                    assert!(std::fs::read(source).unwrap() == bytes);
                }
                let (source, bytes) = load(&mut editor, multi.version, format, ext, "multiple");
                click_owned_table_cell(&window, table, 0, 0);
                reject();
                click_owned_table_cell(&window, table, 2, 0);
                assert!(edit_menu_enabled(hwnd, menu));
                click_owned_table_cell(&window, multi.table, 0, 0);
                reject();
                assert!(std::fs::read(source).unwrap() == bytes);

                for (row, name) in [(0, "first-title"), (2, "first-body")] {
                    let (source, bytes) = load(&mut editor, repeated, format, ext, name);
                    click_table_cell(&window, 1, 0, false);
                    reject();
                    click_table_cell(&window, row, 0, false);
                    assert!(edit_menu_enabled(hwnd, menu), "{format:?}, row {row}");
                    let before = current();
                    command(hwnd, menu);
                    let after = current();
                    assert_eq!(after.0.revision, before.0.revision + 1, "{:?}", state.preview.borrow().notice());
                    assert_eq!(after.1.table_cells.len(), 6);
                    if row == 0 {
                        click_table_cell(&window, 0, 0, false);
                        reject();
                    }
                    command(hwnd, MenuCommand::Undo);
                    let undone = current();
                    assert_eq!(undone.1, before.1);
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(current(), undone);
                    command(hwnd, MenuCommand::Redo);
                    assert_eq!(current().1, after.1);
                    let output = scratch.path().join(format!("{name}-copy.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = editor.open_file(output.clone()).unwrap();
                    assert_eq!(editor.table_pagination(saved, table).unwrap(),
                        TablePagination { header_rows: if row == 0 { 1 } else { 2 }, ..heading });
                    for (index, (_, values)) in texts.iter().enumerate().filter(|(index, _)| *index != usize::from(row)).enumerate() {
                        for (column, expected) in values.iter().enumerate() {
                            assert_eq!(editor.cell_paragraph(saved, cell(index as u16, column as u16)).unwrap(), *expected);
                        }
                    }
                    state.open_document_path(hwnd, output);
                    assert_eq!(current().1, after.1);
                    assert!(std::fs::read(source).unwrap() == bytes);
                    println!("{format:?} {name}: WM_COMMAND, same-format reopen and one Undo/Redo");
                }
            }
        });
    }

    #[test]
    fn native_delete_table_strips_preserves_survivors_and_history_in_both_formats() {
        use jueony_editor_native::{TablePageBreak, TablePagination};

        on_test_desktop("DeleteTableStrips", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = |index| Paragraph { section: 0, index };
            let at = TextPosition { paragraph: paragraph(0), byte: 0 };
            let blank = editor.create_document().unwrap();
            let body = editor.paste_body(blank, at, at, "\n보존 본문").unwrap().version;
            let created = editor.insert_table_with_width(body, at, 3, 3, PageLength(27000)).unwrap();
            let table = created.table;
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let entries = [["AA", "AB", "AC"], ["BA", "BB", "BC"], ["CA", "CB", "CC"]];
            let widths = [9000, 9100, 9200];
            let heights = [3100, 4200, 5300];
            let mut seed = created.version;
            for row in 0..3 {
                seed = editor.set_table_cell_size(seed, cell(row, row),
                    (PageLength(widths[usize::from(row)]), PageLength(heights[usize::from(row)]))).unwrap();
                for col in 0..3 {
                    seed = editor.replace_cell_text(ReplaceCellText {
                        version: seed, range: CellTextRange { paragraph: cell(row, col), bytes: 0..0 },
                        replacement: entries[usize::from(row)][usize::from(col)],
                    }).unwrap().version;
                }
            }
            let body_index = (1..=3).find(|&index| editor.paragraph(seed, paragraph(index)) == Ok("보존 본문")).unwrap();
            let fixture = editor.encode_document(seed, DocumentFormat::Hwpx).unwrap();
            let merged_source = editor.open_document(&fixture).unwrap();
            let merged = editor.edit_table_span(merged_source, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
            let heading_source = editor.open_document(&fixture).unwrap();
            let heading = editor.set_table_pagination(heading_source, table,
                TablePagination { page_break: TablePageBreak::None, header_rows: 1, repeat_header: true }).unwrap();
            let nested = editor.open_document(include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
            let single_row = editor.open_document(&fixture).unwrap();
            let single_row = editor.delete_table_strip(single_row, cell(0, 0), true).unwrap().0;
            let single_row = editor.delete_table_strip(single_row, cell(0, 0), true).unwrap().0;
            let single_column = editor.open_document(&fixture).unwrap();
            let single_column = editor.delete_table_strip(single_column, cell(0, 0), false).unwrap().0;
            let single_column = editor.delete_table_strip(single_column, cell(0, 0), false).unwrap().0;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let shown = || state.preview.borrow().page().unwrap().table_cells.clone();
            let focused_size = || state.preview.borrow().table_cell_size_target().map(|(_, size)| size);
            let reject = |menu| {
                assert!(!edit_menu_enabled(hwnd, menu));
                let before = version();
                let grid = shown();
                command(hwnd, menu);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), before);
                assert_eq!(shown(), grid);
            };
            let row_menu = MenuCommand::DeleteTableRow;
            let column_menu = MenuCommand::DeleteTableColumn;
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for (name, source, row, col, menus) in [
                    ("merged", merged, 1, 1, vec![row_menu, column_menu]),
                    ("heading", heading, 1, 1, vec![row_menu, column_menu]),
                    ("last-row", single_row, 0, 0, vec![row_menu]),
                    ("last-column", single_column, 0, 0, vec![column_menu]),
                ] {
                    let input = scratch.path().join(format!("{name}.{ext}"));
                    let bytes = editor.encode_document(source, format).unwrap();
                    std::fs::write(&input, &bytes).unwrap();
                    state.open_document_path(hwnd, input.clone());
                    click_table_cell(&window, row, col, false);
                    for menu in menus { reject(menu); }
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }
                let input = scratch.path().join(format!("nested.{ext}"));
                let bytes = editor.encode_document(nested, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let mark = state.preview.borrow().page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                assert!(state.preview.borrow_mut().begin_text_drag(mark.x + mark.width / 2.0, mark.y + mark.height / 2.0).is_some());
                reject(row_menu);
                reject(column_menu);
                assert_eq!(std::fs::read(input).unwrap(), bytes);

                for by_row in [true, false] {
                    let menu = if by_row { row_menu } else { column_menu };
                    let input = scratch.path().join(format!("plain-{by_row}.{ext}"));
                    let bytes = editor.encode_document(seed, format).unwrap();
                    std::fs::write(&input, &bytes).unwrap();
                    state.open_document_path(hwnd, input.clone());
                    click_table_cell(&window, 1, 1, false);
                    for key in [VK_F5, VK_RIGHT] {
                        shortcut(state, hwnd, key.0, false, false);
                    }
                    assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 2);
                    reject(menu);
                    assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 2);
                    click_table_cell(&window, 1, 1, false);
                    let before = version();
                    let original = shown();
                    let initial_focus = (PageLength(9100), PageLength(4200));
                    assert_eq!(focused_size(), Some(initial_focus));
                    assert!(edit_menu_enabled(hwnd, menu));
                    command(hwnd, menu);
                    assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
                    let remaining = shown();
                    assert_eq!(remaining.len(), 6);
                    let next_focus = if by_row { (PageLength(9100), PageLength(5300)) } else { (PageLength(9200), PageLength(4200)) };
                    assert_eq!(focused_size(), Some(next_focus));
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(shown(), original);
                    assert_eq!(focused_size(), None);
                    let undone = version();
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), undone);
                    command(hwnd, MenuCommand::Redo);
                    assert_eq!(shown(), remaining);
                    assert_eq!(focused_size(), None);
                    let output = scratch.path().join(format!("result-{by_row}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let saved = editor.open_file(output.clone()).unwrap();
                    let surviving_rows: &[u16] = if by_row { &[0, 2] } else { &[0, 1, 2] };
                    let surviving_columns: &[u16] = if by_row { &[0, 1, 2] } else { &[0, 2] };
                    for (row, &old_row) in surviving_rows.iter().enumerate() {
                        for (col, &old_col) in surviving_columns.iter().enumerate() {
                            let address = cell(row as u16, col as u16);
                            let (old_row, old_col) = (usize::from(old_row), usize::from(old_col));
                            assert_eq!(editor.cell_paragraph(saved, address), Ok(entries[old_row][old_col]));
                            assert_eq!(editor.table_cell_size(saved, address), Ok((PageLength(widths[old_col]), PageLength(heights[old_row]))));
                        }
                    }
                    assert_eq!(editor.paragraph(saved, paragraph(body_index)), Ok("보존 본문"));
                    state.open_document_path(hwnd, output);
                    assert_eq!(shown(), remaining);
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }
            }
        });
    }

    #[test]
    fn native_g042_equalizes_verified_two_by_two() {
        on_test_desktop("EqualTableBothFormats", |_| {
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
            let created = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(12000),
            ).unwrap();
            let cell = |row, column| CellParagraph { table: created.table, row, column, paragraph: 0 };
            let seed = editor.set_table_cell_size(created.version, cell(1, 1), (PageLength(8000), PageLength(6000))).unwrap();
            let seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell(1, 1), bytes: 0..0 }, replacement: "보존🙂",
            }).unwrap().version;
            let initial = [cell(0, 0), cell(1, 1)].map(|cell| editor.table_cell_size(seed, cell).unwrap());
            let height = initial.iter().map(|size| size.1.0).sum();
            let normalized = match_table_height_to_rows(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), height);
            for (format, ext, rows_first) in [
                (DocumentFormat::Hwp, "hwp", true), (DocumentFormat::Hwp, "hwp", false),
                (DocumentFormat::Hwpx, "hwpx", true), (DocumentFormat::Hwpx, "hwpx", false),
            ] {
                let version = editor.open_document(&normalized).unwrap();
                let bytes = editor.encode_document(version, format).unwrap();
                let input = scratch.path().join(format!("input-{rows_first}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                state.open_document_path(hwnd, input.clone());
                let bounds = || state.preview.borrow().page().unwrap().table_cells.clone();
                let before = bounds();
                let original_version = state.preview.borrow().page_with_version().unwrap().0;
                click_table_cell(&window, 0, 0, false);
                for menu in [MenuCommand::EqualTableRows, MenuCommand::EqualTableColumns] {
                    assert!(!edit_menu_enabled(hwnd, menu));
                    command(hwnd, menu);
                }
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, original_version);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(bounds(), before);
                let select = || {
                    click_table_cell(&window, 0, 0, false);
                    for key in [VK_F5, VK_RIGHT, VK_DOWN] {
                        shortcut(state, hwnd, key.0, false, false);
                    }
                    assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 4);
                };
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let page = || state.preview.borrow().page().unwrap().clone();
                let old = page();
                let axes = if rows_first {
                    [MenuCommand::EqualTableRows, MenuCommand::EqualTableColumns]
                } else {
                    [MenuCommand::EqualTableColumns, MenuCommand::EqualTableRows]
                };
                let mut stages = vec![old];
                for menu in axes {
                    select();
                    let revision = stamp().revision;
                    assert!(edit_menu_enabled(hwnd, menu), "{format:?}/{rows_first}/{menu:?}");
                    command(hwnd, menu);
                    assert_eq!(stamp().revision, revision + 1, "{format:?}/{rows_first}: {:?}", state.preview.borrow().notice());
                    let previous = stages.last().unwrap();
                    let next = page();
                    let same = |a: f64, b: f64| (a - b).abs() <= 1e-9;
                    for (before, after) in previous.table_cells.iter().zip(&next.table_cells) {
                        assert_eq!((before.table, before.row, before.column), (after.table, after.row, after.column));
                        if menu == MenuCommand::EqualTableRows {
                            assert!(same(before.bounds.x, after.bounds.x) && same(before.bounds.width, after.bounds.width));
                        } else {
                            assert!(same(before.bounds.y, after.bounds.y) && same(before.bounds.height, after.bounds.height));
                        }
                    }
                    let before = previous.tables[0];
                    let after = next.tables[0];
                    assert!(same(before.x, after.x) && same(before.y, after.y) && same(before.width, after.width));
                    if stages.len() == 1 {
                        let intermediate = scratch.path().join(format!("intermediate-{rows_first}.{ext}"));
                        state.preview.borrow_mut().save_new_file(intermediate.clone()).unwrap();
                        let saved = editor.open_file(intermediate).unwrap();
                        assert_eq!(editor.page_layout(saved, 0..1).unwrap().pages[0], next,
                            "{format:?}/{rows_first}: first step reopen");
                    }
                    stages.push(next);
                }
                for stage in [1, 0] {
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(page(), stages[stage], "{format:?}/{rows_first} undo {stage}");
                }
                let undone = stamp();
                command(hwnd, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
                for stage in [1, 2] {
                    command(hwnd, MenuCommand::Redo);
                    assert_eq!(page(), stages[stage], "{format:?}/{rows_first} redo {stage}");
                }
                let output = scratch.path().join(format!("equal-{rows_first}.{ext}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output.clone()).unwrap();
                let width = initial.iter().map(|size| size.0.0).sum::<u32>();
                for row in 0..2 {
                    for column in 0..2 {
                        let expected = |total, index| PageLength(total / 2 + u32::from(index == 0) * (total % 2));
                        assert_eq!(editor.table_cell_size(reopened, cell(row, column)),
                            Ok((expected(width, column), expected(height, row))));
                    }
                }
                assert_eq!(editor.cell_paragraph(reopened, cell(1, 1)), Ok("보존🙂"));
                let pdf = editor.pdf_bytes(reopened, 0..1).unwrap();
                assert!(pdf.starts_with(b"%PDF-"));
                state.open_document_path(hwnd, output);
                assert_eq!(page(), stages[2]);
                assert!(std::fs::read(input).unwrap() == bytes);
                println!("{format:?}: rows_first={rows_first}, independent axes, both Undo/Redo and same-format reopen passed");
            }
        });
    }

    #[test]
    fn native_g042_columns_only_preserve_row_tracks_in_both_formats() {
        on_test_desktop("G042ColumnsOnly", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph: anchor, byte: 0 };
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let following = editor.paste_body(blank, at, at, "\nFollowing").unwrap().version;
            let created = editor.insert_table_with_width(following, at, 2, 2, PageLength(12001)).unwrap();
            let table = created.table;
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let seed = editor.set_table_cell_size(created.version, cell(1, 1), (PageLength(8000), PageLength(6000))).unwrap();
            let seed = editor.replace_cell_text(ReplaceCellText {
                version: seed, range: CellTextRange { paragraph: cell(1, 1), bytes: 0..0 }, replacement: "보존🙂",
            }).unwrap().version;
            let dims = [cell(0, 0), cell(1, 1)].map(|cell| editor.table_cell_size(seed, cell).unwrap());
            let width = dims.iter().map(|size| size.0.0).sum::<u32>();
            let height = dims.iter().map(|size| size.1.0).sum();
            let hwpx = match_table_height_to_rows(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), height);
            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let seed = editor.open_document(&hwpx).unwrap();
                let original = editor.encode_document(seed, format).unwrap();
                let input = scratch.path().join(format!("columns.{extension}"));
                std::fs::write(&input, &original).unwrap();
                let initial = editor.open_file(input.clone()).unwrap();
                state.open_document_path(hwnd, input.clone());
                let layout = || state.preview.borrow().page().unwrap().clone();
                let before = layout();
                let stamp = || state.preview.borrow().page_with_version().unwrap().0;
                let select = || {
                    click_table_cell(&window, 0, 0, false);
                    for key in [VK_F5, VK_RIGHT, VK_DOWN] {
                        shortcut(state, hwnd, key.0, false, false);
                    }
                };
                select();
                let stale = state.preview.borrow().equal_columns_target().unwrap();
                let second = scratch.path().join(format!("another.{extension}"));
                std::fs::write(&second, &original).unwrap();
                assert!(state.create_document_tab(hwnd, Some(second)));
                assert_eq!(state.preview.borrow_mut().apply_equal_columns(stale), Err(DocumentError::StaleVersion));
                state.open_document_path(hwnd, input.clone());
                select();
                let stale = state.preview.borrow().equal_columns_target().unwrap();
                let stale_rows = state.preview.borrow().equal_rows_target().unwrap();
                let original_path = scratch.path().join(format!("original-moved.{extension}"));
                std::fs::rename(&input, &original_path).unwrap();
                std::fs::write(&input, &original).unwrap();
                let unchanged = stamp();
                assert_eq!(state.preview.borrow_mut().apply_equal_columns(stale), Err(DocumentError::StaleVersion));
                assert_eq!(state.preview.borrow_mut().apply_equal_rows(stale_rows), Err(DocumentError::StaleVersion));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(stamp(), unchanged);
                assert_eq!(layout(), before);
                std::fs::rename(&input, scratch.path().join(format!("replacement.{extension}"))).unwrap();
                std::fs::rename(original_path, &input).unwrap();
                state.open_document_path(hwnd, input.clone());
                let old = stamp();
                select();
                assert!(edit_menu_enabled(hwnd, MenuCommand::EqualTableColumns));
                command(hwnd, MenuCommand::EqualTableColumns);
                assert_eq!(stamp().revision, old.revision + 1, "{:?}", state.preview.borrow().notice());
                let after = layout();
                assert_eq!(after.tables, before.tables);
                assert_eq!(after.table_cells.iter().map(|region| (region.bounds.y, region.bounds.height)).collect::<Vec<_>>(),
                    before.table_cells.iter().map(|region| (region.bounds.y, region.bounds.height)).collect::<Vec<_>>());
                let stable = |page: &jueony_editor_native::DocumentPage| page.text.iter().find(|run| run.text == "Following").unwrap().clone();
                assert_eq!(stable(&before), stable(&after));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(layout(), before);
                let undone = stamp();
                command(hwnd, MenuCommand::Undo);
                assert_eq!(stamp(), undone);
                command(hwnd, MenuCommand::Redo);
                assert_eq!(layout(), after);
                let copy = scratch.path().join(format!("columns-copy.{extension}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = editor.open_file(copy).unwrap();
                assert_eq!(editor.page_layout(saved, 0..1).unwrap().pages[0], after);
                for row in 0..2 {
                    for column in 0..2 {
                        let target = cell(row, column);
                        assert_eq!(editor.table_cell_size(saved, target),
                            Ok((PageLength(width / 2 + u32::from(column == 0) * (width % 2)), dims[usize::from(row)].1)));
                        assert_eq!(editor.cell_paragraph(saved, target), editor.cell_paragraph(initial, target));
                    }
                }
                assert_eq!(editor.cell_alignment(saved, cell(1, 1)), editor.cell_alignment(initial, cell(1, 1)));
                assert_eq!(std::fs::read(input).unwrap(), original);
            }
        });
    }

    #[test]
    fn native_hwpx_equal_rows_preserves_remainder_and_common_height_slack() {
        on_test_desktop("EqualTableRows", |_| {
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
            let created = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 4, 2, PageLength(24002),
            ).unwrap();
            let table = created.table;
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let original_heights = [2900, 3200, 5000, 6802];
            let mut seed = created.version;
            for (row, height) in original_heights.into_iter().enumerate() {
                let target = cell(row as u16, 0);
                let (width, _) = editor.table_cell_size(seed, target).unwrap();
                seed = editor.set_table_cell_size(seed, target, (width, PageLength(height))).unwrap();
            }
            let entries = [(0, 0, "이웃"), (1, 0, "첫 행"), (3, 1, "마지막")];
            for (row, column, replacement) in entries {
                seed = editor.replace_cell_text(ReplaceCellText {
                    version: seed, range: CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let common_height = original_heights.iter().sum::<u32>() + 3000;
            let input = scratch.path().join("rows.hwpx");
            let bytes = replace_table_dimension(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), "height", common_height);
            std::fs::write(&input, &bytes).unwrap();
            let second_tab = scratch.path().join("copy.hwpx");
            std::fs::write(&second_tab, &bytes).unwrap();
            let overflow = scratch.path().join("contents-too-tall.hwpx");
            let reopened = editor.open_document(&bytes).unwrap();
            let padding = editor.table_cell_padding(reopened, cell(3, 1)).unwrap().table_default;
            let tall = editor.set_table_cell_padding(reopened, cell(3, 1), Some([padding[0], padding[1], 2300, 2300])).unwrap();
            let overflow_bytes = editor.encode_document(tall, DocumentFormat::Hwpx).unwrap();
            std::fs::write(&overflow, &overflow_bytes).unwrap();
            let overflow_version = editor.open_document(&overflow_bytes).unwrap();
            let before_rejection = editor.encode_document(overflow_version, DocumentFormat::Hwpx).unwrap();
            assert_eq!(editor.equal_rows_pending(overflow_version, table, 2, (1, 3)), Ok(true));
            assert_eq!(editor.equalize_rows(overflow_version, table, 2, (1, 3)), Err(DocumentError::InvalidRange));
            assert_eq!(editor.encode_document(overflow_version, DocumentFormat::Hwpx).unwrap(), before_rejection);

            let menu = MenuCommand::EqualTableRows;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let shown = || state.preview.borrow().page().unwrap().table_cells.clone();
            let select = |reverse, full_width| {
                let (row, col, direction, across) = if reverse { (3, 1, VK_UP, VK_LEFT) } else { (1, 0, VK_DOWN, VK_RIGHT) };
                click_table_cell(&window, row, col, false);
                for key in [VK_F5, direction, direction] {
                    shortcut(state, hwnd, key.0, false, false);
                }
                if full_width {
                    shortcut(state, hwnd, across.0, false, false);
                }
            };

            state.open_document_path(hwnd, overflow.clone());
            select(true, true);
            assert!(edit_menu_enabled(hwnd, menu));
            let before = version();
            let original = shown();
            command(hwnd, menu);
            assert_eq!(version(), before, "{:?}", state.preview.borrow().notice());
            assert_eq!(shown(), original);
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);
            assert_eq!(std::fs::read(&overflow).unwrap(), overflow_bytes);

            assert!(state.create_document_tab(hwnd, Some(input.clone())));
            select(false, false);
            assert!(!edit_menu_enabled(hwnd, menu));
            let before = version();
            command(hwnd, menu);
            assert_eq!(version(), before);
            select(false, true);
            let target = state.preview.borrow().equal_rows_target().unwrap();
            assert!(state.create_document_tab(hwnd, Some(second_tab.clone())));
            select(true, true);
            assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 6);
            let before = version();
            assert_eq!(state.preview.borrow_mut().apply_equal_rows(target), Err(DocumentError::StaleVersion));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);

            let original = shown();
            let expected_heights = [2900, 5001, 5001, 5000];
            let mut first_result = None;
            for reverse in [true, false] {
                select(reverse, true);
                let before = version();
                assert!(edit_menu_enabled(hwnd, menu));
                command(hwnd, menu);
                assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
                assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 6);
                let applied = shown();
                for (after, before) in applied.iter().zip(&original) {
                    assert_eq!((after.bounds.x, after.bounds.width), (before.bounds.x, before.bounds.width));
                    if after.row == 0 {
                        assert_eq!(after.bounds, before.bounds);
                    }
                }
                if let Some(first) = &first_result {
                    assert_eq!(&applied, first);
                }
                first_result = Some(applied);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(shown(), original);
                let undone = version();
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), undone);
            }
            command(hwnd, MenuCommand::Redo);
            assert_eq!(shown(), *first_result.as_ref().unwrap());
            let output = scratch.path().join("equal-rows.hwpx");
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output.clone()).unwrap();
            for column in 0..2 {
                let heights = [0, 1, 2, 3].map(|row| editor.table_cell_size(saved, cell(row, column)).unwrap().1.0);
                assert_eq!(heights, expected_heights);
                assert_eq!(heights[1..].iter().sum::<u32>(), 15002);
            }
            for (row, column, text) in entries {
                assert_eq!(editor.cell_paragraph(saved, cell(row, column)), Ok(text));
            }
            let saved_bytes = std::fs::read(&output).unwrap();
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(saved_bytes)).unwrap();
            let xml = std::io::read_to_string(archive.by_name("Contents/section0.xml").unwrap()).unwrap();
            let section = roxmltree::Document::parse(&xml).unwrap();
            let table_node = section.descendants().find(|node| node.has_tag_name("tbl")).unwrap();
            let size = table_node.children().find(|node| node.has_tag_name("sz")).unwrap();
            assert_eq!(size.attribute("height").unwrap().parse::<u32>(), Ok(common_height));
            state.open_document_path(hwnd, output);
            assert_eq!(shown(), first_result.unwrap());
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            assert_eq!(std::fs::read(second_tab).unwrap(), bytes);
        });
    }

    #[test]
    fn native_hwpx_equal_columns_preserves_band_sum_and_remainder() {
        on_test_desktop("EqualTableColumns", |_| {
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
            let created = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 4, PageLength(24002),
            ).unwrap();
            let table = created.table;
            let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
            let mut seed = created.version;
            for (column, width) in [(1, 5000), (2, 6200), (3, 6802)] {
                let target = cell(0, column);
                let (_, height) = editor.table_cell_size(seed, target).unwrap();
                seed = editor.set_table_cell_size(seed, target, (PageLength(width), height)).unwrap();
            }
            for (target, replacement) in [(cell(0, 0), "이웃"), (cell(0, 1), "첫째"), (cell(1, 3), "마지막")] {
                seed = editor.replace_cell_text(ReplaceCellText {
                    version: seed, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let height = (0..2).map(|row| editor.table_cell_size(seed, cell(row, 0)).unwrap().1.0).sum();
            let input = scratch.path().join("columns.hwpx");
            let bytes = match_table_height_to_rows(&editor.encode_document(seed, DocumentFormat::Hwpx).unwrap(), height);
            std::fs::write(&input, &bytes).unwrap();
            let copy = scratch.path().join("other.hwpx");
            std::fs::write(&copy, &bytes).unwrap();
            let bad = scratch.path().join("invalid-total.hwpx");
            std::fs::write(&bad, replace_table_dimension(&bytes, "width", 24004)).unwrap();
            let merged = scratch.path().join("merged.hwpx");
            let merged_version = editor.edit_table_span(seed, table, TableSpanEdit::Merge { start: (0, 0), end: (1, 0) }).unwrap();
            std::fs::write(&merged, editor.encode_document(merged_version, DocumentFormat::Hwpx).unwrap()).unwrap();
            let nested = scratch.path().join("nested.hwpx");
            std::fs::write(&nested, include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
            let menu = MenuCommand::EqualTableColumns;
            let version = || state.preview.borrow().page_with_version().unwrap().0;
            let select = |full_band| {
                click_table_cell(&window, 1, 3, false);
                for key in [VK_F5, VK_LEFT, VK_LEFT] {
                    shortcut(state, hwnd, key.0, false, false);
                }
                if full_band {
                    shortcut(state, hwnd, VK_UP.0, false, false);
                }
            };
            let reject = || {
                assert!(!edit_menu_enabled(hwnd, menu));
                let before = version();
                command(hwnd, menu);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), before);
            };
            for path in [bad, merged] {
                state.open_document_path(hwnd, path);
                select(true);
                assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 6);
                reject();
            }
            state.open_document_path(hwnd, nested);
            let run = state.preview.borrow().page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
            assert!(state.preview.borrow_mut().begin_text_drag(run.x + run.width / 2.0, run.y + run.height / 2.0).is_some());
            for key in [VK_F5, VK_RIGHT] {
                shortcut(state, hwnd, key.0, false, false);
            }
            assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 2);
            reject();

            assert!(state.create_document_tab(hwnd, Some(input.clone())));
            select(false);
            reject();
            select(true);
            let target = state.preview.borrow().equal_columns_target().unwrap();
            assert!(state.create_document_tab(hwnd, Some(copy.clone())));
            select(true);
            let before = version();
            assert_eq!(state.preview.borrow_mut().apply_equal_columns(target), Err(DocumentError::StaleVersion));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), before);

            let shown = || state.preview.borrow().page().unwrap().table_cells.clone();
            let before_regions = shown();
            assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 6);
            assert!(edit_menu_enabled(hwnd, menu));
            command(hwnd, menu);
            assert_eq!(version().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(state.preview.borrow().cell_view_overlay().1.len(), 6);
            let applied = shown();
            for (new, old) in applied.iter().zip(&before_regions) {
                assert_eq!((new.bounds.y, new.bounds.height), (old.bounds.y, old.bounds.height));
                if new.column == 0 {
                    assert_eq!(new.bounds, old.bounds);
                }
            }
            assert!(!edit_menu_enabled(hwnd, menu));
            command(hwnd, MenuCommand::Undo);
            assert_eq!(shown(), before_regions);
            let undone = version();
            command(hwnd, MenuCommand::Undo);
            assert_eq!(version(), undone);
            command(hwnd, MenuCommand::Redo);
            assert_eq!(shown(), applied);

            let output = scratch.path().join("equal.hwpx");
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let saved = editor.open_file(output.clone()).unwrap();
            for row in 0..2 {
                let widths = [0, 1, 2, 3].map(|column| editor.table_cell_size(saved, cell(row, column)).unwrap().0.0);
                assert_eq!(widths, [6001, 6001, 6001, 6000]);
                assert_eq!(widths[1..].iter().sum::<u32>(), 18002);
            }
            for (target, text) in [(cell(0, 0), "이웃"), (cell(0, 1), "첫째"), (cell(1, 3), "마지막")] {
                assert_eq!(editor.cell_paragraph(saved, target), Ok(text));
            }
            state.open_document_path(hwnd, output);
            assert_eq!(shown(), applied);
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            assert_eq!(std::fs::read(copy).unwrap(), bytes);
        });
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
        fn change_context_cell(owner: HWND) {
            let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
            let mut preview = state.preview.borrow_mut();
            let run = preview.page().unwrap().text.iter().find(|run| run.text == "같은 행").unwrap();
            let bounds = run.bounds;
            preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).unwrap();
        }

        on_test_desktop("TableCellSize", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let sender = WPARAM(hwnd.0 as usize);
            let context_position = |row, column| {
                let point = ClientPoint::from_mouse_parameter(table_cell_pointer(&window, row, column, false).0);
                let mut screen = POINT { x: point.x, y: point.y };
                assert!(unsafe { ClientToScreen(hwnd, &mut screen) }.as_bool());
                LPARAM(((screen.y as u16 as isize) << 16) | screen.x as u16 as isize)
            };
            let show_context = |position| {
                unsafe { SendMessageW(hwnd, WM_CONTEXTMENU, Some(sender), Some(position)) };
            };
            let scratch = tempfile::tempdir().unwrap();
            let anchor = Paragraph { section: 0, index: 0 };
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let mut source = editor.insert_table_with_width(
                blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(24003),
            ).unwrap().version;
            let table = editor.tables(source, anchor).unwrap()[0];
            let precise = (PageLength(11338), PageLength(2552));
            source = editor.set_table_cell_size(source, CellParagraph { table, row: 0, column: 0, paragraph: 0 }, precise).unwrap();
            let entries = [(0, 0, "선택"), (1, 0, "같은 열"), (0, 1, "같은 행"), (1, 1, "이웃")];
            for (row, column, replacement) in entries {
                let paragraph = CellParagraph { table, row, column, paragraph: 0 };
                source = editor.replace_cell_text(ReplaceCellText {
                    version: source, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
                }).unwrap().version;
            }
            let hwpx = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
            let protected_fixtures = [
                ("protected-cell", "<hp:tc ", 2, " protect=\"0\"", " protect=\"1\""),
                ("locked-table", "<hp:tbl ", 0, " lock=\"0\"", " lock=\"1\""),
            ].map(|(name, tag, index, old, new)| {
                let bytes = rewrite_table_fixture(&hwpx, |mut xml| {
                    let start = xml.match_indices(tag).nth(index).unwrap().0;
                    let end = start + xml[start..].find('>').unwrap();
                    let attributes = xml[start..end].replace(old, new);
                    assert_ne!(attributes, xml[start..end]);
                    xml.replace_range(start..end, &attributes);
                    xml
                });
                (name, bytes)
            });
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let input = scratch.path().join(format!("source.{ext}"));
                let other = scratch.path().join(format!("other.{ext}"));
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
                assert_eq!(initial, precise);
                assert_eq!((format_mm(initial.0), format_mm(initial.1)), ("39.998".to_owned(), "9.003".to_owned()));
                unsafe {
                    let _ = SetActiveWindow(hwnd);
                    let _ = SetFocus(Some(hwnd));
                }
                let (selection, _) = state.preview.borrow().table_cell_size_target().unwrap();
                let context = context_position(0, 0);
                assert!(!state.table_cell_size_context_menu(hwnd, sender, context_position(0, 1)));
                assert!(!state.table_cell_size_context_menu(hwnd, WPARAM(0), LPARAM(-1)));
                drive_single_item_popup(hwnd, false, None, || show_context(context));
                drive_single_item_popup(hwnd, false, None, || show_context(LPARAM(-1)));
                assert!(state.preview.borrow().verify_table_cell_target(&selection).is_ok());
                open_dialog_with(&window, Action::Cancel, || {
                    drive_single_item_popup(hwnd, true, None, || show_context(context));
                });
                assert!(state.preview.borrow().verify_table_cell_target(&selection).is_ok());
                drive_single_item_popup(hwnd, true, Some(change_context_cell), || show_context(context));
                assert_eq!(state.preview.borrow().notice(), Some("표 크기 메뉴를 연 뒤 대상이 변경되었습니다."));
                assert_eq!(state.preview.borrow().verify_table_cell_target(&selection), Err(DocumentError::StaleVersion));
                assert_eq!(version(), original);
                select_marker(&mut state.preview.borrow_mut());
                drive_single_item_popup(hwnd, true, Some(change_context_cell), || show_context(LPARAM(-1)));
                assert_eq!(state.preview.borrow().notice(), Some("표 크기 메뉴를 연 뒤 대상이 변경되었습니다."));
                assert_eq!(version(), original);
                select_marker(&mut state.preview.borrow_mut());
                for action in [Action::Cancel, Action::Unchanged(initial)] {
                    open_dialog(&window, action);
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), original);
                    assert_eq!(selected_size(), initial);
                    assert!(!state.preview.borrow().has_unsaved_changes());
                }
                let mut external = jueony_editor_native::open();
                let external_version = external.open_document(&bytes).unwrap();
                let external_table = external.tables(external_version, anchor).unwrap()[0];
                let replacement_document = external.set_table_cell_size(
                    external_version, CellParagraph { table: external_table, row: 0, column: 0, paragraph: 0 },
                    (PageLength(12400), precise.1),
                ).unwrap();
                let replacement = external.encode_document(replacement_document, format).unwrap();
                assert_ne!(replacement, bytes);
                open_dialog(&window, Action::ReplaceSource(input.clone(), replacement.clone()));
                assert_eq!(
                    state.preview.borrow().notice(),
                    Some("표 크기 창을 열었을 때의 대상이 변경되었습니다."),
                );
                assert_eq!(version(), original);
                assert_eq!(selected_size(), initial);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), original);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(std::fs::read(&input).unwrap(), replacement);
                std::fs::write(&input, &bytes).unwrap();

                open_dialog(&window, Action::LockSource(input.clone()));
                assert!(SIZE_SOURCE_LOCK.with_borrow_mut(Option::take).is_some());
                assert_eq!(state.preview.borrow().notice(), Some("표 크기 창을 열었을 때의 대상이 변경되었습니다."));
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), original);
                assert_eq!(selected_size(), initial);
                assert_eq!(std::fs::read(&input).unwrap(), bytes);

                let unchanged = scratch.path().join(format!("unchanged.{ext}"));
                state.preview.borrow_mut().save_new_file(unchanged.clone()).unwrap();
                assert_eq!(std::fs::read(unchanged).unwrap(), editor.encode_document(baseline, format).unwrap());

                open_dialog(&window, Action::ReplaceEditor);
                let notice = || state.preview.borrow().notice().map(str::to_owned);
                let stale = Some("표 크기 창을 열었을 때의 대상이 변경되었습니다.".to_owned());
                assert_eq!(notice(), stale);
                let replacement = version();
                assert_ne!(replacement.document, original.document);
                assert_eq!(replacement.revision, original.revision);
                assert_eq!(selected_size(), initial);
                assert!(!state.preview.borrow().has_unsaved_changes());
                let original = replacement;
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

                for (axis, input_text, applied) in [
                    ("width", format!("40, {}", format_mm(initial.1)), (PageLength(11339), initial.1)),
                    ("height", format!("{}, 9", format_mm(initial.0)), (initial.0, PageLength(2551))),
                ] {
                    state.open_document_path(hwnd, input.clone());
                    click_table_cell(&window, 0, 0, false);
                    let before = version();
                    if axis == "width" {
                        let context = context_position(0, 0);
                        open_dialog_with(&window, Action::Input(input_text), || {
                            drive_single_item_popup(hwnd, true, None, || show_context(context));
                        });
                    } else {
                        open_dialog_with(&window, Action::Input(input_text), || {
                            drive_single_item_popup(hwnd, true, None, || show_context(LPARAM(-1)));
                        });
                    }
                    assert_eq!(version().revision, before.revision + 1, "{ext}/{axis}: {:?}", notice());
                    assert_eq!(selected_size(), applied);
                    command(hwnd, MenuCommand::Undo);
                    let undone = version();
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), undone);
                    click_table_cell(&window, 0, 0, false);
                    assert_eq!(selected_size(), initial);
                    command(hwnd, MenuCommand::Redo);
                    let output = scratch.path().join(format!("{axis}.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let reopened = editor.open_file(output).unwrap();
                    for ((row, column, expected), (width, height)) in entries.into_iter().zip(before_sizes) {
                        let table = editor.tables(reopened, anchor).unwrap()[0];
                        assert_eq!(editor.cell_paragraph(reopened, CellParagraph { table, row, column, paragraph: 0 }).unwrap(), expected);
                        assert_eq!(editor_size(&editor, reopened, row, column),
                            (if column == 0 { applied.0 } else { width }, if row == 0 { applied.1 } else { height }));
                    }
                }
                state.open_document_path(hwnd, input.clone());
                click_table_cell(&window, 0, 0, false);
                let original = version();
                open_dialog(&window, Action::ReplaceSourceIdentity(input.clone()));
                assert_eq!(notice(), stale);
                command(hwnd, MenuCommand::Undo);
                assert_eq!(version(), original);
                assert_eq!(selected_size(), initial);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(std::fs::read(&input).unwrap(), bytes);
                std::fs::remove_file(input.with_extension("displaced")).unwrap();
                assert_eq!(std::fs::read(other).unwrap(), bytes);
                println!("{ext}: pointer and keyboard context, exact modal units, stale selection/editor/version/tab/source, one Undo/Redo and reopen");

                for (case, fixture) in &protected_fixtures {
                    let mut verifier = jueony_editor_native::open();
                    let fixture_version = verifier.open_document(fixture).unwrap();
                    let protected = if format == DocumentFormat::Hwpx {
                        fixture.clone()
                    } else {
                        verifier.encode_document(fixture_version, format).unwrap()
                    };
                    let path = scratch.path().join(format!("{case}.{ext}"));
                    std::fs::write(&path, &protected).unwrap();
                    let protected_version = verifier.open_file(path.clone()).unwrap();
                    let table = verifier.tables(protected_version, anchor).unwrap()[0];
                    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                    let baseline = verifier.page_layout(protected_version, 0..1).unwrap();
                    assert!(verifier.set_table_cell_size(protected_version, cell, (PageLength(11339), precise.1)).is_err(), "{ext}/{case}");
                    assert!(state.create_document_tab(hwnd, Some(path.clone())));
                    click_table_cell(&window, 0, 0, false);
                    let before = version();
                    assert!(!edit_menu_enabled(hwnd, MenuCommand::TableCellSize), "{ext}/{case}");
                    assert!(!state.table_cell_size_context_menu(hwnd, sender, context_position(0, 0)), "{ext}/{case}");
                    assert!(!state.table_cell_size_context_menu(hwnd, sender, LPARAM(-1)), "{ext}/{case}");
                    command(hwnd, MenuCommand::TableCellSize);
                    command(hwnd, MenuCommand::Undo);
                    assert_eq!(version(), before);
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    assert_eq!(std::fs::read(path).unwrap(), protected);
                    let output = scratch.path().join(format!("{case}-copy.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let reopened = verifier.open_file(output).unwrap();
                    assert_eq!(verifier.page_layout(reopened, 0..1).unwrap(), baseline, "{ext}/{case}");
                    let table = verifier.tables(reopened, anchor).unwrap()[0];
                    assert!(verifier.table_cell_size(reopened, CellParagraph { table, ..cell }).is_err());
                    println!("{ext}/{case}: size edit disabled; bytes, layout, Undo and reopened protection retained");
                }
            }
        });
    }
}
