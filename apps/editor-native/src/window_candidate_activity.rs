use jueony_editor_native::model_runtime::OpenAiUsage;
use jueony_editor_native::workspaces::{
    ActivityEditOutcome, ActivityEnd, ActivityRecord, ActivityRecordScope, ActivityRunId, ActivityUsage,
    WorkspaceStore,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWLP_USERDATA, GetWindowLongPtrW, IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_YESNOCANCEL, MessageBoxW,
};
use windows::core::{PCWSTR, w};

use super::WindowState;
use crate::model_job::{CandidateEnd, CandidateRunSummary};

pub(super) struct CandidateActivity {
    scope: ActivityRecordScope,
    run: ActivityRunId,
    worker: usize,
    review: Option<usize>,
    tab: u64,
    version: jueony_editor_native::DocumentVersion,
}

impl CandidateActivity {
    pub(super) fn capture(
        scope: ActivityRecordScope, worker: usize, tab: u64, version: jueony_editor_native::DocumentVersion,
    ) -> Option<Self> {
        Some(Self { scope, run: ActivityRunId::new().ok()?, worker, review: None, tab, version })
    }
}

impl WindowState {
    pub(super) fn candidate_activity_review(&self) -> Option<usize> {
        self.candidate_activity.borrow().as_ref()?.review
    }

    pub(super) fn bind_candidate_activity_review(&self, worker: usize, review: usize) {
        if let Some(activity) = self.candidate_activity.borrow_mut().as_mut().filter(|item| item.worker == worker) {
            activity.review = Some(review);
        }
    }

    pub(super) fn finish_candidate_activity(
        &self, hwnd: HWND, worker: Option<usize>, review: Option<usize>, edit: ActivityEditOutcome,
    ) {
        let activity = {
            let mut slot = self.candidate_activity.borrow_mut();
            if !slot.as_ref().is_some_and(|item| match review {
                Some(id) => item.review == Some(id),
                None => item.review.is_none() && Some(item.worker) == worker,
            }) {
                return;
            }
            slot.take().unwrap()
        };
        let current_version = self.preview.borrow().document_version();
        if (edit != ActivityEditOutcome::Applied && current_version != activity.version)
            || !self.owns_activity_target(hwnd, activity.tab, current_version)
        {
            return;
        }
        let Some(summary) = self.model_session.candidate_summary(activity.worker) else { return };
        let Some(record) = record_for(activity.run, summary, edit) else { return };
        let Ok(mut store) = WorkspaceStore::open(activity.scope.directory()) else { return };
        let tab = activity.tab;
        let Ok(review) = activity.scope.review(&store, record) else { return };
        if self.file_prompt.replace(true) {
            return;
        }
        let accepted = confirm_record(hwnd, review.record());
        self.file_prompt.set(false);
        if !self.owns_activity_target(hwnd, tab, current_version) {
            return;
        }
        if !accepted {
            if edit == ActivityEditOutcome::Applied {
                self.set_notice(hwnd, "AI 편집을 적용했습니다. 실행 요약 저장을 취소했습니다.");
            }
            return;
        }
        let saved = match review.verify_current(&store) {
            Ok(()) => store.append_approved_activity(review.approve()),
            Err(error) if edit == ActivityEditOutcome::Applied => Err(error),
            // A stale approval never reached append. Preserve the existing edit outcome.
            Err(_) => return,
        };
        if let Err(error) = saved {
            let status = if edit == ActivityEditOutcome::Applied {
                "AI 편집을 적용했습니다. 실행 요약을 저장하지 못했습니다."
            } else {
                "실행 요약을 저장하지 못했습니다."
            };
            self.set_notice(hwnd, format!("{status} {error}"));
        }
    }

    fn owns_activity_target(
        &self, hwnd: HWND, tab: u64, version: jueony_editor_native::DocumentVersion,
    ) -> bool {
        (unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) }) == self as *const Self as isize
            && self.active_document_tab().map(|id| id.get()) == Some(tab)
            && !self.model_session.has_request() && !self.model_session.has_review()
            && self.preview.borrow().is_current_version(version)
    }
}

fn record_for(run: ActivityRunId, summary: CandidateRunSummary, edit: ActivityEditOutcome) -> Option<ActivityRecord> {
    let end = match summary.end? {
        CandidateEnd::Ready => ActivityEnd::Completed,
        CandidateEnd::Converged => ActivityEnd::Converged,
        CandidateEnd::Cancelled => ActivityEnd::Cancelled,
        CandidateEnd::TimeLimit => ActivityEnd::TimeLimit,
        CandidateEnd::InputLimit => ActivityEnd::InputLimit,
        CandidateEnd::InvalidResponse => ActivityEnd::InvalidResponse,
        CandidateEnd::RequestFailed => ActivityEnd::RequestFailed,
        CandidateEnd::Stale => return None,
    };
    if summary.calls.is_empty() && end != ActivityEnd::Cancelled {
        return None;
    }
    Some(ActivityRecord { run, limit: summary.limit.try_into().ok()?, edit, end,
        calls: summary.calls.into_iter().map(|usage| match usage {
            None => ActivityUsage::Unconfirmed,
            Some(OpenAiUsage::Missing) => ActivityUsage::Missing,
            Some(OpenAiUsage::Malformed) => ActivityUsage::Malformed,
            Some(OpenAiUsage::Reported { input_tokens, output_tokens }) => ActivityUsage::Reported { input_tokens, output_tokens },
        }).collect(),
    })
}

fn confirm_record(hwnd: HWND, record: &ActivityRecord) -> bool {
    let end = match record.end {
        ActivityEnd::Completed => "후보 생성 완료",
        ActivityEnd::Converged => "후보 생성 수렴",
        ActivityEnd::Cancelled => "요청 취소",
        ActivityEnd::InputLimit => "입력 한도",
        ActivityEnd::TimeLimit => "시간 한도",
        ActivityEnd::InvalidResponse => "응답 검증 실패",
        ActivityEnd::RequestFailed => "요청 실패",
        ActivityEnd::Stale => return false,
    };
    let edit = match record.edit {
        ActivityEditOutcome::NotApplied => "편집 미적용",
        ActivityEditOutcome::Applied => "편집 적용 완료",
        ActivityEditOutcome::Failed => "편집 적용 실패",
    };
    let mut message = format!("현재 업무 채팅에 실행 요약을 저장할까요?\n{end} · {edit}\n시작한 요청 {}/{}회",
        record.calls.len(), record.limit);
    for (index, usage) in record.calls.iter().enumerate() {
        let usage = match usage {
            ActivityUsage::Unconfirmed => "사용량 미확인".into(),
            ActivityUsage::Missing => "사용량 미보고".into(),
            ActivityUsage::Malformed => "사용량 형식 오류".into(),
            ActivityUsage::Reported { input_tokens, output_tokens } =>
                format!("공급자 보고 입력 {input_tokens} · 출력 {output_tokens} 토큰"),
        };
        message.push_str(&format!("\n{}회 · {usage}", index + 1));
    }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(answer) = TEST_RECORD_DECISION.with_borrow_mut(|slot| slot.as_mut().map(|answer| answer(record, &message))) {
        return answer;
    }
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    (unsafe {
        MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("실행 요약 저장"),
            MB_YESNOCANCEL | MB_DEFBUTTON2 | MB_ICONINFORMATION)
    }) == IDYES
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static TEST_RECORD_DECISION: std::cell::RefCell<Option<Box<dyn FnMut(&ActivityRecord, &str) -> bool>>> =
        std::cell::RefCell::new(None);
}
