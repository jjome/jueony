//! NR-23 G088·N038: 업무 반복 치환 정의 창의 ‘구역·쪽·표·개체 기록·실행’.
//!
//! 선택한 정의에 업무 기록이 없으면 명령을 고르고 값을 입력해 검토한 뒤 편집과 기록을 함께 게시한다.
//! 기록이 있으면 현재 대상과 기록 당시의 값을 대조해 검토한 뒤 편집만 적용한다.
use super::*;
use crate::preview::recipe_extension::RECIPE_EXTENSION_KINDS;
use jueony_editor_native::macro_replay::DocumentMacro;
use jueony_editor_native::macro_store::MacroDefinition;

impl WindowState {
    pub(super) fn run_recipe_extension(
        &self, hwnd: HWND, workspaces: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64,
        store: &MacroStore, definition: &MacroDefinition,
    ) -> std::result::Result<Option<&'static str>, Box<dyn std::error::Error>> {
        let saved = store.load_recording(workspace, definition.name())?;
        let tab = self.active_document_tab();
        let format = self.preview.borrow().preferred_format();
        let review = match &saved {
            Some(recipe) => self.preview.borrow().preview_recipe_extension_replay(recipe)?,
            None => {
                let Some(point) = self.body_font_popup_anchor(hwnd) else {
                    return Ok(Some("기록할 명령 목록을 열 수 없습니다."));
                };
                let labels: Vec<&str> = RECIPE_EXTENSION_KINDS.iter().map(|(_, label)| *label).collect();
                self.file_prompt.set(true);
                let picked = crate::preview::body_font_menu::choose_named_item(hwnd, point.x, point.y, &labels);
                self.file_prompt.set(false);
                let Some(index) = picked? else { return Ok(None) };
                let (kind, label) = RECIPE_EXTENSION_KINDS[index];
                // The recipe keeps the approved PNG bytes, so a later change to the file cannot alter it.
                let png = if kind.needs_png() {
                    let Some(path) = open_png(hwnd).map_err(|error| error.to_string())? else { return Ok(None) };
                    Some(crate::picture_input::read_local_background_png(&path)
                        .map_err(|_| "고정 로컬 드라이브에서 1 MiB 이하의 PNG 파일을 선택하세요.")?)
                } else {
                    None
                };
                let input = if kind.needs_input() {
                    let initial = self.preview.borrow().recipe_extension_initial(kind);
                    let Some(input) = crate::story_dialog::edit_single_line(hwnd, label, kind.prompt(), &initial)? else {
                        return Ok(None);
                    };
                    input
                } else {
                    String::new()
                };
                self.preview.borrow().preview_recipe_extension_record(kind, &input, png.as_deref())?
            }
        };
        let recording = saved.is_none();
        let (before, mut after) = review.review_text();
        if recording {
            after.push_str(&format!("\n\n업무 기록 저장 이름: {}", definition.name()));
        }
        if !crate::model_dialog::confirm_recipe_extension_macro(hwnd, &before, &after)? {
            return Ok(None);
        }
        current_macro_workspace(workspaces, workspace, revision)?;
        if tab != self.active_document_tab() || format != self.preview.borrow().preferred_format()
            || !store.list(workspace)?.contains(definition) || store.load_recording(workspace, definition.name())? != saved
            || !self.tsf.try_borrow().is_ok_and(|slot| slot.as_ref().is_none_or(|session|
                !session.lock_is_active() && session.document_change_ready()))
        {
            return Ok(Some("대상이나 기록이 바뀌었거나 입력 반영이 끝나지 않았습니다."));
        }
        let publish = recording.then_some(|recipe: &DocumentMacro| {
            store.insert_recording_for_reviewed_definition(definition, recipe)
        });
        let result = self.preview.borrow_mut().apply_recipe_extension(review, publish)
            .map_err(|_| "대상이 변경됐거나 이 명령을 적용할 수 없습니다.")?;
        if result.is_err() {
            return Ok(Some("업무 기록을 저장하지 못해 변경을 취소했습니다."));
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        Ok(Some(if recording { "승인한 명령을 적용하고 업무에 기록했습니다." } else { "업무 기록을 실행했습니다." }))
    }
}
