use super::*;

impl WindowState {
    pub(super) fn change_page_setup(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, section, original)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        // 제본 is offered only where the engine can read it for this section.
        let binding = self.preview.borrow().current_page_binding();
        let grid = self.preview.borrow().current_page_grid();
        let chosen = match binding {
            Some(binding) => crate::page_setup_dialog::edit_page_setup_with_binding(hwnd, original, binding, grid)
                .map(|choice| choice.map(|(setup, binding, new_document, grid)| (setup, Some(binding), new_document, grid))),
            None => edit_page_setup(hwnd, original).map(|choice| choice.map(|setup| (setup, None, false, None))),
        };
        let (updated, chosen, new_document, chosen_grid) = match chosen {
            Ok(Some(chosen)) => chosen,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let applied = self.preview.borrow_mut().apply_page_setup(version, section, updated);
        let mut changed = match applied {
            Ok(changed) => changed,
            Err(_) => return self.set_notice(hwnd, "현재 구역에 용지 설정을 적용할 수 없습니다."),
        };
        if let Some(chosen) = chosen.filter(|chosen| Some(*chosen) != binding) {
            let bound = self.preview.borrow_mut().apply_page_binding(section, chosen);
            match bound {
                Ok(bound) => changed |= bound,
                Err(_) => self.set_notice(hwnd, "현재 구역에 제본 방식을 적용할 수 없습니다."),
            }
        }
        if let Some(chosen) = chosen_grid.filter(|chosen| Some(*chosen) != grid) {
            let stored = self.preview.borrow_mut().apply_page_grid(section, chosen);
            match stored {
                Ok(stored) => changed |= stored,
                Err(_) => self.set_notice(hwnd, "현재 구역에 줄 격자를 적용할 수 없습니다."),
            }
        }
        if changed {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.view.set(View::fit());
            self.refresh_file_view(hwnd);
        }
        if new_document {
            self.save_new_document_paper(hwnd, updated);
        }
    }

