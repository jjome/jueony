//! 검토 > 변경 내용 추적: the baseline taken when tracking starts and the 검토 commands that
//! show, accept or undo what changed since.

use super::*;

thread_local! {
    /// Body paragraph text when tracking started or changes were last accepted.
    static BASELINE: RefCell<Option<Vec<(jueony_editor_native::Paragraph, String)>>> = const { RefCell::new(None) };
    /// 최종본 hides the marks; the other views show them.
    static SHOW_MARKS: Cell<bool> = const { Cell::new(true) };
}

impl WindowState {
    /// Whether 변경 내용 추적 is on, for the status bar's 변경 내용 [기록 중] field.
    pub(super) fn tracking_changes(&self) -> bool {
        BASELINE.with_borrow(Option::is_some)
    }

    /// The marks to paint while tracking is on and a marked view is chosen.
    pub(super) fn tracked_change_marks(&self, preview: &Preview) -> crate::preview::ChangeMarks {
        if !SHOW_MARKS.get() {
            return Default::default();
        }
        BASELINE.with_borrow(|baseline| baseline.as_ref().map(|baseline| preview.change_marks(baseline)))
            .unwrap_or_default()
    }

    pub(super) fn toggle_track_changes(&self, hwnd: HWND) {
        let tracking = BASELINE.with_borrow(Option::is_some);
        if tracking {
            BASELINE.set(None);
            self.set_notice(hwnd, "변경 내용 추적을 끝냈습니다.");
            self.refresh_chrome();
        } else {
            let texts = self.preview.borrow().body_paragraph_texts();
            BASELINE.set(Some(texts));
            SHOW_MARKS.set(crate::hangul_chrome::review_view() != MenuCommand::ShowFinalText);
            self.set_notice(hwnd, "변경 내용 추적을 시작했습니다. 이제부터 바뀐 내용을 표시합니다.");
            self.refresh_chrome();
        }
        invalidate(hwnd);
    }

    fn tracking_or_notice(&self, hwnd: HWND) -> bool {
        let tracking = BASELINE.with_borrow(Option::is_some);
        if !tracking {
            self.set_notice(hwnd, "먼저 변경 내용 추적을 켜세요.");
        }
        tracking
    }

    /// 적용: keeps every change and continues tracking from here.
    pub(super) fn accept_tracked_changes(&self, hwnd: HWND) {
        if !self.tracking_or_notice(hwnd) {
            return;
        }
        let texts = self.preview.borrow().body_paragraph_texts();
        BASELINE.set(Some(texts));
        self.set_notice(hwnd, "변경 내용을 모두 적용했습니다.");
        invalidate(hwnd);
    }

    /// 적용 안 함: puts changed paragraphs back as they were when tracking started.
    pub(super) fn reject_tracked_changes(&self, hwnd: HWND) {
        if !self.tracking_or_notice(hwnd) || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(baseline) = BASELINE.with_borrow(Clone::clone) else { return };
        let result = self.preview.borrow_mut().reject_changes(&baseline);
        match result {
            Ok(0) => self.set_notice(hwnd, "되돌릴 변경 내용이 없습니다."),
            Ok(count) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, format!("문단 {count}개의 변경 내용을 적용하지 않았습니다."));
                self.refresh_file_view(hwnd);
            }
            Err(DocumentError::Unsupported) => self.set_notice(hwnd, "문단을 더하거나 지운 변경은 되돌릴 수 없습니다. 실행 취소를 사용하세요."),
            Err(_) => self.set_notice(hwnd, "변경 내용을 되돌릴 수 없습니다."),
        }
        invalidate(hwnd);
    }

    /// 적용 for the caret's paragraph only: its current text becomes the baseline.
    pub(super) fn accept_change_at_caret(&self, hwnd: HWND) {
        if !self.tracking_or_notice(hwnd) {
            return;
        }
        let paragraph = self.preview.borrow().caret_paragraph();
        let text = self.preview.borrow().body_paragraph_texts().into_iter().find(|(found, _)| *found == paragraph);
        let accepted = BASELINE.with_borrow_mut(|baseline| {
            let (Some(baseline), Some((_, text))) = (baseline.as_mut(), text) else { return false };
            match baseline.iter_mut().find(|(old, _)| *old == paragraph) {
                Some((_, old)) if *old != text => {
                    *old = text;
                    true
                }
                _ => false,
            }
        });
        self.set_notice(hwnd, if accepted { "현재 문단의 변경 내용을 적용했습니다." } else { "현재 문단에는 적용할 변경 내용이 없습니다." });
        invalidate(hwnd);
    }

    /// 적용 안 함 for the caret's paragraph only.
    pub(super) fn reject_change_at_caret(&self, hwnd: HWND) {
        if !self.tracking_or_notice(hwnd) || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(baseline) = BASELINE.with_borrow(Clone::clone) else { return };
        let paragraph = self.preview.borrow().caret_paragraph();
        let result = self.preview.borrow_mut().reject_paragraph_change(&baseline, paragraph);
        match result {
            Ok(true) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.set_notice(hwnd, "현재 문단의 변경 내용을 적용하지 않았습니다.");
                self.refresh_file_view(hwnd);
            }
            Ok(false) => self.set_notice(hwnd, "현재 문단에는 되돌릴 변경 내용이 없습니다."),
            Err(_) => self.set_notice(hwnd, "새로 더한 문단은 실행 취소로 되돌리세요."),
        }
        invalidate(hwnd);
    }

    /// 이전/다음 변경 내용: moves to and selects the neighbouring change.
    pub(super) fn step_tracked_change(&self, hwnd: HWND, forward: bool) {
        if !self.tracking_or_notice(hwnd) {
            return;
        }
        let Some(baseline) = BASELINE.with_borrow(Clone::clone) else { return };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let bounds = preview.select_tracked_change(&baseline, forward);
        if bounds.is_none() {
            preview.show_notice("변경 내용이 없습니다.");
        }
        self.finish_find(hwnd, preview, bounds);
    }

    /// 원본 shows the text as it was when tracking started; 최종본 hides the marks and the
    /// views with 변경 내용 show them.
    pub(super) fn show_tracked_view(&self, hwnd: HWND, view: MenuCommand) {
        // As in Hangul the view is chosen even before tracking starts; the button stays pressed.
        crate::hangul_chrome::set_review_view(view);
        self.refresh_chrome();
        let tracking = BASELINE.with_borrow(Option::is_some);
        match view {
            MenuCommand::ShowOriginalText if !tracking => SHOW_MARKS.set(false),
            MenuCommand::ShowOriginalText => {
                let text = BASELINE.with_borrow(|baseline| baseline.as_ref().map(|baseline| {
                    baseline.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join("\r\n")
                })).unwrap_or_default();
                let _ = crate::story_dialog::inspect_text(hwnd, "원본", "변경 내용 추적을 시작할 때의 본문", &text);
            }
            MenuCommand::ShowFinalText => SHOW_MARKS.set(false),
            _ => SHOW_MARKS.set(true),
        }
        invalidate(hwnd);
    }
}
