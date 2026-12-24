//! 차트 and 글맵시 in the window: making one, opening its dialog, and the commands that change the
//! chosen one at once.
use super::*;
use crate::chart_designs as designs;
use crate::chart_dialog::{self, DATA_TAB, DESIGN_TAB, FORMAT_TAB, KIND_TAB, PARTS_TAB, SERIES_TAB};
use crate::preview::chart_art::DrawnTarget;
use crate::text_art_dialog;
use jueony_editor_native::chart_spec::{ChartSpec, LegendPlace};
use jueony_editor_native::{DrawnContent, TextArtLook};

/// A new chart's width and height, as Hangul 2024 makes one (HWPUNIT).
const CHART_SIZE: (u32, u32) = (32_250, 18_750);
const CHART_TITLE: &str = "차트";
const CHOOSE_CHART: &str = "고칠 차트를 누르세요.";
const CHOOSE_TEXT_ART: &str = "고칠 글맵시를 누르세요.";
const NO_PLACE: &str = "본문, 표 칸이나 글상자에 캐럿을 놓으세요.";

/// A new 글맵시's size for its text: lines 15 mm high, up to 150 mm wide.
fn text_art_size(text: &str) -> (u32, u32) {
    let units = |line: &str| line.chars().map(|ch| if ch.is_ascii() { 1 } else { 2 }).sum::<u32>();
    let lines = text.lines().count().clamp(1, 6) as u32;
    let widest = text.lines().map(units).max().unwrap_or(2).max(2);
    // Hangul 2024 gives a new 글맵시 2000 HWPUNIT a letter and 500 more, 5000 high (12-24: "qz" is
    // 4500 wide, "qzqzqz" 12500). Wide letters and further lines follow the same step.
    ((500 + widest * 2_000).min(42_520), lines * 5_000)
}

impl WindowState {
    fn drawn_ready(&self, hwnd: HWND) -> bool {
        if self.active_document_allows_cell_edit() && !self.tsf_is_composing() && self.drain_tsf(hwnd, false) {
            return true;
        }
        self.set_notice(hwnd, "현재 문서는 편집할 수 없습니다.");
        false
    }

