use super::*;

impl WindowState {
    pub(super) fn show_cell_audit(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.cancel_text_drag(hwnd);
        let tab = self.active_document_tab();
        let source = self.preview.borrow().audit_source();
        let audit = self.preview.borrow().current_cell_audit();
        let (checked, report) = match audit {
            Ok(audit) => audit,
            Err(error) => return self.set_notice(hwnd, format!("표 셀을 검사할 수 없습니다. {error:?}")),
        };
        if report.issues.is_empty() && report.right_captions.is_empty() && report.right_text_boxes.is_empty() {
            return self.set_notice(hwnd, if report.limited { "확인한 범위에서 표 셀 문제가 없습니다." } else { "이 쪽에서 표 셀 문제가 없습니다." });
        }
        match audit_dialog::choose(hwnd, &report) {
            Ok(Some(index)) => {
                if tab != self.active_document_tab() {
                    return self.set_notice(hwnd, "현재 문서에서 검사 위치를 확인할 수 없습니다.");
                }
                use jueony_editor_native::layout_audit::projected_cells::Kind;
                let repeated_title = report.issues.get(index).filter(|issue| matches!(issue.kind, Kind::RepeatedTitleOutside { .. }));
                if repeated_title.is_some() || index >= report.issues.len() {
                    let row = index.saturating_sub(report.issues.len());
                    let (target, notice) = if let Some(issue) = repeated_title {
                        (self.preview.borrow().repeated_title_audit_point(&checked, &source, issue),
                            "이 쪽의 반복 제목행 시작 위치를 표시했습니다.")
                    } else if let Some(caption) = report.right_captions.get(row) {
                        (self.preview.borrow().caption_audit_point(&checked, &source, caption),
                            "오른쪽 표 캡션의 시작 위치로 이동했습니다.")
                    } else {
                        let text_box = &report.right_text_boxes[row - report.right_captions.len()];
                        (self.preview.borrow().text_box_audit_point(&checked, &source, text_box),
                            "글상자의 시작 위치로 이동했습니다.")
                    };
                    let Some(((x, y), size)) = target.zip(self.document_client_size(hwnd)) else {
                        return self.set_notice(hwnd, "현재 문서에서 검사 위치를 확인할 수 없습니다.");
                    };
                    let scale = 96.0 / dpi(hwnd) as f32;
                    let width = size.width as f32 * scale;
                    let height = size.height.saturating_sub(self.tab_height.get()) as f32 * scale;
                    let mut view = self.view.get();
                    if !view.reveal_page_point(x, y, width, height, self.preview.borrow().sheet()) {
                        return self.set_notice(hwnd, "현재 문서에서 검사 위치를 확인할 수 없습니다.");
                    }
                    self.view.set(view);
                    self.set_notice(hwnd, notice);
                    return;
                }
                if !self.preview.borrow_mut().follow_cell_audit(&checked, &report.issues[index]) {
                    return self.set_notice(hwnd, "현재 문서에서 검사 위치를 확인할 수 없습니다.");
                }
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                invalidate(hwnd);
            }
            Ok(None) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn compare_document(&self, hwnd: HWND) {
        let tab = self.active_document_tab();
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        let selected = comparison_test::PICKER_RESULT.take().map_or_else(|| file_dialog::open_document(hwnd), Ok);
        #[cfg(not(all(test, feature = "native-isolated-desktop-tests")))]
        let selected = file_dialog::open_document(hwnd);
        let path = match selected {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, "비교를 시작한 문서가 바뀌었습니다.");
        }
        let mut other = jueony_editor_native::open();
        let version = match other.open_file(path) {
            Ok(version) => version,
            Err(error) => return self.set_notice(hwnd, file_error_message(error)),
        };
        let _ = self.show_open_document_comparison(hwnd, tab, &other, version, None, None, || true);
    }

    pub(super) fn show_open_document_comparison(
        &self, hwnd: HWND, tab: Option<crate::document_tabs::DocumentTabId>,
        other: &jueony_editor_native::Jueony, version: jueony_editor_native::DocumentVersion,
        other_name: Option<&str>,
        restore_requested: Option<&Cell<bool>>,
        scope_is_current: impl FnOnce() -> bool,
    ) -> Option<jueony_editor_native::document_compare::DocumentComparison> {
        let compared = self.preview.borrow().compare_body(other, version);
        let compared = match compared {
            Ok(compared) => compared,
            Err(error) => { self.set_notice(hwnd, error.to_string()); return None; }
        };
        let (mut before, mut after) = comparison_text(&compared);
        if let Some(name) = other_name {
            after = crate::model_dialog::comparison_heading(name, &after);
        }
        let mut targets = comparison_targets(&compared);
        let visible: Vec<_> = self.preview.borrow().comparison_target_visibility(&compared,
            targets.iter().map(|(selection, _)| *selection)).collect();
        if visible.contains(&false) {
            before.push_str("\n\n이동할 위치가 확인되지 않은 병합 셀은 주소만 표시합니다.");
        }
        let mut visible = visible.into_iter();
        targets.retain(|_| visible.next() == Some(true));
        let labels: Vec<_> = targets.iter().map(|(_, label)| label.as_str()).collect();
        let index = match show_document_comparison(hwnd, &before, &after, &labels, restore_requested.is_some()) {
            Ok((_, crate::model_dialog::SavedComparisonAction::RestoreCompared)) => {
                if let Some(requested) = restore_requested {
                    requested.set(true);
                }
                return None;
            }
            Ok((Some(index), _)) => index,
            Ok((None, _)) => return scope_is_current().then_some(compared),
            Err(error) => { self.set_notice(hwnd, error.to_string()); return None; }
        };
        if self.active_document_tab() != tab || self.tsf_is_composing() || !self.drain_tsf(hwnd, false)
            || self.active_document_tab() != tab || !scope_is_current()
        {
            self.set_notice(hwnd, "비교를 시작한 문서의 위치를 확인할 수 없습니다.");
            return None;
        }
        let &(selection, _) = targets.get(index)?;
        let rect = self.preview.borrow_mut().follow_comparison(&compared, other, selection);
        let Some(bounds) = rect else {
            self.set_notice(hwnd, "현재 문서에서 비교 위치를 확인할 수 없습니다.");
            return None;
        };
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.reveal_search_match(hwnd, bounds[0].page_index, bounds);
        invalidate(hwnd);
        Some(compared)
    }
}
