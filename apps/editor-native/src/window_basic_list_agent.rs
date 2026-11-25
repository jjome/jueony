use super::{HWND, ModelCommand, WindowState};
use jueony_editor_native::ParagraphNumbering;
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

    fn choose_stored_list_change(&self, hwnd: HWND) -> Result<Option<BasicListCreation>, &'static str> {
        let (numbering, bullet, numbers, bullets) = {
            let preview = self.preview.borrow();
            let numbering = preview.current_paragraph_numbering().ok();
            let bullet = preview.bullet_target().ok();
            if numbering.is_none() && bullet.is_none() {
                return Err("지원하는 일반 본문 번호 또는 문자 글머리표를 확인하세요.");
            }
            let numbers = if numbering.is_some() {
                preview.stored_numbering_choices().map_err(|_| "저장된 번호 정의를 읽을 수 없습니다.")?
            } else {
                Vec::new()
            };
            let bullets = if let Some((version, _, _)) = bullet {
                preview.bullet_choices(version).map_err(|_| "저장된 글머리표를 읽을 수 없습니다.")?
            } else {
                Vec::new()
            };
            (numbering.and_then(|(_, _, current, _)| current), bullet.and_then(|(_, _, current)| current), numbers, bullets)
        };
        let number_ids = numbers.iter().map(u16::to_string).collect::<Vec<_>>().join(", ");
        let bullet_ids = bullets.iter().filter(|(id, _)| *id != 0)
            .map(|(id, name)| format!("{id} {name}")).collect::<Vec<_>>().join(", ");
        let label = format!("번호 ID:수준(1–7) [{number_ids}] / 글머리표 *ID [{bullet_ids}] / 해제 0");
        let initial = numbering.map(|value| format!("{}:{}", value.definition_id, value.level + 1))
            .or_else(|| bullet.map(|id| format!("*{id}"))).unwrap_or_default();
        let input = crate::story_dialog::edit_single_line(hwnd, "저장된 문단 목록 설정", &label, &initial)
            .map_err(|_| "저장된 문단 목록 설정 창을 열 수 없습니다.")?;
        let Some(input) = input else { return Ok(None) };
        let input = input.trim();
        let edit = if input == "0" {
            if numbering.is_some() { Some(BasicListCreation::StoredNumbering(None)) }
            else { bullet.map(|_| BasicListCreation::StoredBullet(None)) }
        } else if let Some(id) = input.strip_prefix('*') {
            id.trim().parse::<u16>().ok().filter(|id| *id != 0 && bullets.iter().any(|(entry, _)| entry == id))
                .map(|id| BasicListCreation::StoredBullet(Some(id)))
        } else {
            super::window_paragraph_tabs::parse_numbering_clone_choice(input, &numbers)
                .map(|(definition_id, level)| BasicListCreation::StoredNumbering(Some(ParagraphNumbering { definition_id, level })))
        };
        edit.map(Some).ok_or("현재 문단과 호환되는 저장된 정의 또는 해제를 선택하세요.")
    }

    pub(super) fn capture_agent_basic_list_edit(
        &self, hwnd: HWND, command: ModelCommand,
    ) -> Result<Option<BasicListCreateReview>, String> {
        let scope = self.next_style_scope()?;
        let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
        self.preview.borrow().agent_body_insert_position().map_err(|error| error.to_string())?;
        let list = match command {
            ModelCommand::BasicListCreate { bullet } => self.choose_basic_list_creation(hwnd, bullet)?,
            ModelCommand::ChangeStoredList => self.choose_stored_list_change(hwnd)?,
            _ => return Err("지원하지 않는 목록 명령입니다.".into()),
        };
        let Some(list) = list else { return Ok(None) };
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
