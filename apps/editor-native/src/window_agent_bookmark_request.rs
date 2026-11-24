use super::*;
use jueony_editor_native::model_runtime::{
    GenerationRequest,
    institutional_policy::check_configured_request,
};

pub(super) const BOOKMARK_PROTO_MODEL: &str = "synthetic-openai";
pub(super) const BOOKMARK_PROTO_PROMPT: &str = "현재 본문 캐럿의 점 책갈피 이름을 하나 제안하세요.";

impl WindowState {
    pub(super) fn start_bookmark_prototype(&self, hwnd: HWND) {
        let captured = self.preview.borrow().capture_agent_bookmark();
        let target = match captured {
            Ok(target) => target,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let approved = match confirm_model_request(
            hwnd, ProviderId::OpenAiResponses, Some(BOOKMARK_PROTO_MODEL), true, Some(BOOKMARK_PROTO_PROMPT),
        ) {
            Ok(Some(approved)) => approved,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = approved;
        if replacement_key.is_some() || selection.name() != BOOKMARK_PROTO_MODEL {
            return self.set_notice(hwnd, "책갈피 시험에는 합성 모델만 사용할 수 있습니다.");
        }
        let policy = window_model_agent_test::institutional_policy_fixture().flatten();
        let request = GenerationRequest { selection: &selection, prompt: &prompt, consent: Some(&consent) };
        if let Err(error) = check_configured_request(policy.as_deref().map(Path::new), &request, false, false) {
            return self.set_notice(hwnd, error.to_string());
        }
        let Some(port) = window_model_agent_test::take_openai_loopback_port() else {
            return self.set_notice(hwnd, "책갈피 시험용 로컬 연결이 없습니다.");
        };
        let key = ApiKey::new("synthetic-only".into()).expect("valid synthetic key");
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            ModelJob::spawn_bookmark_prototype(target, port, selection, prompt, consent, key).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "AI 요청 작업을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => self.set_notice(hwnd, "OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다."),
            Err(message) => self.set_notice(hwnd, message),
        }
    }
}
