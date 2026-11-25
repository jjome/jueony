use super::{HWND, WindowState};
use crate::agent_review::basic_list_create::{BasicListCreateReview, BasicListCreation};

impl WindowState {
    pub(super) fn choose_basic_list_creation(
        &self, hwnd: HWND, bullet: bool,
    ) -> Result<Option<BasicListCreation>, &'static str> {
        if bullet {
            let (_, choices) = self.preview.borrow().basic_bullet_target()
                .map_err(|_| "목록이 없는 일반 본문 문단과 글머리표 정의를 확인하세요.")?;
            if choices.is_empty() {
                return Err("기본 문자가 이미 저장되어 있습니다. 문단 글머리표 메뉴를 사용하세요.");
            }
            super::window_paragraph_tabs::choose_basic_bullet(hwnd, &choices)
                .map(|choice| choice.map(BasicListCreation::Bullet))
        } else {
            if self.preview.borrow().basic_numbering_target().is_none() {
                return Err("목록이 없는 일반 본문 문단에 캐럿을 놓으세요.");
            }
            super::window_paragraph_tabs::choose_basic_numbering(hwnd)
                .map(|choice| choice.map(BasicListCreation::Numbering))
        }
    }

    pub(super) fn capture_agent_basic_list_create(
        &self, hwnd: HWND, bullet: bool,
    ) -> Result<Option<BasicListCreateReview>, String> {
        let scope = self.next_style_scope()?;
        let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        self.preview.borrow().agent_body_insert_position().map_err(|error| error.to_string())?;
        let Some(list) = self.choose_basic_list_creation(hwnd, bullet)? else { return Ok(None) };
        let preview = self.preview.borrow();
        if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
            return Err("서식을 열었을 때의 대상이 변경되었습니다.".into());
        }
        preview.prepare_basic_list_create_review(scope, list).map(Some).map_err(|error| error.to_string())
    }

    pub(super) fn review_agent_basic_list_create(&self, hwnd: HWND, target: BasicListCreateReview) {
        let staged = self.next_style_scope().and_then(|scope| {
            self.model_session.stage_basic_list_create(&self.preview.borrow(), scope, target)
        });
        self.confirm_staged_agent_review(hwnd, staged);
    }
}