    /// 쪽 탭의 세로·가로: Hangul turns the caret's section at once, without the 편집 용지 dialog.
    pub(super) fn set_page_orientation(&self, hwnd: HWND, orientation: jueony_editor_native::PageOrientation) {
        let captured = self.preview.borrow().current_page_setup();
        let Ok((version, section, original)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 용지 설정을 읽을 수 없습니다.");
        };
        if original.orientation == orientation {
            return;
        }
        let updated = jueony_editor_native::SectionPageSetup { orientation, ..original };
        let applied = self.preview.borrow_mut().apply_page_setup(version, section, updated);
        match applied {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(View::fit());
                self.refresh_file_view(hwnd);
                self.refresh_chrome();
            }
            Ok(false) => {}
            Err(_) => self.set_notice(hwnd, "현재 구역에 용지 방향을 적용할 수 없습니다."),
        }
    }

    pub(super) fn change_section_columns(&self, hwnd: HWND) {
        let captured = {
            let preview = self.preview.borrow();
            preview.body_insertion().and_then(|target| preview.section_columns_at(target).map(|value| (target, value)))
        };
        let Ok((target, (count, gap))) = captured else {
            return self.set_notice(hwnd, "현재 본문 구역의 단 설정을 읽을 수 없습니다.");
        };
        // Hangul's 단 설정 dialog: common shapes, count and the gap in millimetres.
        let divider = self.preview.borrow().section_column_separator().ok();
        crate::column_dialog::offer_divider(divider);
        let side = self.preview.borrow().section_column_direction().ok();
        crate::column_dialog::offer_direction(side.unwrap_or(0));
        let sort = self.preview.borrow().section_column_kind().ok();
        crate::column_dialog::offer_kind(sort.unwrap_or(0));
        let measured = self.preview.borrow().section_column_widths().ok();
        let was_own = measured.as_deref().is_some_and(|columns| !crate::column_dialog::equal_widths(columns));
        crate::column_dialog::offer_widths(measured);
        let before_count = count;
        let chosen = crate::column_dialog::choose_columns(hwnd, count, gap.0);
        let wanted = crate::column_dialog::take_divider();
        let turned = crate::column_dialog::take_direction();
        let sorted = crate::column_dialog::take_kind();
        let own = crate::column_dialog::take_widths().flatten();
        let Some((count, gap)) = chosen else { return };
        let gap = jueony_editor_native::PageLength(gap);
        // Columns keeping their count and taking widths of their own need no equal step first.
        let result = if own.is_some() && was_own && count == before_count {
            Ok(())
        } else {
            self.preview.borrow_mut().set_captured_section_columns(target, count, gap)
        };
        if result.is_err() {
            self.set_notice(hwnd, "현재 구역의 용지나 본문에 이 단 설정을 적용할 수 없습니다.");
        } else {
            // 단별 너비 with 단 너비 동일하게 off.
            if let Some(own) = own {
                if self.preview.borrow_mut().set_section_column_widths(&own).is_err() {
                    self.set_notice(hwnd, "이 구역에는 단 너비를 따로 정할 수 없습니다.");
                }
            }
            // 구분선 goes between two or more columns; with one column it comes off.
            if let (Some(before), Some(wanted)) = (divider, wanted) {
                let wanted = wanted.filter(|_| count >= 2);
                if wanted != before && self.preview.borrow_mut().set_section_column_separator(wanted).is_err() {
                    self.set_notice(hwnd, "이 구역에는 구분선을 바꿀 수 없습니다.");
                }
            }
            // 단 방향 needs two or more columns as well.
            if let (Some(before), Some(turned)) = (side, turned) {
                if turned != before && count >= 2 && self.preview.borrow_mut().set_section_column_direction(turned).is_err() {
                    self.set_notice(hwnd, "이 구역에는 단 방향을 바꿀 수 없습니다.");
                }
            }
            // 배분 단 and 평행 단 need two or more columns too.
            if let (Some(before), Some(sorted)) = (sort, sorted) {
                if sorted != before && count >= 2 && self.preview.borrow_mut().set_section_column_kind(sorted).is_err() {
                    self.set_notice(hwnd, "이 구역에는 단 종류를 바꿀 수 없습니다.");
                }
            }
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }

    pub(super) fn change_section_solid_background(&self, hwnd: HWND, parity: Option<jueony_editor_native::BackgroundParity>) {
        let captured = self.preview.borrow().current_solid_background(parity);
        let Ok((target, color)) = captured else {
            return self.set_notice(hwnd, "현재 구역의 단색 배경을 읽을 수 없습니다.");
        };
        let title = match parity {
            Some(jueony_editor_native::BackgroundParity::Odd) => "홀수 쪽 단색 배경",
            Some(jueony_editor_native::BackgroundParity::Even) => "짝수 쪽 단색 배경",
            None => "구역 단색 배경",
        };
        let initial = color.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}")).unwrap_or_default();
        let input = match crate::story_dialog::edit_single_line(
            hwnd, title, "색상 #RRGGBB (비우면 지우기)", &initial,
        ) {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "배경 설정 창을 열 수 없습니다."),
        };
        let color = match parse_solid_background(&input) {
            Ok(color) => color,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let result = self.preview.borrow_mut().apply_solid_background(target, parity, color);
        if result.is_err() {
            self.set_notice(hwnd, "현재 구역의 단색 배경을 바꿀 수 없습니다.");
        } else {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }

    pub(super) fn change_section_master_line(&self, hwnd: HWND) {
        let captured = self.preview.borrow().current_master_line();
        let Ok((target, text)) = captured else {
            return self.set_notice(hwnd, "현재 본문 구역의 바탕쪽 문구를 읽을 수 없습니다.");
        };
        let input = crate::story_dialog::edit_single_line(
            hwnd, "양쪽 공통 바탕쪽 문구", "모든 쪽에 적용되는 한 줄 (비우면 삭제)", text.as_deref().unwrap_or(""),
        );
        let input = match input {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "바탕쪽 문구 편집 창을 열 수 없습니다."),
        };
        let text = (!input.is_empty()).then_some(input.as_str());
        let result = self.preview.borrow_mut().apply_master_line(target, text);
        if result.is_err() {
            self.set_notice(hwnd, "현재 구역의 바탕쪽 문구를 바꿀 수 없습니다.");
        } else {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        }
    }
}