    /// Runs a dialog; `None` when it was cancelled or another document came up meanwhile.
    fn with_drawn_dialog<T>(&self, hwnd: HWND, show: impl FnOnce() -> Option<T>) -> Option<T> {
        let (tab, epoch) = (self.active_document_tab(), self.manual_model_tab_epoch.get());
        let chosen = show();
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let chosen = chosen?;
        if self.active_document_tab() != tab || self.manual_model_tab_epoch.get() != epoch || !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "창을 연 동안 문서가 바뀌어 적용하지 않았습니다.");
            return None;
        }
        Some(chosen)
    }

    fn finish_drawn(&self, hwnd: HWND, result: std::result::Result<bool, DocumentError>) {
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Ok(false) => {}
            Err(DocumentError::StaleVersion) => self.set_notice(hwnd, "고른 개체나 문서가 바뀌어 적용하지 않았습니다."),
            Err(_) => self.set_notice(hwnd, "이 개체는 바꿀 수 없습니다. 보호된 개체인지 확인하세요."),
        }
    }

    /// 차트 넣기: 차트 데이터 편집 on a new chart, then the chart at the caret.
    pub(super) fn insert_chart(&self, hwnd: HWND) {
        if !self.drawn_ready(hwnd) {
            return;
        }
        // With an F5 cell block, Hangul charts its cells.
        let block = self.preview.borrow().cells_range().is_some_and(|(_, block)| block);
        if block {
            return self.insert_chart_from_table(hwnd);
        }
        let Some((version, place, byte)) = self.preview.borrow().equation_place() else {
            return self.set_notice(hwnd, NO_PLACE);
        };
        let ratio = f64::from(CHART_SIZE.0) / f64::from(CHART_SIZE.1);
        // Hangul 2024 puts a 묶은 세로 막대형 chart in and opens 차트 데이터 편집 on it (12-22); the
        // kind stays one tab away.
        let chosen = self.with_drawn_dialog(hwnd, || {
            chart_dialog::edit(hwnd, "차트 데이터 편집", designs::new_chart(), Vec::new(), ratio, chart_dialog::DATA_TAB)
        });
        let Some(spec) = chosen else { return };
        let content = DrawnContent::Chart { spec: Box::new(spec), source: Vec::new() };
        let result = self.preview.borrow_mut().insert_drawn(version, place, byte, &content, CHART_SIZE);
        self.finish_drawn(hwnd, result.map(|()| true));
    }

    /// 표 내용으로 차트 만들기: the F5 cell block or the whole table.
    fn insert_chart_from_table(&self, hwnd: HWND) {
        let Some(cells) = self.preview.borrow().chart_cells() else {
            return self.set_notice(hwnd, "차트로 만들 표의 칸에 캐럿을 놓거나 칸을 블록으로 잡으세요.");
        };
        let Some(spec) = designs::chart_of_cells(&cells.rows) else {
            return self.set_notice(hwnd, "차트로 만들 수가 표에 없습니다.");
        };
        let ratio = f64::from(CHART_SIZE.0) / f64::from(CHART_SIZE.1);
        let Some(spec) = self.with_drawn_dialog(hwnd, || chart_dialog::edit(hwnd, "차트 만들기", spec, Vec::new(), ratio, KIND_TAB)) else { return };
        let content = DrawnContent::Chart { spec: Box::new(spec), source: Vec::new() };
        let result = self.preview.borrow_mut().insert_chart_of_cells(&cells, &content, CHART_SIZE);
        self.finish_drawn(hwnd, result.map(|()| true));
    }

    fn chosen_chart(&self, hwnd: HWND) -> Option<(DrawnTarget, ChartSpec, Vec<u8>)> {
        let target = self.preview.borrow().drawn_target();
        match target {
            Some(target) => match target.content.clone() {
                DrawnContent::Chart { spec, source } => Some((target, *spec, source)),
                DrawnContent::TextArt(_) => None,
            },
            None => None,
        }.or_else(|| {
            self.set_notice(hwnd, CHOOSE_CHART);
            None
        })
    }

    fn open_chart(&self, hwnd: HWND, tab: usize) {
        let Some((target, spec, source)) = self.chosen_chart(hwnd) else { return };
        let title = ["차트 종류 변경", "차트 데이터 편집", "차트 구성 요소", "차트 레이아웃과 스타일", "차트 요소 서식", "차트 계열과 추세선"].get(tab).copied().unwrap_or(CHART_TITLE);
        let Some(spec) = self.with_drawn_dialog(hwnd, || chart_dialog::edit(hwnd, title, spec, source.clone(), target.ratio, tab)) else { return };
        let result = self.preview.borrow_mut().change_drawn(&target, &DrawnContent::Chart { spec: Box::new(spec), source });
        self.finish_drawn(hwnd, result);
    }

    /// Changes the chosen chart at once.
    fn change_chart(&self, hwnd: HWND, change: impl FnOnce(&mut ChartSpec)) {
        let Some((target, mut spec, source)) = self.chosen_chart(hwnd) else { return };
        change(&mut spec);
        let result = self.preview.borrow_mut().change_drawn(&target, &DrawnContent::Chart { spec: Box::new(spec), source });
        self.finish_drawn(hwnd, result);
    }

    fn insert_text_art(&self, hwnd: HWND) {
        let Some((version, place, byte)) = self.preview.borrow().equation_place() else {
            return self.set_notice(hwnd, NO_PLACE);
        };
        let Some(look) = self.with_drawn_dialog(hwnd, || text_art_dialog::edit(hwnd, "글맵시 만들기", text_art_dialog::new_look(), 2.4)) else { return };
        let size = text_art_size(&look.text);
        let result = self.preview.borrow_mut().insert_drawn(version, place, byte, &DrawnContent::TextArt(Box::new(look)), size);
        self.finish_drawn(hwnd, result.map(|()| true));
    }

    fn chosen_text_art(&self, hwnd: HWND) -> Option<(DrawnTarget, TextArtLook)> {
        let target = self.preview.borrow().drawn_target();
        if let Some(target) = target
            && let DrawnContent::TextArt(look) = target.content.clone()
        {
            return Some((target, *look));
        }
        self.set_notice(hwnd, CHOOSE_TEXT_ART);
        None
    }

    fn edit_text_art(&self, hwnd: HWND) {
        let Some((target, look)) = self.chosen_text_art(hwnd) else { return };
        let Some(look) = self.with_drawn_dialog(hwnd, || text_art_dialog::edit(hwnd, "글맵시 고치기", look, target.ratio)) else { return };
        let result = self.preview.borrow_mut().change_drawn(&target, &DrawnContent::TextArt(Box::new(look)));
        self.finish_drawn(hwnd, result);
    }

    fn change_text_art(&self, hwnd: HWND, change: impl FnOnce(&mut TextArtLook)) {
        let Some((target, mut look)) = self.chosen_text_art(hwnd) else { return };
        change(&mut look);
        let result = self.preview.borrow_mut().change_drawn(&target, &DrawnContent::TextArt(Box::new(look)));
        self.finish_drawn(hwnd, result);
    }

    /// The 차트 and 글맵시 commands.
    pub(super) fn drawn_content_command(&self, hwnd: HWND, command: MenuCommand) {
        use MenuCommand as M;
        if command == M::InsertChart {
            return self.insert_chart(hwnd);
        }
        if !self.drawn_ready(hwnd) {
            return;
        }
        // The presets of a row lie next to each other.
        let nth = |first: M| command as usize - first as usize;
        match command {
            M::InsertChartFromTable => self.insert_chart_from_table(hwnd),
            M::ChangeChartKind => self.open_chart(hwnd, KIND_TAB),
            M::EditChartData => self.open_chart(hwnd, DATA_TAB),
            M::ChartParts => self.open_chart(hwnd, PARTS_TAB),
            M::ChartDesign => self.open_chart(hwnd, DESIGN_TAB),
            M::ChartFormat => self.open_chart(hwnd, FORMAT_TAB),
            M::ChartSeries => self.open_chart(hwnd, SERIES_TAB),
            M::ChartTurnRows => self.change_chart(hwnd, |spec| {
                *spec = spec.transposed();
                designs::set_second_axis(spec);
            }),
            M::ChartDataTable => self.change_chart(hwnd, |spec| {
                spec.table.shown = !spec.table.shown;
                spec.table.keys = spec.table.shown;
            }),
            M::ChartTitle => self.change_chart(hwnd, |spec| spec.title.shown = !spec.title.shown),
            M::ChartAxisTitles => self.change_chart(hwnd, |spec| {
                let on = !(spec.x_axis.title.shown && spec.y_axis.title.shown);
                (spec.x_axis.title.shown, spec.y_axis.title.shown) = (on, on);
                spec.second_axis.title.shown = on && designs::has_second_axis(spec);
            }),
            M::ChartLabels => self.change_chart(hwnd, |spec| {
                let (on, round) = (!spec.labels.shown(), spec.kind.round());
                (spec.labels.value, spec.labels.percent) = (on && !round, on && round);
                (spec.labels.category, spec.labels.series) = (false, false);
            }),
            M::ChartGridLines => self.change_chart(hwnd, |spec| spec.y_axis.grid = !spec.y_axis.grid),
            M::ChartLegendNone => self.change_chart(hwnd, |spec| spec.legend = None),
            M::ChartLegendRight => self.change_chart(hwnd, |spec| spec.legend = Some(LegendPlace::Right)),
            M::ChartLegendLeft => self.change_chart(hwnd, |spec| spec.legend = Some(LegendPlace::Left)),
            M::ChartLegendTop => self.change_chart(hwnd, |spec| spec.legend = Some(LegendPlace::Top)),
            M::ChartLegendBottom => self.change_chart(hwnd, |spec| spec.legend = Some(LegendPlace::Bottom)),
            M::ChartLayout1 | M::ChartLayout2 | M::ChartLayout3 | M::ChartLayout4 | M::ChartLayout5 | M::ChartLayout6 | M::ChartLayout7
            | M::ChartLayout8 => self.change_chart(hwnd, |spec| designs::apply_layout(spec, nth(M::ChartLayout1))),
            M::ChartColours1 | M::ChartColours2 | M::ChartColours3 | M::ChartColours4 | M::ChartColours5 | M::ChartColours6 | M::ChartColours7
            | M::ChartColours8 | M::ChartColours9 => self.change_chart(hwnd, |spec| designs::apply_colours(spec, nth(M::ChartColours1))),
            M::ChartStyle1 | M::ChartStyle2 | M::ChartStyle3 | M::ChartStyle4 | M::ChartStyle5 | M::ChartStyle6 | M::ChartStyle7
            | M::ChartStyle8 => self.change_chart(hwnd, |spec| designs::apply_style(spec, nth(M::ChartStyle1))),
            M::InsertTextArt => self.insert_text_art(hwnd),
            M::EditTextArt => self.edit_text_art(hwnd),
            M::TextArtLeft | M::TextArtRight | M::TextArtCenter | M::TextArtJustify | M::TextArtDistribute => {
                self.change_text_art(hwnd, |look| look.align = nth(M::TextArtLeft) as u32);
            }
            M::TextArtShadowNone | M::TextArtShadowApart | M::TextArtShadowJoined => {
                self.change_text_art(hwnd, |look| look.shadow = nth(M::TextArtShadowNone) as u8);
            }
            _ => {}
        }
    }

    /// Whether a 차트 or 글맵시 command can run now; `None` for another command.
    pub(super) fn drawn_content_available(&self, command: MenuCommand) -> Option<bool> {
        use MenuCommand as M;
        let id = command as usize;
        if !(M::InsertChartFromTable as usize..12_000).contains(&id) {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        Some(match command {
            M::InsertTextArt => true,
            M::InsertChartFromTable => preview.has_chart_cells(),
            M::ChartDataTable => preview.drawn_target().is_some_and(|target| matches!(&target.content, DrawnContent::Chart { spec, .. } if spec.takes_table())),
            _ if id > M::InsertTextArt as usize => preview.text_art_chosen(),
            _ => preview.chart_chosen(),
        })
    }

    /// 두 번 누르기 on a chosen 차트 or 글맵시 opens its dialog; false when none is chosen.
    pub(super) fn double_click_drawn_content(&self, hwnd: HWND) -> bool {
        let Ok((chart, art)) = self.preview.try_borrow().map(|preview| (preview.chart_chosen(), preview.text_art_chosen())) else { return false };
        if !chart && !art {
            return false;
        }
        self.cancel_text_drag(hwnd);
        let command = if chart { MenuCommand::EditChartData } else { MenuCommand::EditTextArt };
        // After the click's own message, so the pointer is released before the dialog opens.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(command as usize), LPARAM(0),
            )
        };
        true
    }
}
