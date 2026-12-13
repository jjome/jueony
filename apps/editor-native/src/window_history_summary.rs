use super::{WindowState, invalidate};
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::{
    DocumentVersion, FontWeight, Jueony, Paragraph,
    document_compare::{ComparisonSelection, DocumentComparison, FlatTableComparison, ParagraphChangeKind},
    workspaces::{WorkspaceId, WorkspaceStore},
};
use std::{cell::RefCell, fmt::Write, ops::Range, path::PathBuf};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, HMENU,
                KillTimer, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetTimer,
                SetWindowPos, ShowWindow, WS_BORDER, WS_CHILD, WS_TABSTOP, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

pub(super) const SUMMARY_TIMER: usize = 0x483;
const TEXT: u16 = 1730;
const BODY: u16 = 1731;
const CELL: u16 = 1732;
const CLOSE: u16 = 1733;

#[derive(Default)]
pub(super) struct HistorySummaryPane(RefCell<Option<Visible>>);

pub(super) struct SummaryScope {
    tab: DocumentTabId,
    current: DocumentVersion,
    workspace: WorkspaceId,
    revision: u64,
    directory: PathBuf,
}

impl SummaryScope {
    pub(super) fn capture(tab: DocumentTabId, current: DocumentVersion, store: &WorkspaceStore) -> Option<Self> {
        Some(Self {
            tab, current, workspace: store.state().active_workspace()?, revision: store.state().revision(),
            directory: store.directory().to_owned(),
        })
    }

    fn workspace_is_current(&self) -> bool {
        crate::workspace_session::WorkspaceSession::store_at(&self.directory).is_ok_and(|store| {
            store.state().active_workspace() == Some(self.workspace) && store.state().revision() == self.revision
        })
    }
}

struct Visible {
    scope: SummaryScope,
    text: HWND,
    close: HWND,
    navigation: Option<Navigation>,
}

struct Navigation {
    report: DocumentComparison,
    saved: Jueony,
    targets: Vec<(HWND, ComparisonSelection)>,
}

impl Visible {
    fn controls(&self) -> impl Iterator<Item = HWND> + '_ {
        [self.text, self.close].into_iter().chain(
            self.navigation.iter().flat_map(|navigation| navigation.targets.iter().map(|(window, _)| *window)))
    }
}

fn history_summary_height(client: i32, minimum: i32, dpi: u32, shares_with_chat: bool) -> i32 {
    if !shares_with_chat {
        return client;
    }
    use crate::window::window_chat_pane::scale;
    let chat_minimum = scale(72, dpi);
    (client / 2).min(scale(245, dpi)).max(minimum).min(client.saturating_sub(chat_minimum))
}

impl HistorySummaryPane {
    pub(super) fn present(&self) -> bool {
        self.0.try_borrow().is_ok_and(|state| state.is_some())
    }

    pub(super) fn layout(
        &self, owner: HWND, right: Range<i32>, client_height: i32, dpi: u32, shares_with_chat: bool,
    ) -> i32 {
        let Ok(state) = self.0.try_borrow() else { return 0 };
        let Some(visible) = state.as_ref() else { return 0 };
        let controls: Vec<_> = visible.controls().collect();
        drop(state);
        let button_height = (26 * dpi as i32 / 96).max(26);
        let count = controls.len() as i32 - 1;
        let minimum_text = 52 * dpi as i32 / 96;
        let height = history_summary_height(client_height, minimum_text + count * button_height, dpi, shares_with_chat);
        let top = height - count * button_height;
        if right.is_empty() || top < minimum_text {
            for child in controls {
                if unsafe { GetFocus() } == child { let _ = unsafe { SetFocus(Some(owner)) }; }
                let _ = unsafe { ShowWindow(child, SW_HIDE) };
            }
            return 0;
        }
        let place = |window, y, height| unsafe {
            let _ = SetWindowPos(window, None, right.start, y, right.end - right.start, height,
                SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        };
        place(controls[0], 0, top);
        for (index, button) in controls.into_iter().skip(1).enumerate() {
            place(button, top + index as i32 * button_height, button_height);
        }
        height
    }
}

impl WindowState {
    pub(super) fn publish_history_summary(
        &self, owner: HWND, scope: SummaryScope, report: &DocumentComparison, names: [&str; 2],
    ) {
        let (text, _) = representative(report, names, false);
        self.install_history_summary(owner, scope, &text, None);
    }

    pub(super) fn publish_current_history_summary(
        &self, owner: HWND, scope: SummaryScope, report: DocumentComparison, saved: Jueony, names: [&str; 2],
    ) {
        let (mut text, mut targets) = representative(&report, names, true);
        if let Some(selection) = targets[1]
            && self.preview.borrow().comparison_target_visibility(&report, std::iter::once(selection)).next() == Some(false)
        {
            targets[1] = None;
            text.push_str("\r\n병합 셀 강조 위치를 확인할 수 없어 주소만 표시합니다.\r\n");
        }
        self.install_history_summary(owner, scope, &text, Some((report, saved, targets)));
    }

    fn install_history_summary(
        &self, owner: HWND, scope: SummaryScope, text: &str,
        navigation: Option<(DocumentComparison, Jueony, [Option<ComparisonSelection>; 2])>,
    ) {
        if self.active_document_tab() != Some(scope.tab) || !self.preview.borrow().is_current_version(scope.current)
            || !scope.workspace_is_current()
        {
            return;
        }
        self.clear_history_summary(owner);
        let text: Vec<_> = text.encode_utf16().chain([0]).collect();
        let create = |class, label, style, id: u16| unsafe {
            CreateWindowExW(Default::default(), class, label, WS_CHILD | WS_TABSTOP | style,
                0, 0, 0, 0, Some(owner), Some(HMENU(id as usize as *mut _)), None, None)
        };
        let Ok(text) = create(w!("EDIT"), PCWSTR(text.as_ptr()),
            WS_BORDER | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                (ES_READONLY | ES_MULTILINE | ES_AUTOVSCROLL) as u32), TEXT) else { return };
        let Ok(close) = create(w!("BUTTON"), w!("비교 요약 닫기"), Default::default(), CLOSE) else {
            let _ = unsafe { DestroyWindow(text) };
            return;
        };
        let navigation = navigation.map(|(report, saved, targets)| {
            let targets = [(BODY, w!("현재 문단으로 이동")), (CELL, w!("현재 표 셀로 이동"))]
                .into_iter().zip(targets).filter_map(|((id, label), target)| {
                    let target = target?;
                    Some((create(w!("BUTTON"), label, Default::default(), id).ok()?, target))
                }).collect();
            Navigation { report, saved, targets }
        });
        let state = Visible { scope, text, close, navigation };
        if unsafe { SetTimer(Some(owner), SUMMARY_TIMER, 600, None) } == 0 {
            for child in state.controls() { let _ = unsafe { DestroyWindow(child) }; }
            return;
        }
        self.chat_pane.history_summary.0.replace(Some(state));
        self.layout_chat_pane(owner);
    }

    fn clear_history_summary(&self, owner: HWND) {
        let Some(state) = self.chat_pane.history_summary.0.borrow_mut().take() else { return };
        let _ = unsafe { KillTimer(Some(owner), SUMMARY_TIMER) };
        for child in state.controls() {
            if unsafe { GetFocus() } == child { let _ = unsafe { SetFocus(Some(owner)) }; }
            let _ = unsafe { DestroyWindow(child) };
        }
        self.layout_chat_pane(owner);
    }

    pub(super) fn check_history_summary(&self, owner: HWND, check_workspace: bool) {
        let stale = self.chat_pane.history_summary.0.try_borrow().is_ok_and(|state| {
            state.as_ref().is_some_and(|state| {
                let (Ok(tabs), Ok(view)) = (self.tabs.try_borrow(), self.preview.try_borrow()) else { return false };
                tabs.as_ref().map(|tabs| tabs.session.active()) != Some(state.scope.tab)
                    || !view.is_current_version(state.scope.current)
                    || check_workspace && !state.scope.workspace_is_current()
            })
        });
        if stale { self.clear_history_summary(owner); }
    }

    pub(super) fn history_summary_command(&self, owner: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        if parameter.0 == 0 || word.0 >> 16 != 0 || !matches!(word.0 as u16, BODY | CELL | CLOSE) { return false; }
        let source = HWND(parameter.0 as *mut _);
        let matches_control = self.chat_pane.history_summary.0.borrow().as_ref()
            .is_some_and(|state| state.controls().skip(1).any(|window| window == source));
        if !matches_control { return false; }
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(owner, false) { return true; }
        self.check_history_summary(owner, true);
        if word.0 == CLOSE as usize {
            self.clear_history_summary(owner);
            return true;
        }
        let rect = self.chat_pane.history_summary.0.borrow().as_ref().and_then(|state| {
            let nav = state.navigation.as_ref()?;
            let (_, selection) = nav.targets.iter().find(|(window, _)| *window == source)?;
            self.preview.borrow_mut().follow_comparison(&nav.report, &nav.saved, *selection)
        });
        if let Some(bounds) = rect {
            let _ = unsafe { SetFocus(Some(owner)) };
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.reveal_search_match(owner, bounds[0].page_index, bounds);
            invalidate(owner);
        } else if self.chat_pane.history_summary.present() {
            self.set_notice(owner, "현재본의 위치를 확인할 수 없어 이동하지 않았습니다.");
        }
        true
    }
}

fn plain(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().map(|ch| {
        if ch.is_control() || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            ' '
        } else { ch }
    })
}

fn excerpt(text: &str) -> String {
    let mut flattened = plain(text);
    let mut result: String = flattened.by_ref().take(64).collect();
    if flattened.next().is_some() { result.push('…'); }
    if result.trim().is_empty() { "(빈 내용)".into() } else { result }
}

fn paragraph(at: Paragraph) -> String {
    format!("{}구역 {}문단", at.section + 1, at.index + 1)
}

fn representative(
    report: &DocumentComparison, names: [&str; 2], current: bool,
) -> (String, [Option<ComparisonSelection>; 2]) {
    let before_kind = if current { "현재본" } else { "저장본" };
    let [before, after] = names.map(|name| plain(name).collect::<String>());
    let mut text = format!("버전 비교 요약\n기준 {before_kind} · {before}\n비교 저장본 · {after}\n");
    let mut targets = [None; 2];
    let mut body_changes = report.hunks().iter().enumerate().filter(|(_, hunk)| hunk.kind != ParagraphChangeKind::Equal);
    let body_change = if current {
        body_changes.clone().find(|(_, hunk)| !hunk.before.is_empty()).or_else(|| body_changes.next())
    } else {
        body_changes.next()
    };
    if let Some((hunk, change)) = body_change {
        let _ = writeln!(text, "\n대표 본문 변경");
        for (label, paragraphs, span) in [
            ("기준", report.before_paragraphs(), &change.before),
            ("비교", report.after_paragraphs(), &change.after),
        ] {
            if let Some(item) = paragraphs[span.clone()].first() {
                let _ = writeln!(text, "{label} {} · {}", paragraph(item.address), excerpt(&item.text));
            } else {
                let _ = writeln!(text, "{label} · 해당 문단 없음");
            }
        }
        if !change.before.is_empty() { targets[0] = Some(ComparisonSelection::Body { hunk, paragraph_offset: 0 }); }
    }
    if let Some(change) = report.paragraph_alignment_changes().first() {
        use crate::comparison_text::alignment_label;
        let _ = writeln!(text, "\n대표 문단 정렬 변경\n기준 {} · {}\n비교 {} · {}",
            paragraph(change.before_address), alignment_label(change.before_alignment),
            paragraph(change.after_address), alignment_label(change.after_alignment));
        if targets[0].is_none() {
            targets[0] = Some(ComparisonSelection::ParagraphAlignment { change: 0 });
        }
    }
    if let Some(change) = report.paragraph_weight_changes().first() {
        let weight = |value| if value == FontWeight::Bold { "굵게" } else { "보통" };
        let _ = writeln!(text, "\n대표 본문 굵기 변경\n기준 {} · {}\n비교 {} · {}",
            paragraph(change.before_address), weight(change.before_weight),
            paragraph(change.after_address), weight(change.after_weight));
        if targets[0].is_none() {
            targets[0] = Some(ComparisonSelection::ParagraphWeight { change: 0 });
        }
    }
    if let Some(FlatTableComparison::Matched { changes, .. }) = report.flat_table()
        && let Some(cell) = changes.first()
    {
        let mut location = format!("{} · {}행 {}열", paragraph(cell.address.table.anchor), cell.address.row + 1, cell.address.column + 1);
        if cell.span != (1, 1) {
            let _ = write!(location, " 시작 · 병합 {}행×{}열", cell.span.0, cell.span.1);
        }
        let _ = writeln!(text, "\n대표 표 셀 변경\n기준 {location} · {}\n비교 {location} · {}", excerpt(&cell.before), excerpt(&cell.after));
        targets[1] = Some(ComparisonSelection::FlatTableCell { change: 0 });
    }
    let decorations = [
        ("문단 배경", report.paragraph_background_changes().first()),
        ("문단 실선 테두리 색상", report.paragraph_border_changes().first()),
    ];
    for (label, change) in decorations {
        if let Some(change) = change {
            use crate::comparison_text::paragraph_color_label;
            let _ = writeln!(text, "\n대표 {label} 변경 · {}\n기준 {} · 비교 {}",
                paragraph(change.address), paragraph_color_label(change.before), paragraph_color_label(change.after));
        }
    }
    let spacing_after = report.paragraph_spacing_after_changes().first();
    if let Some(change) = spacing_after {
        use crate::comparison_text::paragraph_length_label;
        let _ = writeln!(text, "\n대표 문단 뒤 간격 변경\n기준 {} · {}\n비교 {} · {}",
            paragraph(change.before_address), paragraph_length_label(change.before),
            paragraph(change.after_address), paragraph_length_label(change.after));
        if targets[0].is_none() {
            targets[0] = Some(ComparisonSelection::ParagraphSpacingAfter { change: 0 });
        }
    }
    let paragraph_margins = report.paragraph_margin_changes().first();
    if let Some(change) = paragraph_margins {
        use crate::comparison_text::{paragraph_length_label, paragraph_margin_rows};
        let _ = writeln!(text, "\n대표 문단 여백·첫 줄 변경\n기준 {}\n비교 {}",
            paragraph(change.before_address), paragraph(change.after_address));
        for (label, old, new) in paragraph_margin_rows(change) {
            let _ = writeln!(text, "{label} · 기준 {} · 비교 {}", paragraph_length_label(old), paragraph_length_label(new));
        }
        if targets[0].is_none() {
            targets[0] = Some(ComparisonSelection::ParagraphMargins { change: 0 });
        }
    }
    let tabs = report.paragraph_tab_changes().first();
    if let Some(change) = tabs {
        use crate::comparison_text::paragraph_tabs_label;
        let _ = writeln!(text, "\n대표 문단 탭 변경 · {}\n기준 {}\n비교 {}",
            paragraph(change.address), paragraph_tabs_label(&change.before), paragraph_tabs_label(&change.after));
    }
    let mut has_table_format_change = false;
    if let Some(FlatTableComparison::SpanChanged(change)) = report.flat_table() {
        let (location, [old, new]) = crate::comparison_text::table_span_change_text(change);
        let _ = writeln!(text, "\n표 셀 병합 상태 변경 · {location}\n기준 {old}\n비교 {new}");
        has_table_format_change = true;
    }
    if let Some(FlatTableComparison::Matched {
        table, row_heights, column_widths, cell_alignments, cell_vertical_alignments,
        page_break, header_rows, repeat_header, default_padding, outer_margin, ..
    }) = report.flat_table() {
        for row in row_heights {
            let _ = writeln!(text, "\n표 행 높이 변경 · {} · {}행\n기준 {:.3} mm · 비교 {:.3} mm",
                paragraph(table.anchor), row.row + 1,
                f64::from(row.before.0) * 25.4 / 7200.0, f64::from(row.after.0) * 25.4 / 7200.0);
        }
        for column in column_widths {
            let _ = writeln!(text, "\n표 열 너비 변경 · {} · {}열\n기준 {:.3} mm · 비교 {:.3} mm",
                paragraph(table.anchor), column.column + 1,
                f64::from(column.before.0) * 25.4 / 7200.0, f64::from(column.after.0) * 25.4 / 7200.0);
        }
        for cell in cell_alignments {
            use crate::comparison_text::alignment_label;
            let _ = writeln!(text, "\n표 셀 문단 정렬 변경 · {} · {}행 {}열\n기준 {} · 비교 {}",
                paragraph(table.anchor), cell.address.row + 1, cell.address.column + 1,
                alignment_label(cell.before), alignment_label(cell.after));
        }
        for cell in cell_vertical_alignments {
            use crate::comparison_text::vertical_alignment_label;
            let _ = writeln!(text, "\n표 셀 세로 정렬 변경 · {} · {}행 {}열\n기준 {} · 비교 {}",
                paragraph(table.anchor), cell.address.row + 1, cell.address.column + 1,
                vertical_alignment_label(cell.before), vertical_alignment_label(cell.after));
        }
        if let Some((old, new)) = page_break {
            use crate::comparison_text::table_page_break_label;
            let _ = writeln!(text, "\n표 쪽 나눔 방식 변경 · {} · 개체 슬롯 {}\n기준 {} · 비교 {}",
                paragraph(table.anchor), table.control + 1, table_page_break_label(*old), table_page_break_label(*new));
        }
        for (label, old, new) in crate::comparison_text::table_heading_changes(*header_rows, *repeat_header) {
            let _ = writeln!(text, "\n{label} · {} · 개체 슬롯 {}\n기준 {old} · 비교 {new}",
                paragraph(table.anchor), table.control + 1);
        }
        for (label, change) in [
            ("표 기본 안 여백 변경", default_padding.map(|change| (change.before, change.after))),
            ("표 바깥 여백 변경", outer_margin.map(|change| (change.before, change.after))),
        ] {
            if let Some((before, after)) = change {
                let _ = writeln!(text, "\n{label} · {} · 개체 슬롯 {}", paragraph(table.anchor), table.control + 1);
                for (side, old, new) in crate::comparison_text::table_margin_rows(before, after) {
                    let _ = writeln!(text, "{side} · 기준 {old} · 비교 {new}");
                }
            }
        }
        has_table_format_change = !row_heights.is_empty() || !column_widths.is_empty()
            || !cell_alignments.is_empty() || !cell_vertical_alignments.is_empty() || page_break.is_some()
            || header_rows.is_some() || repeat_header.is_some() || default_padding.is_some() || outer_margin.is_some();
    }
    let margins = report.first_page_margin_changes();
    if !margins.is_empty() {
        use crate::comparison_text::{page_margin_label, page_margin_side_label};
        let _ = writeln!(text, "\n쪽 여백 변경 · 1구역 1쪽");
        for change in margins {
            let _ = writeln!(text, "{} · 기준 {} · 비교 {}", page_margin_side_label(change.side),
                page_margin_label(change.before), page_margin_label(change.after));
        }
    }
    let orientation = report.first_page_orientation_change();
    if let Some((old, new)) = orientation {
        use crate::comparison_text::page_orientation_label;
        let _ = writeln!(text, "\n용지 방향 변경 · 1구역 1쪽\n기준 {} · 비교 {}",
            page_orientation_label(old), page_orientation_label(new));
    }
    let paper_size = report.first_page_paper_size_change();
    if let Some(change) = paper_size {
        use crate::comparison_text::paper_size_label;
        let _ = writeln!(text, "\n용지 크기 변경 · 1구역 1쪽\n기준 {} · 비교 {}",
            paper_size_label(change.before), paper_size_label(change.after));
    }
    let columns = report.section_column_changes().first();
    if let Some(change) = columns {
        use crate::comparison_text::section_columns_label;
        let _ = writeln!(text, "\n대표 다단 변경 · {}구역\n기준 {}\n비교 {}",
            change.section + 1, section_columns_label(change.before), section_columns_label(change.after));
    }
    let borders = report.section_border_policy_changes();
    for change in borders {
        let _ = writeln!(text, "\n쪽 테두리 설정 변경 · {}구역", change.section + 1);
        for (field, old, new) in crate::comparison_text::section_border_policy_rows(change) {
            let _ = writeln!(text, "{field} · 기준 {old} · 비교 {new}");
        }
    }
    let stories = report.direct_story_text_changes();
    for change in stories {
        let label = crate::comparison_text::direct_story_label(change.owner.kind);
        let _ = writeln!(text, "\n{label} 문구 변경 · 1구역 1쪽\n기준 {}\n비교 {}", excerpt(&change.before), excerpt(&change.after));
    }
    let inline_png = report.inline_png_size_change();
    if let Some(change) = inline_png {
        use crate::comparison_text::{inline_png_size_location, inline_png_size_rows};
        let _ = writeln!(text, "\n인라인 PNG 크기 변경 · {}", inline_png_size_location(&change));
        for (axis, old, new) in inline_png_size_rows(&change) {
            let _ = writeln!(text, "{axis} · 기준 {} HWPUNIT · 비교 {} HWPUNIT", old.0, new.0);
        }
    }
    let stored_sums = report.stored_sum_changes();
    for change in stored_sums {
        use crate::comparison_text::{stored_sum_location, stored_sum_rows};
        let _ = writeln!(text, "\n표 저장 합계 변경 · {}", stored_sum_location(change));
        for (field, old, new) in stored_sum_rows(change) {
            let _ = writeln!(text, "{field} · 기준 {old} · 비교 {new}");
        }
    }
    if !has_table_format_change && margins.is_empty() && orientation.is_none() && paper_size.is_none()
        && columns.is_none() && borders.is_empty() && stories.is_empty() && inline_png.is_none()
        && stored_sums.is_empty()
        && spacing_after.is_none() && paragraph_margins.is_none() && tabs.is_none()
        && decorations.iter().all(|(_, change)| change.is_none()) && targets == [None; 2]
        && report.hunks().iter().all(|hunk| hunk.kind == ParagraphChangeKind::Equal)
    {
        let _ = writeln!(text, "\n표시할 변경이 없습니다.");
    }
    if stored_sums.is_empty()
        && matches!(report.flat_table(), Some(FlatTableComparison::Unavailable | FlatTableComparison::TextBudgetExceeded(_)))
    {
        let _ = writeln!(text, "평면 표 비교 범위 밖의 셀은 요약에서 생략됩니다.");
    }
    (text.replace('\n', "\r\n"), targets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::ParagraphAlignment;
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, PageLength, ReplaceCellText, TextPosition, open,
        document_compare::{ComparedColumnWidth, compare_documents_with_flat_table}};

    #[test]
    fn saved_direct_story_text_appears_in_comparison_and_history_without_a_body_jump() {
        use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, ReplaceHeaderFooterText, ReplaceText, TextRange,
            document_compare::DirectStoryTextChange};

        let original = "공통🙂 문구";
        let changed = "수정🙂 문구";
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let source = seed.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "공통🙂 문구본문 이웃",
        }).unwrap();
        let separated = seed.split_paragraph(source, TextPosition { paragraph: body, byte: original.len() }).unwrap();
        let header = seed.create_header_footer(separated.version, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
        let footer = seed.create_header_footer(header.version, 0, HeaderFooterKind::Footer, HeaderFooterPages::All).unwrap();
        let header_value = seed.replace_header_footer_text(ReplaceHeaderFooterText {
            version: footer.version, address: header.address, bytes: 0..0, replacement: original,
        }).unwrap();
        let ready = seed.replace_header_footer_text(ReplaceHeaderFooterText {
            version: header_value, address: footer.address, bytes: 0..0, replacement: original,
        }).unwrap();
        let base = seed.encode_document(ready, DocumentFormat::Hwpx).unwrap();

        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let temp = tempfile::tempdir().unwrap();
            let mut editor = open();
            let base_model = seed.open_document(&base).unwrap();
            let write = |editor: &Jueony, version, label| {
                let bytes = editor.encode_document(version, format).unwrap();
                let path = temp.path().join(format!("{label}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                (path, bytes)
            };
            let (baseline_path, baseline_bytes) = write(&seed, base_model, "baseline");
            let before = editor.open_file(baseline_path.clone()).unwrap();
            for (kind, sibling, label) in [
                (HeaderFooterKind::Header, HeaderFooterKind::Footer, "머리말"),
                (HeaderFooterKind::Footer, HeaderFooterKind::Header, "꼬리말"),
            ] {
                let model = seed.open_document(&base).unwrap();
                let source_owner = seed.direct_page_header_footer(model, 0, kind).unwrap().unwrap();
                let new = seed.replace_single_line_header_footer_text(ReplaceHeaderFooterText {
                    version: model, address: source_owner, bytes: 0..original.len(), replacement: changed,
                }).unwrap();
                let (path, changed_bytes) = write(&seed, new, label);
                let after = editor.open_file(path.clone()).unwrap();
                let unchanged = editor.direct_page_header_footer(after, 0, sibling).unwrap().unwrap();
                assert_eq!(editor.header_footer_text(after, unchanged), Ok(original));
                assert_eq!(editor.paragraph(after, body), Ok(original));
                let owner = editor.direct_page_header_footer(after, 0, kind).unwrap().unwrap();
                assert_eq!(editor.direct_page_header_footer(before, 0, kind).unwrap(), Some(owner));
                for (left, right, old, new) in [(before, after, original, changed), (after, before, changed, original)] {
                    let report = compare_documents_with_flat_table(&editor, left, &editor, right).unwrap();
                    assert_eq!(report.direct_story_text_changes(), &[DirectStoryTextChange {
                        owner, before: old.into(), after: new.into(),
                    }]);
                    let (before_column, after_column) = crate::comparison_text::comparison_text(&report);
                    assert!(before_column.contains(&format!("{label} · {old}\n")));
                    assert!(after_column.contains(&format!("{label} · {new}\n")));
                    assert!(crate::comparison_text::comparison_targets(&report).is_empty());
                    let (summary, targets) = representative(&report, ["현재본", "저장본"], true);
                    assert!(summary.contains(&format!("{label} 문구 변경 · 1구역 1쪽\r\n기준 {old}\r\n비교 {new}")));
                    assert!(!summary.contains("표시할 변경이 없습니다"));
                    assert_eq!(targets, [None; 2]);
                }
                let body_changed = seed.replace_text(ReplaceText {
                    version: new, range: TextRange { paragraph: separated.caret.paragraph, bytes: 0..0 }, replacement: "새 ",
                }).unwrap();
                let excluded = editor.open_document(&seed.encode_document(body_changed, format).unwrap()).unwrap();
                assert!(compare_documents_with_flat_table(&editor, before, &editor, excluded).unwrap().direct_story_text_changes().is_empty());
                assert_eq!(std::fs::read(path).unwrap(), changed_bytes);
            }
            let inherited = seed.open_document(include_bytes!("../tests/fixtures/inherited-story.hwpx")).unwrap();
            let inherited_owner = seed.page_header_footer(inherited, 1, HeaderFooterKind::Header).unwrap().unwrap();
            assert!(seed.direct_page_header_footer(inherited, 1, HeaderFooterKind::Header).unwrap().is_none());
            let original_inherited = seed.header_footer_text(inherited, inherited_owner).unwrap().len();
            let first = editor.open_document(&seed.encode_document(inherited, format).unwrap()).unwrap();
            let new = seed.replace_single_line_header_footer_text(ReplaceHeaderFooterText {
                version: inherited, address: inherited_owner, bytes: 0..original_inherited, replacement: changed,
            }).unwrap();
            let second = editor.open_document(&seed.encode_document(new, format).unwrap()).unwrap();
            assert!(compare_documents_with_flat_table(&editor, first, &editor, second).unwrap().direct_story_text_changes().is_empty());
            assert_eq!(std::fs::read(baseline_path).unwrap(), baseline_bytes);
            assert_saved_inline_png_size_comparison(temp.path(), format, ext);
        }
    }

    fn assert_saved_inline_png_size_comparison(directory: &std::path::Path, format: DocumentFormat, ext: &str) {
        use jueony_editor_native::{ReplaceText, TextRange, document_compare::InlinePngSizeChange};

        let mut editor = open();
        let anchor = Paragraph { section: 0, index: 0 };
        let anchor_text = "그림 문단";
        let original_size = (PageLength(3000), PageLength(2200));
        let resized_width = (PageLength(3800), original_size.1);
        let resized_height = (resized_width.0, PageLength(2600));
        let insert_picture = |editor: &mut Jueony, color: [u8; 3], size: (PageLength, PageLength)| {
            let mut png = Vec::new();
            let mut encoder = png::Encoder::new(&mut png, 1, 1);
            encoder.set_color(png::ColorType::Rgb);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&color).unwrap();
            writer.finish().unwrap();
            let blank = editor.create_document().unwrap();
            let seed = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: "그림 문단이웃 문단",
            }).unwrap();
            let at = TextPosition { paragraph: anchor, byte: anchor_text.len() };
            let split = editor.split_paragraph(seed, at).unwrap();
            editor.insert_inline_png(split.version, at, size.0, size.1, &png).unwrap()
        };
        let seed = insert_picture(&mut editor, [8, 64, 255], original_size);
        let write = |editor: &Jueony, version, label| {
            let bytes = editor.encode_document(version, format).unwrap();
            let path = directory.join(format!("inline-png-{label}.{ext}"));
            std::fs::write(&path, &bytes).unwrap();
            (path, bytes)
        };
        let (source, original) = write(&editor, seed, "before");
        let before = editor.open_file(source.clone()).unwrap();
        let owner = editor.page_layout(before, 0..1).unwrap().pages[0].pictures[0].owner.unwrap();
        assert_eq!(owner.anchor, anchor);
        assert_eq!(editor.paragraph(before, anchor), Ok(anchor_text));
        let asset = editor.inline_png_for_cut(before, owner)
            .unwrap_or_else(|error| panic!("{ext}: baseline private inline PNG is not readable: {error:?}"));
        let draft = editor.open_document(&original).unwrap();
        let width = editor.resize_inline_png(draft, owner, resized_width).unwrap();
        let (width_path, width_bytes) = write(&editor, width, "width");
        let height = editor.resize_inline_png(width, owner, resized_height).unwrap();
        let (height_path, height_bytes) = write(&editor, height, "height");
        let wide_saved = editor.open_file(width_path.clone()).unwrap();
        let tall_saved = editor.open_file(height_path.clone()).unwrap();
        for (left, right, old, new, axis, omitted, old_value, new_value) in [
            (before, wide_saved, original_size, resized_width, "너비", "높이", 3000, 3800),
            (wide_saved, tall_saved, resized_width, resized_height, "높이", "너비", 2200, 2600),
            (tall_saved, wide_saved, resized_height, resized_width, "높이", "너비", 2600, 2200),
        ] {
            assert_eq!(editor.inline_png_size(right, owner), Ok(new), "{ext}: reopened size");
            assert_eq!(editor.inline_png_for_cut(right, owner).unwrap(), asset, "{ext}: same saved asset");
            let report = compare_documents_with_flat_table(&editor, left, &editor, right).unwrap();
            assert_eq!(report.inline_png_size_change(), Some(InlinePngSizeChange { owner, before: old, after: new }),
                "{ext}: compare actual {axis} of one matched inline PNG");
            let location = format!("1구역 1문단 개체 슬롯 {}", owner.control + 1);
            let (left, right) = crate::comparison_text::comparison_text(&report);
            assert!(left.contains(&format!("인라인 PNG 크기 변경\n{location} · {axis} · {old_value} HWPUNIT")), "{ext}: {left}");
            assert!(right.contains(&format!("인라인 PNG 크기 변경\n{location} · {axis} · {new_value} HWPUNIT")), "{ext}: {right}");
            assert!(!left.contains(omitted) && !right.contains(omitted));
            let (summary, targets) = representative(&report, ["기준 저장본", "대조 저장본"], true);
            assert!(summary.contains(&format!("인라인 PNG 크기 변경 · {location}\r\n{axis} · 기준 {old_value} HWPUNIT · 비교 {new_value} HWPUNIT")),
                "{ext}: {summary}");
            assert!(!summary.contains(omitted) && !summary.contains("표시할 변경이 없습니다"));
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
        }
        let changed_asset = insert_picture(&mut editor, [200, 24, 99], resized_width);
        let changed_asset_bytes = editor.encode_document(changed_asset, format).unwrap();
        let changed_asset = editor.open_document(&changed_asset_bytes).unwrap();
        assert_ne!(editor.inline_png_for_cut(changed_asset, owner).unwrap(), asset);
        assert!(compare_documents_with_flat_table(&editor, before, &editor, changed_asset).unwrap().inline_png_size_change().is_none());
        let same = editor.open_document(&original).unwrap();
        assert!(compare_documents_with_flat_table(&editor, before, &editor, same).unwrap().inline_png_size_change().is_none());
        for (path, bytes) in [(source, original), (width_path, width_bytes), (height_path, height_bytes)] {
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    }

    #[test]
    fn saved_section_columns_are_shared_by_comparison_and_named_history() {
        use jueony_editor_native::{ReplaceText, TextRange, document_compare::SectionColumnsChange};

        let (single, double, wider) = ((1, PageLength(0)), (2, PageLength(1200)), (2, PageLength(1440)));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let first = Paragraph { section: 0, index: 0 };
            let first_text = "첫 구역 본문";
            let second_text = "둘째 구역 본문";
            let first_version = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: &format!("{first_text}{second_text}"),
            }).unwrap();
            let split = seed.insert_section_break(first_version, TextPosition { paragraph: first, byte: first_text.len() }).unwrap();
            let second = split.caret.paragraph;
            assert_eq!(second, Paragraph { section: 1, index: 0 });
            let base_version = split.version;
            let base = seed.encode_document(base_version, format).unwrap();
            let two_version = seed.set_section_columns(base_version, second.section, double.0, double.1).unwrap();
            let two = seed.encode_document(two_version, format).unwrap();
            let wide_version = seed.set_section_columns(two_version, second.section, wider.0, wider.1).unwrap();
            let wide = seed.encode_document(wide_version, format).unwrap();
            let ambiguous_version = seed.replace_text(ReplaceText {
                version: wide_version, range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "본문 변경 ",
            }).unwrap();
            let ambiguous = seed.encode_document(ambiguous_version, format).unwrap();

            let mut editor = open();
            let before = editor.open_document(&base).unwrap();
            let after = editor.open_document(&two).unwrap();
            let wide_gap = editor.open_document(&wide).unwrap();
            let changed_text = editor.open_document(&ambiguous).unwrap();
            assert_eq!(editor.section_columns(before, second.section), Ok(single));
            assert_eq!(editor.section_columns(after, second.section), Ok(double));
            assert_eq!(editor.section_columns(wide_gap, second.section), Ok(wider));
            for (left, right, old, new, old_label, new_label) in [
                (before, after, single, double, "1단", "동일 너비 2단 · 단 간격 4.233 mm"),
                (after, before, double, single, "동일 너비 2단 · 단 간격 4.233 mm", "1단"),
                (after, wide_gap, double, wider, "동일 너비 2단 · 단 간격 4.233 mm", "동일 너비 2단 · 단 간격 5.080 mm"),
            ] {
                let report = compare_documents_with_flat_table(&editor, left, &editor, right).unwrap();
                assert_eq!(report.section_column_changes(), &[SectionColumnsChange { section: 1, before: old, after: new }]);
                assert!(report.hunks().iter().all(|hunk| hunk.kind == ParagraphChangeKind::Equal));
                let (before_text, after_text) = crate::comparison_text::comparison_text(&report);
                assert!(before_text.contains(&format!("다단 변경\n2구역 · {old_label}\n")));
                assert!(after_text.contains(&format!("다단 변경\n2구역 · {new_label}\n")));
                let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
                assert!(summary.contains(&format!("대표 다단 변경 · 2구역\r\n기준 {old_label}\r\n비교 {new_label}\r\n")));
                assert!(!summary.contains("표시할 변경이 없습니다"));
                assert_eq!(targets, [None; 2]);
            }
            let copy = editor.open_document(&base).unwrap();
            assert!(compare_documents_with_flat_table(&editor, before, &editor, copy).unwrap().section_column_changes().is_empty());
            let changed = compare_documents_with_flat_table(&editor, before, &editor, changed_text).unwrap();
            assert!(changed.section_column_changes().is_empty());
            assert!(changed.hunks().iter().any(|hunk| hunk.kind != ParagraphChangeKind::Equal));
            assert_saved_section_border_comparison(format, &base, second, second_text);
        }
    }

    fn assert_saved_section_border_comparison(format: DocumentFormat, before_bytes: &[u8], anchor: Paragraph, anchor_text: &str) {
        use jueony_editor_native::{DocumentSourceLocation, PageBorderPages, ReplaceText, SectionPageBorderPolicy, TextRange,
            document_compare::SectionBorderPolicyChange};

        let mut editor = open();
        let before = editor.open_document(before_bytes).unwrap();
        let section = anchor.section;
        let old = editor.section_page_border_policy(before, section).expect("baseline saved border policy");
        assert_eq!(old.pages, PageBorderPages::All);
        assert!(!old.odd.header && !old.even.footer);
        let mut new = SectionPageBorderPolicy { pages: PageBorderPages::FirstOnly, ..old };
        new.odd.header = true;
        new.even.footer = true;
        let changed = editor.set_section_page_border_policy(before, section, new)
            .unwrap_or_else(|error| panic!("{format:?}: cannot change the plain section border policy: {error:?}"));
        let changed_bytes = editor.encode_document(changed, format).unwrap();
        let after = editor.open_document(&changed_bytes).unwrap();
        let baseline = editor.open_document(before_bytes).unwrap();
        assert_eq!(editor.section_page_border_policy(after, section), Ok(new), "{format:?}: reopened border policy");
        assert_eq!(editor.section_page_border_policy(after, 0), editor.section_page_border_policy(baseline, 0));
        for version in [baseline, after] {
            assert_eq!(editor.source_text(version, DocumentSourceLocation::Body(anchor)), Ok(anchor_text),
                "{format:?}: section owner is readable at {anchor:?}");
        }

        for (left, right, from, to, old_label, new_label, old_inclusion, new_inclusion) in [
            (baseline, after, old, new, "모든 쪽", "첫 쪽만", "제외", "포함"),
            (after, baseline, new, old, "첫 쪽만", "모든 쪽", "포함", "제외"),
        ] {
            let report = compare_documents_with_flat_table(&editor, left, &editor, right).unwrap();
            assert_eq!(report.before_paragraphs(), report.after_paragraphs(), "{format:?}: saved body anchors diverged");
            assert_eq!(report.before_paragraphs().iter().filter(|paragraph| paragraph.text == anchor_text).count(), 1,
                "{format:?}: section owner text is ambiguous");
            assert_eq!(report.section_border_policy_changes(), &[SectionBorderPolicyChange { section, before: from, after: to }],
                "{format:?}: owner and both reopened policies are readable");
            assert!(report.hunks().iter().all(|hunk| hunk.kind == ParagraphChangeKind::Equal));
            let (left_text, right_text) = crate::comparison_text::comparison_text(&report);
            for (field, old_label, new_label) in [
                ("표시 범위", old_label, new_label),
                ("홀수 쪽 머리말", old_inclusion, new_inclusion),
                ("짝수 쪽 꼬리말", old_inclusion, new_inclusion),
            ] {
                assert!(left_text.contains(&format!("2구역 · {field} · {old_label}")), "{format:?}: {left_text}");
                assert!(right_text.contains(&format!("2구역 · {field} · {new_label}")), "{format:?}: {right_text}");
            }
            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains("쪽 테두리 설정 변경 · 2구역"));
            assert!(summary.contains(&format!("표시 범위 · 기준 {old_label} · 비교 {new_label}")));
            assert!(summary.contains(&format!("홀수 쪽 머리말 · 기준 {old_inclusion} · 비교 {new_inclusion}")));
            assert!(summary.contains(&format!("짝수 쪽 꼬리말 · 기준 {old_inclusion} · 비교 {new_inclusion}")));
            assert!(!summary.contains("양쪽 머리말") && !summary.contains("홀수 쪽 꼬리말"));
            assert!(!summary.contains("표시할 변경이 없습니다"));
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
        }

        let same = editor.open_document(before_bytes).unwrap();
        assert!(compare_documents_with_flat_table(&editor, baseline, &editor, same).unwrap().section_border_policy_changes().is_empty());
        let text_changed = editor.replace_text(ReplaceText {
            version: after, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: "다른 본문 ",
        }).unwrap();
        let text_bytes = editor.encode_document(text_changed, format).unwrap();
        let different = editor.open_document(&text_bytes).unwrap();
        let report = compare_documents_with_flat_table(&editor, baseline, &editor, different).unwrap();
        assert!(report.section_border_policy_changes().is_empty());
        assert!(report.hunks().iter().any(|hunk| hunk.kind != ParagraphChangeKind::Equal));
    }

    #[test]
    fn saved_first_page_orientation_is_shared_by_comparison_and_named_history() {
        use jueony_editor_native::{PageOrientation::{Landscape, Portrait}, ReplaceText, TextRange};

        let scratch = tempfile::tempdir().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let version = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "같은 본문",
            }).unwrap();
            let mut setup = seed.section_page_setup(version, 0).unwrap();
            setup.orientation = Portrait;
            let portrait = seed.set_section_page_setup(version, 0, setup).unwrap();
            let original = seed.encode_document(portrait, format).unwrap();
            setup.orientation = Landscape;
            let landscape = seed.set_section_page_setup(portrait, 0, setup).unwrap();
            let revised = seed.encode_document(landscape, format).unwrap();
            let left_path = scratch.path().join(format!("portrait.{ext}"));
            let right_path = scratch.path().join(format!("landscape.{ext}"));
            std::fs::write(&left_path, &original).unwrap();
            std::fs::write(&right_path, &revised).unwrap();
            let (mut before, mut after) = (open(), open());
            let left = before.open_file(left_path.clone()).unwrap();
            let right = after.open_file(right_path.clone()).unwrap();
            for (first, first_version, second, second_version, old, new, old_label, new_label) in [
                (&before, left, &after, right, Portrait, Landscape, "세로", "가로"),
                (&after, right, &before, left, Landscape, Portrait, "가로", "세로"),
            ] {
                let report = compare_documents_with_flat_table(first, first_version, second, second_version).unwrap();
                assert_eq!(report.first_page_orientation_change(), Some((old, new)));
                assert!(report.first_page_margin_changes().is_empty());
                let (left_text, right_text) = crate::comparison_text::comparison_text(&report);
                assert!(left_text.contains(&format!("1구역 1쪽 · 용지 방향 변경\n{old_label}")));
                assert!(right_text.contains(&format!("1구역 1쪽 · 용지 방향 변경\n{new_label}")));
                let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
                assert!(summary.contains("결재 제출본") && summary.contains(&format!("기준 {old_label} · 비교 {new_label}")));
                assert!(!summary.contains("표시할 변경이 없습니다"));
                assert_eq!(targets, [None; 2]);
                assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            }
            assert_eq!(std::fs::read(left_path).unwrap(), original);
            assert_eq!(std::fs::read(right_path).unwrap(), revised);
            assert!(before.undo(left).is_err());
            assert!(after.undo(right).is_err());
        }
    }

    #[test]
    fn saved_first_page_paper_size_is_shared_by_comparison_and_named_history() {
        use jueony_editor_native::{ReplaceText, TextRange,
            document_compare::{PageMarginChange, PageMarginSide, PaperSizeChange}};

        let scratch = tempfile::tempdir().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let version = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "같은 본문",
            }).unwrap();
            let mut original = seed.section_page_setup(version, 0).unwrap();
            original.paper_width = PageLength(59_528);
            original.paper_height = PageLength(84_186);
            original.margins.top = PageLength(5_400);
            let version = seed.set_section_page_setup(version, 0, original).unwrap();
            let saved = seed.encode_document(version, format).unwrap();
            let letter = jueony_editor_native::SectionPageSetup {
                paper_width: PageLength(61_200), paper_height: PageLength(79_200), ..original
            };
            let changed = seed.set_section_page_setup(version, 0, letter).unwrap();
            let revised = seed.encode_document(changed, format).unwrap();
            let mut mixed = letter;
            mixed.margins.top = PageLength(6_120);
            let changed = seed.set_section_page_setup(changed, 0, mixed).unwrap();
            let mixed_bytes = seed.encode_document(changed, format).unwrap();
            let mut unsupported = mixed;
            unsupported.margins.left = PageLength(unsupported.margins.left.0 + 720);
            let changed = seed.set_section_page_setup(changed, 0, unsupported).unwrap();
            let mut ambiguous = open();
            let ambiguous_version = ambiguous.open_document(&seed.encode_document(changed, format).unwrap()).unwrap();

            let left_path = scratch.path().join(format!("submitted.{ext}"));
            let right_path = scratch.path().join(format!("current.{ext}"));
            let mixed_path = scratch.path().join(format!("size-and-top.{ext}"));
            std::fs::write(&left_path, &saved).unwrap();
            std::fs::write(&right_path, &revised).unwrap();
            std::fs::write(&mixed_path, &mixed_bytes).unwrap();
            let (mut before, mut after) = (open(), open());
            let left = before.open_file(left_path.clone()).unwrap();
            let right = after.open_file(right_path.clone()).unwrap();
            let mut combined = open();
            let mixed_version = combined.open_file(mixed_path.clone()).unwrap();
            assert_eq!(before.section_page_setup(left, 0), Ok(original));
            assert_eq!(after.section_page_setup(right, 0), Ok(letter));
            assert_eq!(combined.section_page_setup(mixed_version, 0), Ok(mixed));
            for (first, version_a, setup_a, second, version_b, setup_b) in [
                (&before, left, original, &after, right, letter),
                (&after, right, letter, &before, left, original),
                (&before, left, original, &combined, mixed_version, mixed),
                (&combined, mixed_version, mixed, &before, left, original),
            ] {
                let expected = PaperSizeChange {
                    before: (setup_a.paper_width, setup_a.paper_height),
                    after: (setup_b.paper_width, setup_b.paper_height),
                };
                let report = compare_documents_with_flat_table(first, version_a, second, version_b).unwrap();
                assert_eq!(report.first_page_paper_size_change(), Some(expected));
                let top_a = setup_a.margins.top;
                let top_b = setup_b.margins.top;
                let expected_margin = (top_a != top_b).then_some(PageMarginChange {
                    side: PageMarginSide::Top, before: top_a, after: top_b,
                });
                assert_eq!(report.first_page_margin_changes(), expected_margin.as_slice());
                assert!(report.first_page_orientation_change().is_none());
                let (old, new) = if setup_a.paper_width == letter.paper_width {
                    ("215.900 mm × 279.400 mm", "210.002 mm × 296.989 mm")
                } else {
                    ("210.002 mm × 296.989 mm", "215.900 mm × 279.400 mm")
                };
                let (old_text, new_text) = crate::comparison_text::comparison_text(&report);
                assert!(old_text.contains(&format!("용지 크기 변경\n{old}")));
                assert!(new_text.contains(&format!("용지 크기 변경\n{new}")));
                let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
                assert!(summary.contains("결재 제출본") && summary.contains(&format!("기준 {old} · 비교 {new}")));
                if expected_margin.is_some() {
                    let (old_top, new_top) = if top_a == PageLength(5_400) {
                        ("19.050 mm", "21.590 mm")
                    } else {
                        ("21.590 mm", "19.050 mm")
                    };
                    assert!(old_text.contains(&format!("위 여백 · {old_top}")));
                    assert!(new_text.contains(&format!("위 여백 · {new_top}")));
                    assert!(summary.contains(&format!("위 여백 · 기준 {old_top} · 비교 {new_top}")));
                } else {
                    assert!(!summary.contains("위 여백"));
                }
                assert!(!summary.contains("표시할 변경이 없습니다"));
                assert_eq!(targets, [None; 2]);
                assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            }
            let report = compare_documents_with_flat_table(&before, left, &ambiguous, ambiguous_version).unwrap();
            assert!(report.first_page_paper_size_change().is_none());
            assert!(report.first_page_margin_changes().is_empty());
            assert!(report.first_page_orientation_change().is_none());
            assert_eq!(std::fs::read(left_path).unwrap(), saved);
            assert_eq!(std::fs::read(right_path).unwrap(), revised);
            assert_eq!(std::fs::read(mixed_path).unwrap(), mixed_bytes);
            assert!(before.undo(left).is_err());
            assert!(after.undo(right).is_err());
            assert!(combined.undo(mixed_version).is_err());
        }
    }

    #[test]
    fn saved_first_page_reports_each_changed_margin_without_a_text_jump() {
        use jueony_editor_native::{PageOrientation, ReplaceText, TextRange,
            document_compare::{PageMarginChange, PageMarginSide}};

        let paragraph = Paragraph { section: 0, index: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let body = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "같은 본문",
            }).unwrap();
            let mut setup = seed.section_page_setup(body, 0).unwrap();
            setup.margins.top = PageLength(5400);
            setup.margins.left = PageLength(7200);
            let before = seed.set_section_page_setup(body, 0, setup).unwrap();
            let original = seed.encode_document(before, format).unwrap();
            setup.margins.top = PageLength(6000);
            setup.margins.left = PageLength(8000);
            let after = seed.set_section_page_setup(before, 0, setup).unwrap();
            let revised = seed.encode_document(after, format).unwrap();
            setup.orientation = match setup.orientation {
                PageOrientation::Portrait => PageOrientation::Landscape,
                PageOrientation::Landscape => PageOrientation::Portrait,
            };
            let mixed = seed.set_section_page_setup(after, 0, setup).unwrap();
            let mixed = seed.encode_document(mixed, format).unwrap();
            let mut editor = open();
            let left = editor.open_document(&original).unwrap();
            let right = editor.open_document(&revised).unwrap();
            let other = editor.open_document(&mixed).unwrap();
            let report = compare_documents_with_flat_table(&editor, left, &editor, right).unwrap();
            assert_eq!(report.first_page_margin_changes(), &[
                PageMarginChange { side: PageMarginSide::Top, before: PageLength(5400), after: PageLength(6000) },
                PageMarginChange { side: PageMarginSide::Left, before: PageLength(7200), after: PageLength(8000) },
            ]);
            let (before_text, after_text) = crate::comparison_text::comparison_text(&report);
            assert!(before_text.contains("위 여백 · 19.050 mm") && before_text.contains("왼쪽 여백 · 25.400 mm"));
            assert!(after_text.contains("위 여백 · 21.167 mm") && after_text.contains("왼쪽 여백 · 28.222 mm"));
            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains("위 여백 · 기준 19.050 mm · 비교 21.167 mm"));
            assert!(summary.contains("왼쪽 여백 · 기준 25.400 mm · 비교 28.222 mm"));
            assert!(!summary.contains("아래 여백") && !summary.contains("오른쪽 여백"));
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            let ambiguous = compare_documents_with_flat_table(&editor, left, &editor, other).unwrap();
            assert!(ambiguous.first_page_margin_changes().is_empty());
            assert!(ambiguous.first_page_orientation_change().is_none());
        }
    }

    #[test]
    fn saved_first_page_top_margin_has_no_text_jump_in_both_formats() {
        use jueony_editor_native::{ReplaceText, TextRange, document_compare::{PageMarginChange, PageMarginSide}};

        let scratch = tempfile::tempdir().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let body = "같은 본문";
            let version = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: body,
            }).unwrap();
            let mut paper = seed.section_page_setup(version, 0).unwrap();
            paper.margins.top = PageLength(5400);
            let baseline = seed.set_section_page_setup(version, 0, paper).unwrap();
            let before_path = scratch.path().join(format!("before.{ext}"));
            let before_bytes = seed.encode_document(baseline, format).unwrap();
            std::fs::write(&before_path, &before_bytes).unwrap();

            paper.margins.top = PageLength(6000);
            let changed = seed.set_section_page_setup(baseline, 0, paper).unwrap();
            let after_path = scratch.path().join(format!("after.{ext}"));
            let after_bytes = seed.encode_document(changed, format).unwrap();
            std::fs::write(&after_path, &after_bytes).unwrap();
            let different = seed.replace_text(ReplaceText {
                version: changed, range: TextRange { paragraph, bytes: 0..body.len() }, replacement: "다른 본문",
            }).unwrap();
            let different_bytes = seed.encode_document(different, format).unwrap();

            let (mut before, mut after) = (open(), open());
            let left = before.open_file(before_path.clone()).unwrap();
            let right = after.open_file(after_path.clone()).unwrap();
            let report = compare_documents_with_flat_table(&before, left, &after, right).unwrap();
            assert_eq!(report.first_page_margin_changes(), &[PageMarginChange {
                side: PageMarginSide::Top, before: PageLength(5400), after: PageLength(6000),
            }]);
            let (left_text, right_text) = crate::comparison_text::comparison_text(&report);
            assert!(left_text.contains("1구역 1쪽 · 쪽 여백 변경\n위 여백 · 19.050 mm"));
            assert!(right_text.contains("1구역 1쪽 · 쪽 여백 변경\n위 여백 · 21.167 mm"));
            let (summary, targets) = representative(&report, ["결재 제출본", "비교 저장본"], false);
            assert!(summary.contains("결재 제출본") && summary.contains("기준 19.050 mm · 비교 21.167 mm"));
            assert!(!summary.contains("표시할 변경이 없습니다"));
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());

            let other = after.open_document(&different_bytes).unwrap();
            let report = compare_documents_with_flat_table(&before, left, &after, other).unwrap();
            assert!(report.first_page_margin_changes().is_empty());
            assert_eq!(crate::comparison_text::comparison_targets(&report).len(), 1);
            assert_eq!(std::fs::read(before_path).unwrap(), before_bytes);
            assert_eq!(std::fs::read(after_path).unwrap(), after_bytes);
            assert!(before.undo(left).is_err());
            assert!(after.undo(right).is_err());
        }
    }

    #[test]
    fn saved_table_default_padding_is_shared_by_comparison_and_named_history() {
        use crate::comparison_text::{comparison_targets, comparison_text, page_margin_label};
        use jueony_editor_native::document_compare::{TableDefaultPaddingChange, TableOuterMarginChange};

        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let anchor = Paragraph { section: 0, index: 0 };
        let at = TextPosition { paragraph: anchor, byte: 0 };
        let blank = seed.create_document().unwrap();
        let body = seed.paste_body(blank, at, at, "\nFollowing").unwrap().version;
        let created = seed.insert_table_with_width(body, at, 2, 2, PageLength(24000)).unwrap();
        let table = created.table;
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let (width, _) = seed.table_cell_size(created.version, cell).unwrap();
        let baseline = seed.set_table_cell_size(created.version, cell, (width, PageLength(11000))).unwrap();
        let baseline = seed.replace_cell_text(ReplaceCellText {
            version: baseline, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "상속 표의 원문",
        }).unwrap().version;
        let mm = |units: i16| page_margin_label(PageLength(u32::try_from(units).unwrap()));
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(baseline, format).unwrap();
            let mut editor = open();
            let source = editor.open_document(&original).unwrap();
            let old = editor.table_default_padding(source, table).unwrap();
            let [left, right, top, bottom] = old;
            let new = [left + 720, right, top + 360, bottom];
            let changed = editor.set_table_default_padding(source, table, new).unwrap();
            let revised = editor.encode_document(changed, format).unwrap();
            let outer_baseline = editor.open_document(&revised).unwrap();
            let outer_before = editor.table_outer_margin(outer_baseline, table).unwrap();
            let [left, right, top, bottom] = outer_before;
            let outer_after = [left, right + 360, top, bottom + 720];
            let changed_outer = editor.set_table_outer_margin(outer_baseline, table, outer_after).unwrap();
            let revised_outer = editor.encode_document(changed_outer, format).unwrap();
            let changed_text = editor.replace_cell_text(ReplaceCellText {
                version: changed_outer, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "바뀐 ",
            }).unwrap().version;
            let changed_cell_bytes = editor.encode_document(changed_text, format).unwrap();
            let before_path = scratch.path().join(format!("before.{ext}"));
            let after_path = scratch.path().join(format!("after.{ext}"));
            let outer_path = scratch.path().join(format!("outer.{ext}"));
            std::fs::write(&before_path, &original).unwrap();
            std::fs::write(&after_path, &revised).unwrap();
            std::fs::write(&outer_path, &revised_outer).unwrap();
            let before = editor.open_file(before_path.clone()).unwrap();
            let after = editor.open_file(after_path.clone()).unwrap();
            let outer = editor.open_file(outer_path.clone()).unwrap();
            assert_eq!(editor.table_default_padding(after, table), Ok(new));
            assert_eq!(editor.table_default_padding(outer, table), Ok(new));
            assert_eq!(editor.table_outer_margin(before, table), Ok(outer_before));
            assert_eq!(editor.table_outer_margin(outer, table), Ok(outer_after));

            for (first, second, old, new) in [(before, after, old, new), (after, before, new, old)] {
                let report = compare_documents_with_flat_table(&editor, first, &editor, second).unwrap();
                assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched {
                    table: owner, changes, default_padding: Some(change), outer_margin: None, ..
                }) if *owner == table && changes.is_empty() && *change == (TableDefaultPaddingChange { before: old, after: new })));
                let (left_text, right_text) = comparison_text(&report);
                let (summary, targets) = representative(&report, ["결재 제출본", "대조 저장본"], false);
                for direction in [&left_text, &right_text, &summary] {
                    assert!(direction.contains("표 기본 안 여백 변경"));
                    assert!(!direction.contains("표 바깥 여백 변경"));
                    assert!(!direction.contains("오른쪽 ·") && !direction.contains("아래 ·"));
                }
                for (index, side) in [(0, "왼쪽"), (2, "위")] {
                    assert!(left_text.contains(&format!("{side} · {}", mm(old[index]))));
                    assert!(right_text.contains(&format!("{side} · {}", mm(new[index]))));
                    assert!(summary.contains(&format!("{side} · 기준 {} · 비교 {}", mm(old[index]), mm(new[index]))));
                }
                assert!(!summary.contains("표시할 변경이 없습니다."));
                assert!(comparison_targets(&report).is_empty());
                assert_eq!(targets, [None; 2]);
            }

            for (first, second, old, new) in [(after, outer, outer_before, outer_after), (outer, after, outer_after, outer_before)] {
                let report = compare_documents_with_flat_table(&editor, first, &editor, second).unwrap();
                assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched {
                    table: owner, changes, default_padding: None, outer_margin: Some(change), ..
                }) if *owner == table && changes.is_empty() && *change == (TableOuterMarginChange { before: old, after: new })));
                let (left_text, right_text) = comparison_text(&report);
                let (summary, targets) = representative(&report, ["결재 제출본", "대조 저장본"], false);
                assert!(summary.contains(&format!("표 바깥 여백 변경 · 1구역 1문단 · 개체 슬롯 {}", table.control + 1)));
                for direction in [&left_text, &right_text, &summary] {
                    assert!(direction.contains("표 바깥 여백 변경"));
                    assert!(!direction.contains("표 기본 안 여백 변경"));
                    assert!(!direction.contains("왼쪽 ·") && !direction.contains("위 ·"));
                }
                for (index, side) in [(1, "오른쪽"), (3, "아래")] {
                    assert!(left_text.contains(&format!("{side} · {}", mm(old[index]))));
                    assert!(right_text.contains(&format!("{side} · {}", mm(new[index]))));
                    assert!(summary.contains(&format!("{side} · 기준 {} · 비교 {}", mm(old[index]), mm(new[index]))));
                }
                assert!(!summary.contains("표시할 변경이 없습니다."));
                assert!(comparison_targets(&report).is_empty());
                assert_eq!(targets, [None; 2]);
            }

            let combined = compare_documents_with_flat_table(&editor, before, &editor, outer).unwrap();
            assert!(matches!(combined.flat_table(), Some(FlatTableComparison::Matched {
                default_padding: Some(padding), outer_margin: Some(margin), ..
            }) if *padding == (TableDefaultPaddingChange { before: old, after: new })
                && *margin == (TableOuterMarginChange { before: outer_before, after: outer_after })));

            let equal = editor.open_document(&original).unwrap();
            let different_cell = editor.open_document(&changed_cell_bytes).unwrap();
            let blank = editor.create_document().unwrap();
            let different_grid = editor.insert_table_with_width(blank, at, 1, 2, PageLength(24000)).unwrap().version;
            for second in [equal, different_cell, different_grid] {
                let report = compare_documents_with_flat_table(&editor, before, &editor, second).unwrap();
                assert!(!matches!(report.flat_table(), Some(FlatTableComparison::Matched { default_padding: Some(_), .. }
                    | FlatTableComparison::Matched { outer_margin: Some(_), .. })));
                let (summary, _) = representative(&report, ["결재 제출본", "대조 저장본"], false);
                assert!(!summary.contains("표 기본 안 여백 변경") && !summary.contains("표 바깥 여백 변경"));
            }
            assert_eq!(std::fs::read(before_path).unwrap(), original);
            assert_eq!(std::fs::read(after_path).unwrap(), revised);
            assert_eq!(std::fs::read(outer_path).unwrap(), revised_outer);
            assert!(editor.undo(before).is_err() && editor.undo(after).is_err() && editor.undo(outer).is_err());
        }
    }

    #[test]
    fn saved_table_page_break_is_shared_by_comparison_and_named_history() {
        use jueony_editor_native::{TablePageBreak::{None as NoBreak, Row}, TablePagination};

        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let inserted = seed.insert_table_with_width(blank, TextPosition { paragraph, byte: 0 },
                2, 2, PageLength(24000)).unwrap();
            let table = inserted.table;
            // A new table splits at a page edge with 제목 줄 반복 like Hangul's (12-13); start from neither.
            let baseline = seed.set_table_pagination(inserted.version, table,
                TablePagination { page_break: NoBreak, header_rows: 0, repeat_header: false }).unwrap();
            let original = seed.encode_document(baseline, format).unwrap();
            let revised = seed.set_table_page_break(baseline, table, Row).unwrap();
            let revised_bytes = seed.encode_document(revised, format).unwrap();
            let headings = TablePagination { page_break: Row, header_rows: 1, repeat_header: false };
            let heading_version = seed.set_table_pagination(revised, table, headings).unwrap();
            let heading_bytes = seed.encode_document(heading_version, format).unwrap();
            let repeated = seed.set_table_pagination(heading_version, table,
                TablePagination { repeat_header: true, ..headings }).unwrap();
            let repeated_bytes = seed.encode_document(repeated, format).unwrap();
            let changed_cell = seed.replace_cell_text(ReplaceCellText {
                version: repeated, range: CellTextRange {
                    paragraph: CellParagraph { table, row: 1, column: 1, paragraph: 0 }, bytes: 0..0,
                }, replacement: "다른 셀 문구",
            }).unwrap().version;
            let changed_bytes = seed.encode_document(changed_cell, format).unwrap();
            let paths = ["before", "after", "headings", "repeated", "different"].map(|folder| {
                let directory = scratch.path().join(folder);
                std::fs::create_dir_all(&directory).unwrap();
                directory.join(format!("budget.{ext}"))
            });
            let saved_bytes = [&original, &revised_bytes, &heading_bytes, &repeated_bytes, &changed_bytes];
            for (path, bytes) in paths.iter().zip(saved_bytes) {
                std::fs::write(path, bytes).unwrap();
            }
            let [mut before, mut after, mut heading_file, mut repeat_file, mut different] =
                std::array::from_fn(|_| open());
            let left = before.open_file(paths[0].clone()).unwrap();
            let right = after.open_file(paths[1].clone()).unwrap();
            let heading_saved = heading_file.open_file(paths[2].clone()).unwrap();
            let repeat_saved = repeat_file.open_file(paths[3].clone()).unwrap();
            let other = different.open_file(paths[4].clone()).unwrap();
            for (first, first_version, second, second_version, old, new, old_label, new_label) in [
                (&before, left, &after, right, NoBreak, Row, "나누지 않음", "행 단위"),
                (&after, right, &before, left, Row, NoBreak, "행 단위", "나누지 않음"),
            ] {
                let report = compare_documents_with_flat_table(first, first_version, second, second_version).unwrap();
                assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched {
                    table: owner, changes, page_break: Some((from, to)), header_rows: None, repeat_header: None, ..
                }) if *owner == table && changes.is_empty() && (*from, *to) == (old, new)));
                let (left_text, right_text) = crate::comparison_text::comparison_text(&report);
                assert!(left_text.contains(&format!("표 쪽 나눔 방식 변경\n{old_label}")));
                assert!(right_text.contains(&format!("표 쪽 나눔 방식 변경\n{new_label}")));
                let (summary, targets) = representative(&report, ["결재 제출본", "대조 저장본"], false);
                assert!(summary.contains("결재 제출본") && summary.contains(&format!("기준 {old_label} · 비교 {new_label}")));
                assert_eq!(targets, [None; 2]);
                assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            }
            for (first, second, rows, repeat, label, old, new) in [
                ((&after, right), (&heading_file, heading_saved), Some((0, 1)), None, "표 제목 행 수 변경", "0행", "1행"),
                ((&heading_file, heading_saved), (&repeat_file, repeat_saved), None, Some((false, true)), "표 제목 반복 변경", "끄기", "켜기"),
            ] {
                for (first, second, reversed, old, new) in [
                    (first, second, false, old, new), (second, first, true, new, old),
                ] {
                    let report = compare_documents_with_flat_table(first.0, first.1, second.0, second.1).unwrap();
                    let expected_rows = if reversed { rows.map(|(a, b)| (b, a)) } else { rows };
                    let expected_repeat = if reversed { repeat.map(|(a, b)| (b, a)) } else { repeat };
                    assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched {
                        table: owner, changes, page_break: None, header_rows, repeat_header, ..
                    }) if *owner == table && changes.is_empty() && *header_rows == expected_rows && *repeat_header == expected_repeat));
                    let (left_text, right_text) = crate::comparison_text::comparison_text(&report);
                    assert!(left_text.contains(&format!("{label}\n{old}")));
                    assert!(right_text.contains(&format!("{label}\n{new}")));
                    let (summary, targets) = representative(&report, ["결재 제출본", "대조 저장본"], false);
                    assert!(summary.contains(&format!("{label} · 1구역 1문단 · 개체 슬롯 {}\r\n기준 {old} · 비교 {new}", table.control + 1)),
                        "{ext}: {summary:?}");
                    assert!(!summary.contains("표시할 변경이 없습니다."));
                    assert_eq!(targets, [None; 2]);
                    assert!(crate::comparison_text::comparison_targets(&report).is_empty());
                }
            }
            let report = compare_documents_with_flat_table(&before, left, &different, other).unwrap();
            assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched {
                page_break: None, header_rows: None, repeat_header: None, changes, ..
            }) if changes.len() == 1));
            let (summary, _) = representative(&report, ["결재 제출본", "다른 표"], false);
            assert!(["표 쪽 나눔 방식 변경", "표 제목 행 수 변경", "표 제목 반복 변경"].into_iter().all(|label| !summary.contains(label)));
            for (path, bytes) in paths.iter().zip(saved_bytes) {
                assert_eq!(&std::fs::read(path).unwrap(), bytes);
            }
            assert!(before.undo(left).is_err());
            assert!(after.undo(right).is_err());
            assert!(heading_file.undo(heading_saved).is_err());
            assert!(repeat_file.undo(repeat_saved).is_err());
            assert_saved_table_span_comparison(scratch.path(), &original, table, format, ext);
        }
        assert_saved_sum_comparison(scratch.path());
    }

    fn assert_saved_sum_comparison(directory: &std::path::Path) {
        use jueony_editor_native::{TableFormulaFill, TablePrecision, document_compare::StoredSumChange};

        let mut editor = open();
        let anchor = Paragraph { section: 0, index: 0 };
        let source = directory.join("sum-source.hwp");
        let target = directory.join("sum-refreshed.hwp");
        let original_hwp = include_bytes!("../tests/fixtures/n009-verified-sum-copy.hwp");
        std::fs::write(&source, original_hwp).unwrap();
        let hwp = editor.open_file(source.clone()).unwrap();
        let table = editor.tables(hwp, anchor).unwrap()[0];
        let field = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        let approved = editor.preview_bound_hwp_sum_copy(hwp, field).unwrap();
        editor.save_bound_hwp_sum_copy(hwp, approved, target.clone()).unwrap();
        let hwp_updated = editor.open_file(target.clone()).unwrap();
        let cache_change = |field| StoredSumChange { address: field, expression: None, cached_value: Some(("3".into(), "9".into())) };
        assert_saved_sum_delta(&editor, hwp, hwp_updated, cache_change(field));
        assert_saved_sum_delta(&editor, hwp_updated, hwp, StoredSumChange {
            cached_value: Some(("9".into(), "3".into())), ..cache_change(field)
        });
        assert_eq!(std::fs::read(source).unwrap(), original_hwp);
        assert!(editor.undo(hwp).is_err() && editor.undo(hwp_updated).is_err());

        let blank = editor.create_document().unwrap();
        let inserted = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 }, 2, 3, PageLength(24000)).unwrap();
        let field = CellParagraph { table: inserted.table, ..field };
        let input = CellParagraph { column: 0, ..field };
        let neighbor = CellParagraph { row: 1, column: 2, ..field };
        let replace = |editor: &mut Jueony, version, paragraph, bytes, replacement| {
            editor.replace_cell_text(ReplaceCellText { version, range: CellTextRange { paragraph, bytes }, replacement }).unwrap().version
        };
        let fill = |editor: &mut Jueony, version, template| {
            editor.fill_table_formulas(version, TableFormulaFill {
                first: field, through: (field.row, field.column), template, precision: TablePrecision::Integer, group_thousands: false,
            }).unwrap()
        };
        let first_input = replace(&mut editor, inserted.version, input, 0..0, "3");
        let inputs = replace(&mut editor, first_input, CellParagraph { row: 1, ..input }, 0..0, "0");
        let base = replace(&mut editor, inputs, neighbor, 0..0, "유지 셀");
        let base = editor.encode_document(base, DocumentFormat::Hwpx).unwrap();
        let read_saved = |editor: &mut Jueony, version, label| {
            let bytes = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
            let path = directory.join(format!("sum-{label}.hwpx"));
            std::fs::write(&path, &bytes).unwrap();
            editor.open_file(path).unwrap()
        };
        let first = editor.open_document(&base).unwrap();
        let range = fill(&mut editor, first, "=SUM(A1:A2)");
        let second = editor.open_document(&base).unwrap();
        let one = fill(&mut editor, second, "=SUM(A1)");
        let range_saved = read_saved(&mut editor, range, "range");
        let one_saved = read_saved(&mut editor, one, "one");
        assert_eq!(editor.stored_formula_parts(range_saved, field), Some(("=SUM(A1:A2)", "%.0f", "3")));
        assert_eq!(editor.stored_formula_parts(one_saved, field), Some(("=SUM(A1)", "%.0f", "3")));
        assert_saved_sum_delta(&editor, range_saved, one_saved, StoredSumChange {
            address: field, expression: Some(("=SUM(A1:A2)".into(), "=SUM(A1)".into())), cached_value: None,
        });
        let stale = replace(&mut editor, range, input, 0..1, "9");
        let stale = read_saved(&mut editor, stale, "stale");
        let stale_copy = editor.encode_document(stale, DocumentFormat::Hwpx).unwrap();
        let draft_path = directory.join("sum-refresh-draft.hwpx");
        std::fs::write(&draft_path, &stale_copy).unwrap();
        let draft = editor.open_file(draft_path).unwrap();
        let approval = editor.preview_stored_sum_refresh(draft, field).unwrap();
        let refreshed = editor.apply_stored_sum_refresh(draft, approval).unwrap();
        let refreshed_saved = read_saved(&mut editor, refreshed, "refreshed");
        assert_saved_sum_delta(&editor, stale, refreshed_saved, cache_change(field));
        let diff = replace(&mut editor, refreshed, neighbor, 0..0, "다른 ");
        let different = read_saved(&mut editor, diff, "unrelated");
        let report = compare_documents_with_flat_table(&editor, stale, &editor, different).unwrap();
        assert!(report.stored_sum_changes().is_empty(), "a different neighboring cell cannot identify the same stored sum");
    }

    fn assert_saved_sum_delta(
        editor: &Jueony, before: DocumentVersion, after: DocumentVersion, expected: jueony_editor_native::document_compare::StoredSumChange,
    ) {
        let report = compare_documents_with_flat_table(editor, before, editor, after).unwrap();
        assert_eq!(report.stored_sum_changes(), std::slice::from_ref(&expected), "same-address saved SUM");
        assert!(crate::comparison_text::comparison_targets(&report).is_empty());
        let (left, right) = crate::comparison_text::comparison_text(&report);
        let (summary, targets) = representative(&report, ["기준본", "대조본"], false);
        let address = expected.address;
        let table = address.table;
        let location = format!("{}구역 {}문단 개체 슬롯 {} · {}행 {}열", table.anchor.section + 1, table.anchor.index + 1,
            table.control + 1, address.row + 1, address.column + 1);
        assert!(summary.contains(&format!("표 저장 합계 변경 · {location}")), "{summary}");
        assert_eq!(targets, [None; 2]);
        for (label, values) in [("저장 수식", &expected.expression), ("저장 계산값", &expected.cached_value)] {
            if let Some((old, new)) = values {
                assert!(left.contains(&format!("{location} · {label} · {old}")), "{left}");
                assert!(right.contains(&format!("{location} · {label} · {new}")), "{right}");
                assert!(summary.contains(&format!("{label} · 기준 {old} · 비교 {new}")), "{summary}");
            } else {
                assert!(!left.contains(label) && !right.contains(label) && !summary.contains(label));
            }
        }
        assert!([left, right, summary].iter().all(|text| !text.contains("??") && !text.contains("표시할 변경이 없습니다")));
    }

    fn assert_saved_table_span_comparison(
        directory: &std::path::Path, original: &[u8], table: jueony_editor_native::TableAddress,
        format: DocumentFormat, ext: &str,
    ) {
        use jueony_editor_native::{TableSpanEdit, document_compare::{ComparedTableSpan, ComparisonSide}};

        let mut editor = open();
        let primary = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let right = CellParagraph { column: 1, ..primary };
        let neighbor = CellParagraph { row: 1, ..primary };
        let prepend = |editor: &mut jueony_editor_native::Jueony, version, cell, replacement| {
            editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement,
            }).unwrap().version
        };
        for (case, merged_side) in [("merge", ComparisonSide::After), ("split", ComparisonSide::Before)] {
            let draft = editor.open_document(original).unwrap();
            let draft = prepend(&mut editor, draft, primary, "기준 셀");
            let mut flat = prepend(&mut editor, draft, neighbor, "유지 셀");
            if merged_side == ComparisonSide::After {
                flat = prepend(&mut editor, flat, right, "다음 셀");
            }
            let flat_bytes = editor.encode_document(flat, format).unwrap();
            let merged = editor.edit_table_span(flat, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) })
                .unwrap_or_else(|error| panic!("{ext}/{case}: merge fixture failed: {error:?}"));
            let merged_bytes = editor.encode_document(merged, format).unwrap();
            let (bytes, values) = if merged_side == ComparisonSide::After {
                ([flat_bytes, merged_bytes], ["개별 셀 2개", "병합 셀 1개 · 1행×2열"])
            } else {
                let saved_merge = editor.open_document(&merged_bytes).unwrap();
                let split = editor.edit_table_span(saved_merge, table, TableSpanEdit::Split { cell: (0, 0) })
                    .unwrap_or_else(|error| panic!("{ext}/{case}: split fixture failed: {error:?}"));
                ([merged_bytes, editor.encode_document(split, format).unwrap()], ["병합 셀 1개 · 1행×2열", "개별 셀 2개"])
            };
            let paths = ["before", "after"].map(|side| directory.join(format!("span-{case}-{side}.{ext}")));
            for (path, bytes) in paths.iter().zip(&bytes) {
                std::fs::write(path, bytes).unwrap();
            }
            let old = editor.open_file(paths[0].clone()).unwrap();
            let new = editor.open_file(paths[1].clone()).unwrap();
            let report = compare_documents_with_flat_table(&editor, old, &editor, new).unwrap();
            let expected = ComparedTableSpan { table, start: (0, 0), span: (1, 2), merged_side };
            assert!(matches!(report.flat_table(), Some(FlatTableComparison::SpanChanged(change)) if *change == expected),
                "{ext}/{case}: expected exact saved cell span {expected:?}");
            let (left, right_panel) = crate::comparison_text::comparison_text(&report);
            let location = format!("1구역 1문단 개체 슬롯 {} · 1행 1열부터 1행 2열까지", table.control + 1);
            assert!(left.contains(&format!("표 셀 병합 상태 변경\n{location}\n{}", values[0])), "{ext}/{case}: {left}");
            assert!(right_panel.contains(&format!("표 셀 병합 상태 변경\n{location}\n{}", values[1])), "{ext}/{case}: {right_panel}");
            let (summary, targets) = representative(&report, ["기준 저장본", "대조 저장본"], false);
            assert!(summary.contains(&format!("표 셀 병합 상태 변경 · {location}\r\n기준 {}\r\n비교 {}", values[0], values[1])),
                "{ext}/{case}: {summary}");
            assert!(!summary.contains("표시할 변경이 없습니다."));
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            assert_eq!(targets, [None; 2]);
            for (path, bytes) in paths.iter().zip(&bytes) {
                assert_eq!(&std::fs::read(path).unwrap(), bytes);
            }
            assert!(editor.undo(old).is_err() && editor.undo(new).is_err());

            if merged_side == ComparisonSide::After {
                let different = editor.open_document(&bytes[0]).unwrap();
                let different = prepend(&mut editor, different, neighbor, "다른 글 ");
                let different_bytes = editor.encode_document(different, format).unwrap();
                let different = editor.open_document(&different_bytes).unwrap();
                let ambiguous = compare_documents_with_flat_table(&editor, different, &editor, new).unwrap();
                assert!(matches!(ambiguous.flat_table(), Some(FlatTableComparison::Unavailable)), "{ext}: neighbor text changed");
            }
        }
    }

    fn encode_history_fixture(
        lines: &[&str], bold: Option<usize>, alignment: Option<(usize, ParagraphAlignment)>, format: DocumentFormat,
    ) -> Vec<u8> {
        use jueony_editor_native::{CharacterFormat, FormatBodyText, ReplaceText, TextRange};

        let mut editor = open();
        let mut version = editor.create_document().unwrap();
        for (index, &text) in lines.iter().enumerate() {
            let paragraph = Paragraph { section: 0, index };
            if index > 0 {
                version = editor.split_paragraph(version, TextPosition {
                    paragraph: Paragraph { section: 0, index: index - 1 },
                    byte: lines[index - 1].len(),
                }).unwrap().version;
            }
            version = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
        }
        if let Some(index) = bold {
            version = editor.set_body_character_format(FormatBodyText {
                version,
                range: TextRange { paragraph: Paragraph { section: 0, index }, bytes: 0..lines[index].len() },
                format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
            }).unwrap();
        }
        if let Some((index, alignment)) = alignment {
            version = editor.set_paragraph_alignment(version, Paragraph { section: 0, index }, alignment).unwrap();
        }
        editor.encode_document(version, format).unwrap()
    }

    #[test]
    fn current_history_summary_can_jump_past_a_saved_only_paragraph() {
        use jueony_editor_native::{DocumentSourceLocation, document_compare::ComparisonSide};

        let target = Paragraph { section: 0, index: 1 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let current_bytes = encode_history_fixture(&["공통 문단", "현재 예산"], None, None, format);
            let saved_bytes = encode_history_fixture(&["저장본 전용 문단", "공통 문단", "제출 예산"], None, None, format);
            let (mut current, mut saved) = (open(), open());
            let left = current.open_document(&current_bytes).unwrap();
            let right = saved.open_document(&saved_bytes).unwrap();
            let report = compare_documents_with_flat_table(&current, left, &saved, right).unwrap();

            let (saved_only, _) = representative(&report, ["기준 저장본", "결재 제출본"], false);
            assert!(saved_only.contains("저장본 전용 문단"));
            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains("기준 1구역 2문단 · 현재 예산"));
            assert!(summary.contains("비교 1구역 3문단 · 제출 예산"));
            let selection = targets[0].expect("later current paragraph is a valid destination");
            let destination = report.resolve_destination(&current, &saved, ComparisonSide::Before, selection)
                .unwrap().unwrap();
            assert_eq!(destination.location, DocumentSourceLocation::Body(target));
            assert_eq!(targets[1], None);
            assert_eq!(current.paragraph(left, target).unwrap(), "현재 예산");
            assert!(current.undo(left).is_err());
        }
    }

    #[test]
    fn history_summary_reports_verified_weight_alongside_text_change() {
        use jueony_editor_native::{
            DocumentSourceLocation, document_compare::{ComparisonSide, ParagraphAlignmentChange, ParagraphWeightChange},
        };
        let weight_paragraph = Paragraph { section: 0, index: 0 };
        let text_paragraph = Paragraph { section: 0, index: 1 };
        let aligned_paragraph = Paragraph { section: 0, index: 2 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let current_bytes = encode_history_fixture(&["같은 문단🙂", "현재 예산", "정렬 대조"], None,
                Some((2, ParagraphAlignment::Left)), format);
            let saved_bytes = encode_history_fixture(&["같은 문단🙂", "제출 예산", "정렬 대조"], Some(0),
                Some((2, ParagraphAlignment::Center)), format);
            let (mut current, mut saved) = (open(), open());
            let left = current.open_document(&current_bytes).unwrap();
            let right = saved.open_document(&saved_bytes).unwrap();
            let report = compare_documents_with_flat_table(&current, left, &saved, right).unwrap();
            assert_eq!(report.paragraph_weight_changes(), &[ParagraphWeightChange {
                before_address: weight_paragraph, after_address: weight_paragraph,
                before_weight: FontWeight::Regular, after_weight: FontWeight::Bold,
            }], "{format:?}: reopened documents must prove an exact weight event");
            assert_eq!(report.paragraph_alignment_changes(), &[ParagraphAlignmentChange {
                before_address: aligned_paragraph, after_address: aligned_paragraph,
                before_alignment: ParagraphAlignment::Left, after_alignment: ParagraphAlignment::Center,
            }], "{format:?}: reopened documents must prove an exact alignment event");
            let (details_before, details_after) = crate::comparison_text::comparison_text(&report);
            assert!(details_before.contains("1구역 1문단 · 보통"), "{format:?}: before detail");
            assert!(details_after.contains("1구역 1문단 · 굵게"), "{format:?}: after detail");
            assert!(details_before.contains("1구역 3문단 · 왼쪽 정렬"), "{format:?}: before alignment");
            assert!(details_after.contains("1구역 3문단 · 가운데 정렬"), "{format:?}: after alignment");

            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains("대표 본문 굵기 변경\r\n기준 1구역 1문단 · 보통\r\n비교 1구역 1문단 · 굵게"));
            assert!(summary.contains("대표 문단 정렬 변경\r\n기준 1구역 3문단 · 왼쪽\r\n비교 1구역 3문단 · 가운데"));
            assert!(summary.contains("기준 1구역 2문단 · 현재 예산"));
            let target = targets[0].expect("retain the existing representative text destination");
            let destination = report.resolve_destination(&current, &saved, ComparisonSide::Before, target)
                .unwrap().unwrap();
            assert_eq!(destination.location, DocumentSourceLocation::Body(text_paragraph));
            assert!(current.undo(left).is_err());
            assert!(saved.undo(right).is_err());
        }
    }

    #[test]
    fn paragraph_spacing_after_comparison_text_and_summary_follow_undo_redo() {
        use jueony_editor_native::document_compare::{ParagraphMarginChange, ParagraphMargins, ParagraphSpacingAfterChange};

        let target = Paragraph { section: 0, index: 1 };
        let old_margins = ParagraphMargins { left: 0, right: 0, first_line_indent: 0 };
        let new_margins = ParagraphMargins { left: 200, right: 400, first_line_indent: -100 };
        let lines = ["앞 이웃 문단", "간격 검사 문단", "뒤 이웃 문단"];
        let body_and_screen_text = |editor: &jueony_editor_native::Jueony, version| {
            let body = (0..lines.len()).map(|index| {
                editor.paragraph(version, Paragraph { section: 0, index }).unwrap().to_owned()
            }).collect::<Vec<_>>();
            let page = editor.page_layout(version, 0..1).unwrap();
            let screen = page.pages[0].text.iter().map(|run| run.text.as_str()).collect::<String>();
            (body, screen)
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let fixture = encode_history_fixture(&lines, None, None, format);
            let (mut current, mut saved) = (open(), open());
            let fixture_version = current.open_document(&fixture).unwrap();
            let mut geometry = current.paragraph_geometry(fixture_version, target).unwrap();
            geometry.spacing_after = 0;
            geometry.margin_left = old_margins.left;
            geometry.margin_right = old_margins.right;
            geometry.indent = old_margins.first_line_indent;
            let baseline = current.set_paragraph_geometry(fixture_version, target, geometry).unwrap();
            let bytes = current.encode_document(baseline, format).unwrap();
            let base = current.open_document(&bytes).unwrap();
            let baseline_bytes = bytes;
            let original_text = body_and_screen_text(&current, base);
            assert_eq!(original_text.0.iter().map(String::as_str).collect::<Vec<_>>(), lines);
            assert!(lines.iter().all(|line| original_text.1.contains(*line)));

            let mut geometry = current.paragraph_geometry(base, target).unwrap();
            geometry.spacing_after = 1200;
            geometry.margin_left = new_margins.left;
            geometry.margin_right = new_margins.right;
            geometry.indent = new_margins.first_line_indent;
            let edited = current.set_paragraph_geometry(base, target, geometry).unwrap();
            let bytes = current.encode_document(edited, format).unwrap();
            let saved_edit = saved.open_document(&bytes).unwrap();
            assert_eq!(body_and_screen_text(&current, edited), original_text);
            assert_eq!(body_and_screen_text(&saved, saved_edit), original_text);
            let undone = current.undo(edited).unwrap();
            assert_eq!(body_and_screen_text(&current, undone), original_text);
            for index in [0, 2] {
                let neighbor = Paragraph { section: 0, index };
                assert_eq!(current.paragraph_geometry(undone, neighbor).unwrap(),
                    saved.paragraph_geometry(saved_edit, neighbor).unwrap());
            }

            let report = compare_documents_with_flat_table(&current, undone, &saved, saved_edit).unwrap();
            assert_eq!(report.paragraph_spacing_after_changes(), &[ParagraphSpacingAfterChange {
                before_address: target, after_address: target, before: 0, after: 1200,
            }], "{format:?}");
            assert_eq!(report.paragraph_margin_changes(), &[ParagraphMarginChange {
                before_address: target, after_address: target, before: old_margins, after: new_margins,
            }], "{format:?}");
            let (before, after) = crate::comparison_text::comparison_text(&report);
            assert!(before.contains("1구역 2문단 · 0pt"));
            assert!(after.contains("1구역 2문단 · 6pt"));
            assert!(before.contains("1구역 2문단\n왼쪽 여백 · 0pt\n오른쪽 여백 · 0pt\n첫 줄 들여쓰기 · 0pt"));
            assert!(after.contains("1구역 2문단\n왼쪽 여백 · 1pt\n오른쪽 여백 · 2pt\n첫 줄 들여쓰기 · -0.5pt"));
            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert_eq!(targets[0], Some(ComparisonSelection::ParagraphSpacingAfter { change: 0 }));
            assert!(summary.contains("대표 문단 뒤 간격 변경\r\n기준 1구역 2문단 · 0pt\r\n비교 1구역 2문단 · 6pt"));
            assert!(summary.contains(concat!(
                "대표 문단 여백·첫 줄 변경\r\n기준 1구역 2문단\r\n비교 1구역 2문단\r\n",
                "왼쪽 여백 · 기준 0pt · 비교 1pt\r\n오른쪽 여백 · 기준 0pt · 비교 2pt\r\n첫 줄 들여쓰기 · 기준 0pt · 비교 -0.5pt",
            )));
            assert!(!summary.contains("표시할 변경이 없습니다."));

            let redone = current.redo(undone).unwrap();
            assert_eq!(body_and_screen_text(&current, redone), original_text);
            let equal = compare_documents_with_flat_table(&current, redone, &saved, saved_edit).unwrap();
            assert!(equal.paragraph_spacing_after_changes().is_empty());
            assert!(equal.paragraph_margin_changes().is_empty());
            let (summary, _) = representative(&equal, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains("표시할 변경이 없습니다."));

            let saved_base = saved.open_document(&baseline_bytes).unwrap();
            let reversed = compare_documents_with_flat_table(&current, redone, &saved, saved_base).unwrap();
            assert_eq!(reversed.paragraph_spacing_after_changes(), &[ParagraphSpacingAfterChange {
                before_address: target, after_address: target, before: 1200, after: 0,
            }], "{format:?}");
            assert_eq!(reversed.paragraph_margin_changes(), &[ParagraphMarginChange {
                before_address: target, after_address: target, before: new_margins, after: old_margins,
            }], "{format:?}");
            let (before, after) = crate::comparison_text::comparison_text(&reversed);
            assert!(before.contains("1구역 2문단 · 6pt"));
            assert!(after.contains("1구역 2문단 · 0pt"));
            let (summary, _) = representative(&reversed, ["현재 문서", "기준 저장본"], true);
            assert!(summary.contains("대표 문단 뒤 간격 변경\r\n기준 1구역 2문단 · 6pt\r\n비교 1구역 2문단 · 0pt"));
        }
    }

    #[test]
    fn paragraph_spacing_after_skips_ambiguous_text_and_reports_moved_unique_text() {
        use jueony_editor_native::{DocumentSourceLocation, document_compare::{
            ComparisonSide, ParagraphMarginChange, ParagraphMargins, ParagraphSpacingAfterChange,
        }};

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let fixture = |lines: &[&str], spacing: &[(usize, i32)]| {
                let mut editor = open();
                let bytes = encode_history_fixture(lines, None, None, format);
                let mut version = editor.open_document(&bytes).unwrap();
                for &(index, value) in spacing {
                    let address = Paragraph { section: 0, index };
                    let mut geometry = editor.paragraph_geometry(version, address).unwrap();
                    geometry.spacing_after = value;
                    geometry.margin_left = value;
                    geometry.margin_right = 0;
                    geometry.indent = 0;
                    version = editor.set_paragraph_geometry(version, address, geometry).unwrap();
                }
                (editor, version)
            };
            let (before, base) = fixture(&["앞 이웃", "A", "B", "뒤 이웃"], &[(1, 1200), (2, 0)]);
            let (mut after, inserted) = fixture(&["앞 이웃", "A", "A", "B", "뒤 이웃"], &[(1, 0), (2, 1200), (3, 0)]);
            for (left, l, right, r, kind) in [
                (&before, base, &after, inserted, ParagraphChangeKind::Insert),
                (&after, inserted, &before, base, ParagraphChangeKind::Delete),
            ] {
                let report = compare_documents_with_flat_table(left, l, right, r).unwrap();
                assert!(report.paragraph_spacing_after_changes().is_empty(), "{format:?}");
                assert!(report.paragraph_margin_changes().is_empty(), "{format:?}");
                assert!(!crate::comparison_text::comparison_targets(&report).iter().any(|(selection, _)|
                    matches!(selection, ComparisonSelection::ParagraphSpacingAfter { .. } | ComparisonSelection::ParagraphMargins { .. })));
                assert_eq!(report.hunks().iter().filter(|hunk| hunk.kind != ParagraphChangeKind::Equal)
                    .map(|hunk| hunk.kind).collect::<Vec<_>>(), [kind]);
                let (left, right) = crate::comparison_text::comparison_text(&report);
                let (label, text) = if kind == ParagraphChangeKind::Insert { ("추가", right) } else { ("삭제", left) };
                assert!(text.contains(label) && text.contains('A'));
                assert!(!text.contains("문단 뒤 간격 변경"));
            }

            let original = Paragraph { section: 0, index: 2 };
            let moved = Paragraph { section: 0, index: 3 };
            let mut geometry = after.paragraph_geometry(inserted, moved).unwrap();
            geometry.spacing_after = 1200;
            geometry.margin_left = 1200;
            let changed = after.set_paragraph_geometry(inserted, moved, geometry).unwrap();
            let report = compare_documents_with_flat_table(&before, base, &after, changed).unwrap();
            assert_eq!(report.paragraph_spacing_after_changes(), &[ParagraphSpacingAfterChange {
                before_address: original, after_address: moved, before: 0, after: 1200,
            }], "{format:?}");
            assert_eq!(report.paragraph_margin_changes(), &[ParagraphMarginChange {
                before_address: original, after_address: moved,
                before: ParagraphMargins { left: 0, right: 0, first_line_indent: 0 },
                after: ParagraphMargins { left: 1200, right: 0, first_line_indent: 0 },
            }], "{format:?}");
            let (left, right) = crate::comparison_text::comparison_text(&report);
            assert!(left.contains("1구역 3문단 · 0pt"));
            assert!(right.contains("1구역 4문단 · 6pt"));
            assert!(left.contains("1구역 3문단\n왼쪽 여백 · 0pt"));
            assert!(right.contains("1구역 4문단\n왼쪽 여백 · 6pt"));
            let targets = [
                ComparisonSelection::ParagraphSpacingAfter { change: 0 },
                ComparisonSelection::ParagraphMargins { change: 0 },
            ];
            assert_eq!(crate::comparison_text::comparison_targets(&report), vec![
                (targets[0], "문단 뒤 간격 변경 · 1구역 3문단".to_owned()),
                (targets[1], "문단 여백·첫 줄 변경 · 1구역 3문단".to_owned()),
            ]);
            for selection in targets {
                for (side, version, expected) in [(ComparisonSide::Before, base, original), (ComparisonSide::After, changed, moved)] {
                    let destination = report.resolve_destination(&before, &after, side, selection).unwrap().unwrap();
                    assert_eq!(destination.version, version);
                    assert_eq!(destination.location, DocumentSourceLocation::Body(expected));
                }
            }
            let (summary, _) = representative(&report, ["기준", "비교"], false);
            assert!(summary.contains("대표 문단 뒤 간격 변경\r\n기준 1구역 3문단 · 0pt\r\n비교 1구역 4문단 · 6pt"));
            assert!(summary.contains("대표 문단 여백·첫 줄 변경\r\n기준 1구역 3문단\r\n비교 1구역 4문단\r\n왼쪽 여백 · 기준 0pt · 비교 6pt"));
            for text in [&left, &right, &summary] {
                assert!(!text.contains("오른쪽 여백") && !text.contains("첫 줄 들여쓰기"));
            }
            after.undo(changed).unwrap();
            for selection in targets {
                assert_eq!(report.resolve_destination(&before, &after, ComparisonSide::Before, selection),
                    Err(jueony_editor_native::document_compare::DocumentCompareError::Unreadable {
                        side: ComparisonSide::After, error: jueony_editor_native::DocumentError::StaleVersion,
                    }));
            }
        }
    }

    #[test]
    fn saved_paragraph_tabs_are_shared_by_comparison_and_named_history() {
        use jueony_editor_native::{ParagraphTabStop, ParagraphTabs, document_compare::ParagraphTabsChange};

        let address = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { section: 0, index: 1 };
        let at = TextPosition { paragraph: address, byte: 0 };
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let plain = seed.paste_body(blank, at, at, "탭 검사 문단\n인접 문단").unwrap().version;
        let hwpx = seed.encode_document(plain, DocumentFormat::Hwpx).unwrap();
        let old = ParagraphTabs {
            auto_left: false, auto_right: true,
            stops: vec![ParagraphTabStop { position: 6000, alignment: 0, leader: 0 }],
        };
        let new = ParagraphTabs {
            auto_left: true, auto_right: false,
            stops: vec![ParagraphTabStop { position: 12000, alignment: 1, leader: 2 }],
        };
        let encode = |tabs, format| {
            let mut editor = open();
            let version = editor.open_document(&hwpx).unwrap();
            let version = editor.set_paragraph_tabs(version, address, tabs).unwrap();
            editor.encode_document(version, format).unwrap()
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (mut current, mut saved) = (open(), open());
            let left = current.open_document(&encode(old.clone(), format)).unwrap();
            let right = saved.open_document(&encode(new.clone(), format)).unwrap();
            assert_eq!(current.paragraph_tabs(left, neighbor).unwrap(), saved.paragraph_tabs(right, neighbor).unwrap(), "{format:?}");
            let report = compare_documents_with_flat_table(&current, left, &saved, right).unwrap();
            assert_eq!(report.paragraph_tab_changes(), &[ParagraphTabsChange {
                address, before: old.clone(), after: new.clone(),
            }], "{format:?}");
            assert!(report.paragraph_background_changes().is_empty() && report.paragraph_border_changes().is_empty());
            let (before, after) = crate::comparison_text::comparison_text(&report);
            let old_label = "자동 왼쪽 끔 · 자동 오른쪽 켬 · 6000 HWPUNIT (정렬 0, 채움 0)";
            let new_label = "자동 왼쪽 켬 · 자동 오른쪽 끔 · 12000 HWPUNIT (정렬 1, 채움 2)";
            assert!(before.contains(&format!("1구역 1문단 · {old_label}")), "{format:?}");
            assert!(after.contains(&format!("1구역 1문단 · {new_label}")), "{format:?}");
            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains(&format!(
                "대표 문단 탭 변경 · 1구역 1문단\r\n기준 {old_label}\r\n비교 {new_label}"
            )), "{format:?}");
            assert!(!summary.contains("표시할 변경이 없습니다."));
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            for output in [&before, &after, &summary] {
                assert!(!output.contains("탭 검사 문단") && !output.contains("인접 문단"));
            }
            assert!(current.undo(left).is_err());
            assert!(saved.undo(right).is_err());
        }
    }

    #[test]
    fn saved_paragraph_background_is_shared_by_comparison_and_named_history() {
        assert_saved_paragraph_color_comparison(false);
    }

    #[test]
    fn saved_paragraph_solid_border_is_shared_by_comparison_and_named_history() {
        assert_saved_paragraph_color_comparison(true);
    }

    fn assert_saved_paragraph_color_comparison(border: bool) {
        use jueony_editor_native::document_compare::ParagraphColorChange;

        let first = Paragraph { section: 0, index: 0 };
        let neighbor = Paragraph { section: 0, index: 1 };
        let color = [0x12, 0x34, 0x56];
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let plain = seed.paste_body(blank, TextPosition { paragraph: first, byte: 0 },
            TextPosition { paragraph: first, byte: 0 }, "배경 검사 문단\n인접 문단").unwrap().version;
        let hwpx = seed.encode_document(plain, DocumentFormat::Hwpx).unwrap();
        let plain = seed.open_document(&hwpx).unwrap();
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let unchanged = formats.map(|format| seed.encode_document(plain, format).unwrap());
        let colored = if border {
            seed.set_paragraph_solid_border(plain, first, color)
        } else {
            seed.set_paragraph_solid_background(plain, first, color)
        }.unwrap();
        let painted = formats.map(|format| seed.encode_document(colored, format).unwrap());

        for ((format, left_bytes), right_bytes) in formats.into_iter().zip(unchanged).zip(painted) {
            let (mut current, mut saved) = (open(), open());
            let left = current.open_document(&left_bytes).unwrap();
            let right = saved.open_document(&right_bytes).unwrap();
            assert_eq!(saved.paragraph_solid_background(right, neighbor), Ok(None), "{format:?}");
            let report = compare_documents_with_flat_table(&current, left, &saved, right).unwrap();
            let (label, changes, unrelated) = if border {
                ("문단 실선 테두리 색상", report.paragraph_border_changes(), report.paragraph_background_changes())
            } else {
                ("문단 배경", report.paragraph_background_changes(), report.paragraph_border_changes())
            };
            assert!(unrelated.is_empty(), "{format:?}");
            assert_eq!(changes, &[ParagraphColorChange {
                address: first, before: None, after: Some(color),
            }], "{format:?}");
            let (before, after) = crate::comparison_text::comparison_text(&report);
            assert!(before.contains("1구역 1문단 · 없음"), "{format:?}");
            assert!(after.contains("1구역 1문단 · #123456"), "{format:?}");
            let (summary, targets) = representative(&report, ["현재 문서", "결재 제출본"], true);
            assert!(summary.contains(&format!("대표 {label} 변경 · 1구역 1문단\r\n기준 없음 · 비교 #123456")), "{format:?}");
            assert!(!summary.contains("표시할 변경이 없습니다."), "{format:?}");
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            for output in [&before, &after, &summary] {
                assert!(!output.contains("배경 검사 문단") && !output.contains("인접 문단"));
            }
            assert!(current.undo(left).is_err());
            assert!(saved.undo(right).is_err());
        }
    }

    #[test]
    fn saved_cell_vertical_alignment_is_shared_by_comparison_and_named_history() {
        use jueony_editor_native::{CellVerticalAlignment::{Bottom, Top}, document_compare::ComparedCellVerticalAlignment};

        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let inserted = seed.insert_table_with_width(blank, TextPosition { paragraph, byte: 0 },
            2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: inserted.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let (width, _) = seed.table_cell_size(inserted.version, cell).unwrap();
        let mut version = seed.set_table_cell_size(inserted.version, cell, (width, PageLength(5000))).unwrap();
        for (paragraph, replacement) in [(cell, "Target"), (neighbor, "Adjacent")] {
            version = seed.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut edits = open();
            let initial = edits.open_document(&seed.encode_document(version, format).unwrap()).unwrap();
            let top = edits.set_cell_vertical_alignment(initial, cell, Top).unwrap();
            let original = edits.encode_document(top, format).unwrap();
            let bottom = edits.set_cell_vertical_alignment(top, cell, Bottom).unwrap();
            let revised = edits.encode_document(bottom, format).unwrap();
            let unrelated = edits.replace_cell_text(ReplaceCellText {
                version: bottom, range: CellTextRange {
                    paragraph: CellParagraph { row: 1, ..cell }, bytes: 0..0,
                }, replacement: "다른 표",
            }).unwrap().version;
            let unrelated = edits.encode_document(unrelated, format).unwrap();
            let paths = ["before", "after", "unrelated"].map(|folder| {
                let directory = scratch.path().join(folder);
                std::fs::create_dir_all(&directory).unwrap();
                directory.join(format!("budget.{ext}"))
            });
            for (path, bytes) in paths.iter().zip([&original, &revised, &unrelated]) {
                std::fs::write(path, bytes).unwrap();
            }
            let [mut before, mut after, mut other] = [open(), open(), open()];
            let left = before.open_file(paths[0].clone()).unwrap();
            let right = after.open_file(paths[1].clone()).unwrap();
            let different = other.open_file(paths[2].clone()).unwrap();
            for (first, first_version, second, second_version, old, new, old_label, new_label) in [
                (&before, left, &after, right, Top, Bottom, "위쪽", "아래쪽"),
                (&after, right, &before, left, Bottom, Top, "아래쪽", "위쪽"),
            ] {
                let report = compare_documents_with_flat_table(first, first_version, second, second_version).unwrap();
                let Some(FlatTableComparison::Matched {
                    changes, row_heights, column_widths, cell_alignments, cell_vertical_alignments, ..
                }) = report.flat_table() else { panic!("{ext}: expected matched table") };
                assert!(changes.is_empty() && row_heights.is_empty() && column_widths.is_empty() && cell_alignments.is_empty());
                assert_eq!(cell_vertical_alignments, &[ComparedCellVerticalAlignment { address: cell, before: old, after: new }]);
                let (left_text, right_text) = crate::comparison_text::comparison_text(&report);
                assert!(left_text.contains(&format!("1행 1열 · {old_label} 정렬")));
                assert!(right_text.contains(&format!("1행 1열 · {new_label} 정렬")));
                let (summary, targets) = representative(&report, ["결재 제출본", "대조 저장본"], false);
                assert!(summary.contains("결재 제출본") && summary.contains(&format!("기준 {old_label} · 비교 {new_label}")));
                assert_eq!(targets, [None; 2]);
                assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            }
            let report = compare_documents_with_flat_table(&before, left, &other, different).unwrap();
            assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched { cell_vertical_alignments, changes, .. })
                if cell_vertical_alignments.is_empty() && changes.len() == 1));
            let equal = after.open_document(&original).unwrap();
            let report = compare_documents_with_flat_table(&before, left, &after, equal).unwrap();
            assert!(matches!(report.flat_table(), Some(FlatTableComparison::Matched { cell_vertical_alignments, .. })
                if cell_vertical_alignments.is_empty()));
            for (path, bytes) in paths.iter().zip([&original, &revised, &unrelated]) {
                assert_eq!(&std::fs::read(path).unwrap(), bytes);
            }
        }
    }

    #[test]
    fn saved_cell_alignment_is_reported_only_for_a_matching_flat_table() {
        use jueony_editor_native::document_compare::ComparedCellAlignment;

        let dir = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let inserted = seed.insert_table_with_width(blank, TextPosition { paragraph, byte: 0 },
            2, 2, PageLength(24000)).unwrap();
        let cell = CellParagraph { table: inserted.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let put = |editor: &mut jueony_editor_native::Jueony, version, paragraph, replacement| {
            editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
            }).unwrap().version
        };
        let baseline = put(&mut seed, inserted.version, cell, "장비비");
        let baseline = put(&mut seed, baseline, neighbor, "예산");
        let encode_both = |editor: &jueony_editor_native::Jueony, version| (
            editor.encode_document(version, DocumentFormat::Hwp).unwrap(),
            editor.encode_document(version, DocumentFormat::Hwpx).unwrap(),
        );
        let baseline = seed.set_cell_alignment(baseline, cell, ParagraphAlignment::Left).unwrap();
        let (baseline_hwp, baseline_hwpx) = encode_both(&seed, baseline);
        let changed = seed.set_cell_alignment(baseline, cell, ParagraphAlignment::Right).unwrap();
        let (changed_hwp, changed_hwpx) = encode_both(&seed, changed);
        let unrelated = put(&mut seed, changed, CellParagraph { row: 1, ..cell }, "다른 표");
        let (unrelated_hwp, unrelated_hwpx) = encode_both(&seed, unrelated);
        for (old_bytes, new_bytes, different_bytes, original_ext, revised_ext) in [
            (&baseline_hwp, &changed_hwpx, &unrelated_hwpx, "hwp", "hwpx"),
            (&baseline_hwpx, &changed_hwp, &unrelated_hwp, "hwpx", "hwp"),
        ] {
            let mut before = open();
            let mut after = open();
            let input = dir.path().join(format!("before-{original_ext}.{original_ext}"));
            let output = dir.path().join(format!("after-{revised_ext}.{revised_ext}"));
            std::fs::write(&input, old_bytes).unwrap();
            std::fs::write(&output, new_bytes).unwrap();
            let left = before.open_file(input.clone()).unwrap();
            let right = after.open_file(output.clone()).unwrap();
            let report = compare_documents_with_flat_table(&before, left, &after, right).unwrap();
            let Some(FlatTableComparison::Matched { changes, row_heights, column_widths, cell_alignments, .. }) = report.flat_table()
                else { panic!("{original_ext}/{revised_ext}: expected matched table") };
            assert!(changes.is_empty() && row_heights.is_empty() && column_widths.is_empty());
            assert_eq!(cell_alignments, &[ComparedCellAlignment {
                address: cell, before: ParagraphAlignment::Left, after: ParagraphAlignment::Right,
            }]);
            let (old, new) = crate::comparison_text::comparison_text(&report);
            assert!(old.contains("1행 1열 · 왼쪽 정렬") && new.contains("1행 1열 · 오른쪽 정렬"));
            assert!(!old.contains("1행 2열 ·") && !new.contains("1행 2열 ·"));
            let (summary, targets) = representative(&report, ["결재 제출본", "비교본"], false);
            assert!(summary.contains("결재 제출본") && summary.contains("기준 왼쪽 · 비교 오른쪽"));
            assert_eq!(targets, [None; 2]);
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());

            assert_eq!(
                compare_documents_with_flat_table(&before, left, &before, left).unwrap_err(),
                jueony_editor_native::document_compare::DocumentCompareError::SameDocument,
            );
            let right = after.open_document(different_bytes).unwrap();
            let different = compare_documents_with_flat_table(&before, left, &after, right).unwrap();
            assert!(matches!(different.flat_table(), Some(FlatTableComparison::Matched { cell_alignments, changes, .. })
                if cell_alignments.is_empty() && changes.len() == 1));
            assert_eq!(crate::comparison_text::comparison_targets(&different)[0].0, ComparisonSelection::FlatTableCell { change: 0 });
            assert_eq!(&std::fs::read(input).unwrap(), old_bytes);
            assert_eq!(&std::fs::read(output).unwrap(), new_bytes);
        }
    }

    #[test]
    fn width_only_change_appears_in_comparison_and_named_summary() {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut table_version = seed.insert_table_with_width(blank, TextPosition { paragraph, byte: 0 },
            2, 2, PageLength(24000)).unwrap().version;
        let table = seed.tables(table_version, paragraph).unwrap()[0];
        for (column, replacement) in [(0, "한😀"), (1, "이웃")] {
            table_version = seed.replace_cell_text(ReplaceCellText {
                version: table_version,
                range: CellTextRange { paragraph: CellParagraph { table, row: 0, column, paragraph: 0 }, bytes: 0..0 },
                replacement,
            }).unwrap().version;
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let original = seed.encode_document(table_version, format).unwrap();
            let mut before = open();
            let mut after = open();
            let baseline = before.open_document(&original).unwrap();
            let draft = after.open_document(&original).unwrap();
            let table = after.tables(draft, paragraph).unwrap()[0];
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let (old_width, height) = after.table_cell_size(draft, cell).unwrap();
            let new_width = PageLength(old_width.0 + 500);
            let changed = after.set_table_cell_size(draft, cell, (new_width, height)).unwrap();
            let bytes = after.encode_document(changed, format).unwrap();
            let saved = after.open_document(&bytes).unwrap();
            let report = compare_documents_with_flat_table(&before, baseline, &after, saved).unwrap();
            let Some(FlatTableComparison::Matched { changes, row_heights, column_widths, .. }) = report.flat_table()
                else { panic!("{format:?}: expected a matched table") };
            assert!(changes.is_empty() && row_heights.is_empty());
            assert_eq!(column_widths, &[ComparedColumnWidth { column: 0, before: old_width, after: new_width }]);
            let (left, right) = crate::comparison_text::comparison_text(&report);
            for (text, width) in [(left, old_width), (right, new_width)] {
                assert!(text.contains(&format!("1열 · 저장 너비 {:.3} mm", f64::from(width.0) * 25.4 / 7200.0)));
                assert!(!text.contains("2열 · 저장 너비"));
            }
            assert!(crate::comparison_text::comparison_targets(&report).is_empty());
            let (summary, targets) = representative(&report, ["결재 제출본", "비교본"], false);
            assert!(summary.contains("기준 저장본 · 결재 제출본") && summary.contains("표 열 너비 변경 · 1구역 1문단 · 1열"));
            assert!(!summary.contains("표시할 변경이 없습니다."));
            assert_eq!(targets, [None; 2]);
        }
    }
}
