use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, FileError, PageLength, ParagraphNumbering, ParagraphTabStop, ParagraphTabs,
    view_preferences::DocumentContentFingerprint};
use std::path::PathBuf;

use crate::{document_tabs::DocumentTabId, preview::BodyFormattingTarget};

use super::{HWND, Preview, ProfileArea, WindowState, WorkspaceId};

const ALIGNMENTS: [&str; 4] = ["왼쪽", "오른쪽", "가운데", "소수점"];

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_nested_tabs_test.rs"]
mod nested_tabs_test;

pub(super) fn parse_numbering_clone_choice(input: &str, sources: &[u16]) -> Option<(u16, u8)> {
    let (source, level) = input.split_once(':')?;
    let source = source.trim().parse::<u16>().ok()?;
    let level = level.trim().parse::<u8>().ok()?;
    (sources.contains(&source) && (1..=7).contains(&level)).then(|| (source, level - 1))
}

pub(super) struct FormattingTarget {
    body: BodyFormattingTarget,
    tab: Option<DocumentTabId>,
    workspace: Option<(Option<WorkspaceId>, u64)>,
    source: Option<(PathBuf, DocumentContentFingerprint)>,
}

fn formatting_source(preview: &Preview) -> Result<Option<(PathBuf, DocumentContentFingerprint)>, FileError> {
    match preview.view_source() {
        Ok(source) => Ok(Some(source)),
        Err(FileError::NoFileBinding) => Ok(None),
        Err(error) => Err(error),
    }
}

impl WindowState {
    pub(super) fn review_local_paragraph_decoration(&self, hwnd: HWND, border: bool) {
        if self.file_prompt.replace(true) {
            return;
        }
        use crate::agent_review::paragraph_decoration::ParagraphDecoration;
        let kind = if border { ParagraphDecoration::Border } else { ParagraphDecoration::Background };
        self.cancel_text_drag(hwnd);
        let staged = (|| {
            if !self.close_find_dialog() || !self.drain_tsf(hwnd, false) || self.tsf_is_composing() {
                return Err("한글 입력 조합이나 열린 대화상자를 마친 뒤 검토하세요.".to_owned());
            }
            if self.model_session.has_request() || self.model_session.has_review() {
                return Err("이미 진행 중인 AI 요청이 있습니다.".to_owned());
            }
            let scope = self.next_style_scope()?;
            let target = self.capture_formatting_target(hwnd).ok_or("현재 서식 대상을 확인할 수 없습니다.")?;
            let old = {
                let preview = self.preview.borrow();
                preview.agent_body_insert_position().map_err(|error| error.to_string())?;
                preview.paragraph_decoration_target(border).map_err(|_| "지원하는 일반 본문 문단의 테두리·배경을 확인하세요.")?.1
            };
            let initial = old.map_or_else(String::new, |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
            let input = crate::story_dialog::edit_single_line(
                hwnd, if border { "문단 실선 테두리 검토" } else { "문단 단색 배경 검토" }, "색상 (#RRGGBB)", &initial,
            ).map_err(|error| error.to_string())?;
            let Some(input) = input else { return Ok(None) };
            let Ok(Some(color)) = super::parse_solid_background(&input) else {
                return Err("색상을 #RRGGBB 형식으로 입력하세요.".to_owned());
            };
            let preview = self.preview.borrow();
            if !self.formatting_target_matches(&preview, &target) || scope != self.next_style_scope()? {
                return Err("서식을 열었을 때의 대상이 변경되었습니다.".to_owned());
            }
            self.model_session.prepare_paragraph_decoration(&preview, scope, kind, color).map(Some)
        })();
        match staged {
            Ok(Some(review)) => self.confirm_staged_agent_review(hwnd, Ok(review)),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
        self.file_prompt.set(false);
        self.tsf_update(hwnd);
    }

    pub(super) fn change_paragraph_decoration(&self, hwnd: HWND, border: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let target = self.preview.borrow().paragraph_decoration_target(border);
        let Ok((paragraph, color)) = target else {
            return self.set_notice(hwnd, "복합 테두리·배경이 없는 일반 본문 문단을 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let initial = color.map_or_else(String::new, |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
        self.file_prompt.set(true);
        let title = if border { "문단 실선 테두리" } else { "문단 단색 배경" };
        let edited = crate::story_dialog::edit_single_line(hwnd, title, "색상 (#RRGGBB)", &initial);
        self.file_prompt.set(false);
        let input = match edited {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 서식 창을 열 수 없습니다."),
        };
        let Ok(Some(color)) = super::parse_solid_background(&input) else {
            return self.set_notice(hwnd, "색상을 #RRGGBB 형식으로 입력하세요.");
        };
        self.run_formatting_edit(hwnd, scope, |preview| {
            if preview.set_paragraph_decoration(paragraph, color, border).is_err() {
                preview.show_notice("현재 문단에 서식을 적용할 수 없습니다.");
            }
        });
    }

    pub(super) fn create_basic_bullet(&self, hwnd: HWND) {

        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let target = self.preview.borrow().basic_bullet_target();
        let Ok((paragraph, available)) = target else {
            return self.set_notice(hwnd, "목록이 없는 일반 본문 문단과 글머리표 정의를 확인하세요.");
        };
        if available.is_empty() {
            return self.set_notice(hwnd, "기본 문자가 이미 저장되어 있습니다. 문단 글머리표 메뉴를 사용하세요.");
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let chosen = choose_basic_bullet(hwnd, &available);
        self.file_prompt.set(false);
        match chosen {
            Ok(Some(character)) => self.run_formatting_edit(hwnd, scope, |preview| {
                match preview.create_basic_bullet(paragraph, character) {
                    Ok(()) => preview.show_notice("새 기본 글머리표를 현재 문단에 적용했습니다."),
                    Err(_) => preview.show_notice("현재 문단에 새 기본 글머리표를 만들 수 없습니다."),
                }
            }),
            Ok(None) => {}
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn clone_basic_numbering(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let target = self.preview.borrow().basic_numbering_target();
        let Some(paragraph) = target else {
            return self.set_notice(hwnd, "목록이 없는 일반 본문 문단을 확인하세요.");
        };
        let sources = self.preview.borrow().cloneable_basic_numberings();
        let Ok(sources) = sources else {
            return self.set_notice(hwnd, "저장된 번호 모양을 읽을 수 없습니다.");
        };
        let Some(first) = sources.first() else {
            return self.set_notice(hwnd, "복제할 수 있는 기본 십진 번호 모양이 없습니다.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let ids = sources.iter().map(u16::to_string).collect::<Vec<_>>().join(", ");
        let label = format!("원본 번호 ID:수준 (1–7) · 복제 가능한 ID {ids}");
        self.file_prompt.set(true);
        let edited = crate::story_dialog::edit_single_line(
            hwnd, "기본 문단 번호 모양 복제", &label, &format!("{first}:1"),
        );
        self.file_prompt.set(false);
        let input = match edited {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 번호 모양 복제 창을 열 수 없습니다."),
        };
        let Some((source, level)) = parse_numbering_clone_choice(&input, &sources) else {
            return self.set_notice(hwnd, "복제 가능한 번호 ID와 수준을 확인하세요.");
        };
        self.run_formatting_edit(hwnd, scope, |preview| match preview.clone_basic_numbering(paragraph, source, level) {
            Ok(()) => preview.show_notice("번호 모양 사본을 현재 문단에 적용했습니다."),
            Err(_) => preview.show_notice("현재 문단에 번호 모양을 복제할 수 없습니다."),
        });
    }

    pub(super) fn create_basic_numbering(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let target = self.preview.borrow().basic_numbering_target();
        let Some(paragraph) = target else {
            return self.set_notice(hwnd, "목록이 없는 일반 본문 문단과 번호 정의를 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let edited = choose_basic_numbering(hwnd);
        self.file_prompt.set(false);
        let numbering = match edited {
            Ok(Some(numbering)) => numbering,
            Ok(None) => return,
            Err(message) => return self.set_notice(hwnd, message),
        };
        self.run_formatting_edit(hwnd, scope, |preview| match preview.create_basic_numbering(paragraph, numbering) {
            Ok(()) => preview.show_notice("새 번호를 현재 문단에 적용했습니다."),
            Err(_) => preview.show_notice("현재 문단에 새 기본 번호를 만들 수 없습니다."),
        });
    }

    /// 개요 적용/해제 (`step` 0, Ctrl+Insert) and 한 수준 감소/증가 (`step` 1 / -1, Ctrl+Num + / -) on
    /// the caret's paragraph. As in Hangul, the level keys step a 문단 번호 as well as an 개요, and
    /// 개요 적용 takes the place of a number or bullet.
    pub(super) fn step_paragraph_outline(&self, hwnd: HWND, step: i8) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.borrow().story_format_target().is_some() {
            return self.step_story_outline(hwnd, step);
        }
        let numbered = self.preview.borrow().current_paragraph_numbering().is_ok_and(|(_, _, numbering, _)| numbering.is_some());
        if step != 0 && numbered {
            let Some(scope) = self.capture_formatting_target(hwnd) else { return };
            let outcome = std::cell::Cell::new(None);
            self.run_formatting_edit(hwnd, scope, |preview| outcome.set(Some(preview.step_body_numbering_level(step))));
            return match outcome.take() {
                Some(Ok(Some(level))) => self.set_notice(hwnd, &format!("문단 번호 {} 수준으로 바꿨습니다.", level + 1)),
                Some(Ok(None)) | Some(Err(jueony_editor_native::DocumentError::InvalidRange)) => self.set_notice(hwnd, "더 바꿀 문단 번호 수준이 없습니다."),
                Some(Err(_)) => self.set_notice(hwnd, "현재 문단의 번호 수준을 바꿀 수 없습니다."),
                None => self.set_notice(hwnd, "서식을 바꿀 대상이 달라졌습니다. 다시 시도하세요."),
            };
        }
        let target = self.preview.borrow().current_paragraph_outline();
        let Ok((paragraph, outline)) = target else {
            return self.set_notice(hwnd, "유효한 구역 개요 정의를 가진 일반 본문 문단을 확인하세요.");
        };
        // Hangul 2024 steps 개요 to the tenth level when the definition stores ten.
        let level = match crate::preview::stepped_outline_level(outline, step) {
            Ok(level) => level,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let outcome = std::cell::Cell::new(None);
        let styled = crate::phrases::preference(crate::phrases::OUTLINE_STYLE);
        self.run_formatting_edit(hwnd, scope, |preview| {
            // One edit, as in Hangul: 개요 replaces a number or bullet, and takes its "개요 N" style.
            outcome.set(Some(preview.set_body_outline(paragraph, level, styled)));
        });
        match (outcome.take(), level) {
            (Some(Ok(())), Some(level)) => self.set_notice(hwnd, &format!("개요 {} 수준으로 바꿨습니다.", level + 1)),
            (Some(Ok(())), None) => self.set_notice(hwnd, "개요를 해제했습니다."),
            (Some(Err(_)), _) => self.set_notice(hwnd, "현재 문단의 개요 수준을 바꿀 수 없습니다."),
            (None, _) => self.set_notice(hwnd, "서식을 바꿀 대상이 달라졌습니다. 다시 시도하세요."),
        }
    }

    /// 문단 번호 적용/해제 (Ctrl+Shift+Insert) and 글머리표 적용/해제 (Ctrl+Shift+Delete), straight away
    /// as in Hangul: the caret's paragraph, or each paragraph of the block.
    pub(super) fn toggle_paragraph_list(&self, hwnd: HWND, list: crate::preview::BodyList) {
        use crate::preview::{BodyList, ListToggled};
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let outcome = std::cell::Cell::new(None);
        self.run_formatting_edit(hwnd, scope, |preview| outcome.set(Some(preview.toggle_body_list(list))));
        let name = if list == BodyList::Numbering { "문단 번호" } else { "글머리표" };
        match outcome.take() {
            Some(Ok(ListToggled::On)) => self.set_notice(hwnd, &format!("{name}를 적용했습니다.")),
            Some(Ok(ListToggled::Off)) => self.set_notice(hwnd, &format!("{name}를 해제했습니다.")),
            Some(Err(_)) => self.set_notice(hwnd, &format!("이 위치에는 {name}를 적용할 수 없습니다. 본문 문단에 커서를 놓으세요.")),
            None => self.set_notice(hwnd, "서식을 바꿀 대상이 달라졌습니다. 다시 시도하세요."),
        }
    }

    /// 문단 번호 새 번호로 시작 (Alt+Shift+Insert): the caret's paragraph starts its list again at 1.
    pub(super) fn restart_paragraph_numbering(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let outcome = std::cell::Cell::new(None);
        self.run_formatting_edit(hwnd, scope, |preview| outcome.set(Some(preview.restart_body_numbering())));
        match outcome.take() {
            Some(Ok(())) => self.set_notice(hwnd, "문단 번호를 1부터 새로 시작합니다."),
            Some(Err(_)) => self.set_notice(hwnd, "이 위치에서는 문단 번호를 새로 시작할 수 없습니다. 본문 문단에 커서를 놓으세요."),
            None => self.set_notice(hwnd, "서식을 바꿀 대상이 달라졌습니다. 다시 시도하세요."),
        }
    }

    pub(super) fn change_paragraph_outline(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let target = self.preview.borrow().current_paragraph_outline();
        let Ok((paragraph, outline)) = target else {
            return self.set_notice(hwnd, "유효한 구역 개요 정의를 가진 일반 본문 문단을 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let initial = outline.level.map_or(0, |level| level + 1).to_string();
        let levels: Vec<_> = (0..10).filter(|&level| outline.supports_level(level))
            .map(|level| (level + 1).to_string()).collect();
        let label = format!("구역 개요 {} · 지원 수준 {} · 해제 0", outline.definition_id, levels.join(", "));
        self.file_prompt.set(true);
        let edited = crate::story_dialog::edit_single_line(hwnd, "문단 개요 수준", &label, &initial);
        self.file_prompt.set(false);
        let value = match edited {
            Ok(Some(value)) => value,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 개요 수준 창을 열 수 없습니다."),
        };
        let level = match value.trim().parse::<u8>() {
            Ok(0) => None,
            Ok(level) if outline.supports_level(level - 1) => Some(level - 1),
            _ => return self.set_notice(hwnd, "저장된 구역 개요 정의의 지원 수준을 입력하세요."),
        };
        self.run_formatting_edit(hwnd, scope, |preview| {
            if preview.apply_paragraph_outline(paragraph, level).is_err() {
                preview.show_notice("현재 문단의 개요 수준을 바꿀 수 없습니다.");
            }
        });
    }

    pub(super) fn exchange_paragraph_outline_binding(&self, hwnd: HWND, export: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let (version, paragraph, outline) = {
            let preview = self.preview.borrow();
            let Some((version, _)) = preview.page_with_version() else { return };
            let Ok((paragraph, outline)) = preview.current_paragraph_outline() else {
                drop(preview);
                return self.set_notice(hwnd, "유효한 구역 개요 정의를 가진 일반 본문 문단을 확인하세요.");
            };
            (version, paragraph, outline)
        };
        if export && outline.level.is_none() {
            return self.set_notice(hwnd, "내보낼 문단의 개요 수준을 먼저 지정하세요.");
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        self.file_prompt.set(true);
        let selected = if export {
            crate::file_dialog::save_paragraph_outline_binding(hwnd)
        } else {
            crate::file_dialog::open_paragraph_outline_binding(hwnd)
        };
        self.file_prompt.set(false);
        let path = match selected {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 개요 연결 JSON 파일을 확인하세요."),
        };
        if !export {
            self.run_formatting_edit(hwnd, scope, |preview| {
                let notice = match preview.import_paragraph_outline_binding(version, paragraph, &path) {
                    Ok(()) => "현재 문단에 개요 연결을 적용했습니다.",
                    Err(jueony_editor_native::DocumentError::StaleVersion) => "개요 연결을 열었을 때의 대상이 변경되었습니다.",
                    Err(_) => "JSON에 기록된 개요 정의와 현재 구역 개요 정의가 정확히 일치하는지 확인하세요.",
                };
                preview.show_notice(notice);
            });
            return;
        }
        if self.tsf_is_composing() || !self.formatting_target_matches(&self.preview.borrow(), &scope) {
            return self.set_notice(hwnd, "개요 연결을 열었을 때의 대상이 변경되었습니다.");
        }
        let result = self.document_file_session().publish_paragraph_outline_binding(&path, version, paragraph);
        let notice = match result {
            Ok(()) => "현재 문단의 개요 연결을 JSON 파일로 저장했습니다.",
            Err(jueony_editor_native::FileError::Document(jueony_editor_native::DocumentError::Unsupported)) =>
                "현재 문단과 구역에 저장된 개요 연결을 확인하세요.",
            Err(error) => super::file_error_message(error),
        };
        self.set_notice(hwnd, notice);
    }

    pub(super) fn formatting_workspace(&self) -> Result<Option<(Option<WorkspaceId>, u64)>, Box<dyn std::error::Error>> {
        let profile = self.view_profile.borrow();
        let Some(profile) = profile.as_ref() else { return Ok(None) };
        let Some(directory) = profile.with_area(ProfileArea::Workspaces).existing()? else { return Ok(None) };
        let store = crate::workspace_session::WorkspaceSession::store_at(&directory)?;
        let state = store.state();
        Ok(Some((state.active_workspace(), state.revision())))
    }

    pub(super) fn capture_formatting_target(&self, hwnd: HWND) -> Option<FormattingTarget> {
        match self.formatting_workspace() {
            Ok(workspace) => {
                let preview = self.preview.borrow();
                let Ok(source) = formatting_source(&preview) else {
                    drop(preview);
                    self.set_notice(hwnd, "원본 파일을 확인할 수 없습니다. 파일을 다시 연 뒤 서식을 변경하세요.");
                    return None;
                };
                Some(FormattingTarget {
                    body: preview.body_formatting_target(),
                    tab: self.active_document_tab(),
                    workspace,
                    source,
                })
            }
            Err(_) => {
                self.set_notice(hwnd, "현재 업무 상태를 확인할 수 없습니다.");
                None
            }
        }
    }

    pub(super) fn formatting_target_matches(&self, preview: &Preview, target: &FormattingTarget) -> bool {
        self.active_document_tab() == target.tab
            && preview.matches_body_formatting_target(&target.body)
            && self.formatting_workspace().is_ok_and(|workspace| workspace == target.workspace)
            && formatting_source(preview).is_ok_and(|source| source == target.source)
    }

    pub(super) fn run_formatting_edit(
        &self, hwnd: HWND, target: FormattingTarget, edit: impl FnOnce(&mut Preview),
    ) {
        self.run_edit_key(hwnd, |preview| {
            if self.formatting_target_matches(preview, &target) {
                edit(preview);
            } else {
                preview.show_notice("서식을 열었을 때의 대상이 변경되었습니다.");
            }
        });
    }

    /// Hangul's 글머리표 및 문단 번호 opened on its 글머리표 tab.
    pub(super) fn open_bullet_gallery(&self, hwnd: HWND) {
        self.open_number_bullet_dialog(hwnd, crate::bullet_dialog::Tab::Bullet);
    }

    /// Hangul's 글머리표 및 문단 번호 on `tab`: the paragraph's bullet or numbering from a grid.
    /// 문단 번호 모양 (Ctrl+K,N) opens it on 문단 번호.
    pub(super) fn open_number_bullet_dialog(&self, hwnd: HWND, tab: crate::bullet_dialog::Tab) {
        use crate::bullet_dialog::{Bullet, Choice, Number};
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        // 문단 번호: (없음), the basic patterns the paragraph can start, the document's numberings.
        let numbering = self.preview.borrow().current_paragraph_numbering();
        let (numbers, current_number) = {
            let preview = self.preview.borrow();
            let version = preview.document_version();
            let new: &[_] = if preview.basic_numbering_target().is_some() { &crate::bullet_dialog::NEW_PATTERNS } else { &[] };
            let current = match preview.format_look().map(|look| look.head) {
                Ok(jueony_editor_native::text_format::ParagraphHead::Number(id, _)) => Some(id),
                _ => None,
            };
            let numbers = crate::bullet_dialog::number_grid(&preview.numbering_previews(version), new, current);
            let current = numbers.iter().position(|cell| matches!(cell, Number::Existing(id, _) if Some(*id) == current)).unwrap_or(0);
            (numbers, current)
        };
        let target = self.preview.borrow().bullet_target();
        // Without a paragraph that takes a bullet the grid still opens, showing (없음) only.
        let (cells, current) = match &target {
            Ok((version, paragraph, current)) => {
                let preview = self.preview.borrow();
                let existing = preview.bullet_declarations(*version).unwrap_or_default();
                let new = preview.editor_new_bullets(*version, *paragraph);
                let cells = crate::bullet_dialog::cells(&existing, &new);
                let at = current.and_then(|id| cells.iter().position(|cell| matches!(cell, Bullet::Existing(known, _) if *known == id))).unwrap_or(0);
                (cells, at)
            }
            // A cell, text box, 머리말/꼬리말 or note: every bullet the document has and the basic ones.
            Err(_) => {
                let preview = self.preview.borrow();
                let existing = preview.bullet_declarations(preview.document_version()).unwrap_or_default();
                let new: Vec<char> = ['●', '○', '■', '□', '◆', '◇', '▶', '▷', '★', '☆', '※', '✓'].into_iter()
                    .filter(|mark| existing.iter().all(|(_, known)| known != mark)).collect();
                let cells = crate::bullet_dialog::cells(&existing, &new);
                let current = preview.format_look().ok().and_then(|look| match look.head {
                    jueony_editor_native::text_format::ParagraphHead::Bullet(id) => Some(id),
                    _ => None,
                });
                let at = cells.iter().position(|cell| matches!(cell, Bullet::Existing(id, _) if Some(*id) == current)).unwrap_or(0);
                (cells, at)
            }
        };
        let (pictures, current_picture) = {
            let preview = self.preview.borrow();
            let current = preview.format_look().ok().and_then(|look| match look.head {
                jueony_editor_native::text_format::ParagraphHead::Bullet(id) => Some(id),
                _ => None,
            });
            (preview.picture_bullets(), current)
        };
        let scope = self.capture_formatting_target(hwnd);
        self.file_prompt.set(true);
        let choice = crate::bullet_dialog::choose(hwnd, tab, cells, current, numbers, current_number, &pictures, current_picture);
        self.file_prompt.set(false);
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd)) };
        use jueony_editor_native::text_format::{NewList, NumberingSpec, ParagraphHead};
        let story = self.preview.borrow().story_format_target().is_some();
        match choice {
            Some(Choice::Picture(id)) => self.put_paragraph_list(hwnd, Ok(id.map_or(ParagraphHead::None, ParagraphHead::Bullet))),
            Some(Choice::Define(crate::bullet_dialog::Tab::Bullet, _)) => self.define_bullet(hwnd),
            Some(Choice::Define(crate::bullet_dialog::Tab::Picture, _)) => self.define_picture_bullet(hwnd),
            Some(Choice::Define(crate::bullet_dialog::Tab::Numbering, cell)) => {
                let spec = match cell {
                    Some(Number::Existing(id, _)) => self.preview.borrow().numbering_spec(id),
                    Some(Number::Scheme(spec)) => Some(spec),
                    _ => None,
                };
                let plain = || crate::outline_number_dialog::engine_levels(0).map(|levels| NumberingSpec {
                    levels: levels.map(|(text, code)| (text.to_owned(), code)), start: 1,
                });
                if let Some(spec) = spec.or_else(plain) {
                    self.define_numbering(hwnd, spec);
                }
            }
            Some(Choice::Number(Number::Scheme(spec), start)) => {
                self.put_paragraph_list(hwnd, Err(NewList::Numbering { spec: NumberingSpec { start, ..spec }, level: 0 }));
            }
            Some(Choice::Number(number @ (Number::None | Number::Existing(..)), _)) if story => {
                let level = match self.preview.borrow().format_look().map(|look| look.head) {
                    Ok(ParagraphHead::Number(_, level)) => level,
                    _ => 0,
                };
                self.put_paragraph_list(hwnd, Ok(match number {
                    Number::Existing(id, _) => ParagraphHead::Number(id, level),
                    _ => ParagraphHead::None,
                }));
            }
            Some(Choice::Bullet(bullet)) if story || target.is_err() => self.put_paragraph_list(hwnd, match bullet {
                Bullet::None => Ok(ParagraphHead::None),
                Bullet::Existing(id, _) => Ok(ParagraphHead::Bullet(id)),
                Bullet::New(character) => Err(NewList::Bullet(character)),
            }),
            Some(Choice::Number(number, start)) => {
                let Some(scope) = scope else {
                    return self.set_notice(hwnd, "문단 번호를 넣을 일반 본문 문단에 커서를 놓으세요.");
                };
                match number {
                    Number::New(pattern) => {
                        let Some(paragraph) = self.preview.borrow().basic_numbering_target() else {
                            return self.set_notice(hwnd, "목록이 없는 일반 본문 문단에서 새 번호 목록을 시작하세요.");
                        };
                        let plan = jueony_editor_native::BasicNumbering { pattern, level: 0, start };
                        self.run_formatting_edit(hwnd, scope, |preview| {
                            if preview.create_basic_numbering(paragraph, plan).is_err() {
                                preview.show_notice("현재 문단에 새 번호 목록을 만들 수 없습니다.");
                            }
                        });
                    }
                    Number::None | Number::Existing(..) | Number::Scheme(_) => {
                        let Ok((version, paragraph, current, _)) = numbering else {
                            return self.set_notice(hwnd, "문단 번호를 넣을 일반 본문 문단에 커서를 놓으세요.");
                        };
                        let wanted = match number {
                            Number::Existing(id, _) => Some(ParagraphNumbering {
                                definition_id: id,
                                // A paragraph keeps its level when it moves to another numbering.
                                level: current.map_or(0, |current| current.level),
                            }),
                            _ => None,
                        };
                        if wanted == current {
                            return;
                        }
                        self.run_formatting_edit(hwnd, scope, |preview| {
                            if preview.apply_paragraph_numbering(version, paragraph, wanted).is_err() {
                                preview.show_notice("현재 문단에 번호를 적용할 수 없습니다.");
                            }
                        });
                    }
                }
            }
            Some(Choice::Bullet(bullet)) => {
                let (Ok((version, paragraph, current)), Some(scope)) = (target, scope) else {
                    return self.set_notice(hwnd, "글머리표를 넣을 일반 본문 문단에 커서를 놓으세요.");
                };
                match bullet {
                    Bullet::None if current.is_none() => {}
                    Bullet::Existing(id, _) if current == Some(id) => {}
                    Bullet::None | Bullet::Existing(..) => {
                        let id = if let Bullet::Existing(id, _) = bullet { Some(id) } else { None };
                        self.run_formatting_edit(hwnd, scope, |preview| {
                            if preview.apply_bullet(version, paragraph, id).is_err() {
                                preview.show_notice("현재 문단에 글머리표를 적용할 수 없습니다.");
                            }
                        });
                    }
                    Bullet::New(character) => self.run_formatting_edit(hwnd, scope, |preview| {
                        if preview.create_basic_bullet(paragraph, character).is_err() {
                            preview.show_notice("현재 문단에 새 글머리표를 만들 수 없습니다.");
                        }
                    }),
                }
            }
            None => {}
        }
    }

    pub(super) fn change_paragraph_bullet(&self, hwnd: HWND) {
        use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let target = self.preview.borrow().bullet_target();
        let Ok((version, paragraph, current)) = target else {
            return self.set_notice(hwnd, "문자 글머리표를 편집할 일반 본문 문단을 확인하세요.");
        };
        let choices = self.preview.borrow().bullet_choices(version);
        let Ok(choices) = choices else {
            return self.set_notice(hwnd, "문서의 글머리표 정의를 읽을 수 없습니다.");
        };
        if choices.len() == 1 {
            return self.set_notice(hwnd, "문서에 저장된 문자 글머리표가 없습니다.");
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return self.set_notice(hwnd, "글머리표 메뉴 위치를 확인할 수 없습니다.");
        }
        self.file_prompt.set(true);
        let selected = crate::preview::body_font_menu::choose_declaration(
            hwnd, point.x, point.y, &choices, Some(current.unwrap_or(0)),
        );
        self.file_prompt.set(false);
        match selected {
            Ok(Some(id)) => self.run_formatting_edit(hwnd, scope, |preview| {
                if preview.apply_bullet(version, paragraph, (id != 0).then_some(id)).is_err() {
                    preview.show_notice("현재 문단에 글머리표를 적용할 수 없습니다.");
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "글머리표 메뉴를 열 수 없습니다."),
        }
    }

    pub(super) fn change_paragraph_numbering(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let captured = self.preview.borrow().current_paragraph_numbering();
        let Ok((version, paragraph, original, definitions)) = captured else {
            return self.set_notice(hwnd, "번호를 편집할 일반 본문 문단을 확인하세요.");
        };
        if definitions == 0 {
            return self.set_notice(hwnd, "문서에 저장된 문단 번호 정의가 없습니다.");
        }
        let initial = original.map_or_else(|| "0".to_owned(), |numbering| {
            format!("{}:{}", numbering.definition_id, numbering.level + 1)
        });
        let label = format!("정의 번호 1–{definitions}:수준 1–7 (해제는 0)");
        self.file_prompt.set(true);
        let edited = crate::story_dialog::edit_single_line(hwnd, "문단 번호 설정", &label, &initial);
        self.file_prompt.set(false);
        let input = match edited {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 번호 설정 창을 열 수 없습니다."),
        };
        let numbering = if input.trim() == "0" {
            None
        } else {
            let value = input.split_once(':').and_then(|(definition, level)| {
                let definition_id = definition.trim().parse::<u16>().ok()?;
                let level = level.trim().parse::<u8>().ok()?;
                (definition_id != 0 && definition_id <= definitions && (1..=7).contains(&level))
                    .then(|| ParagraphNumbering { definition_id, level: level - 1 })
            });
            let Some(numbering) = value else {
                return self.set_notice(hwnd, "저장된 정의 번호와 1–7 수준을 확인하세요.");
            };
            Some(numbering)
        };
        self.run_formatting_edit(hwnd, scope, |preview| {
            if preview.apply_paragraph_numbering(version, paragraph, numbering).is_err() {
                preview.show_notice("현재 문단에 번호를 적용할 수 없습니다.");
            }
        });
    }

    pub(super) fn change_paragraph_tabs(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        let find_closed = self.close_find_dialog();
        self.file_prompt.set(false);
        if !find_closed {
            return self.set_notice(hwnd, "찾기 대화상자를 닫지 못했습니다.");
        }
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let scope = std::cell::RefCell::new(scope);
        let Ok((_, paragraph, original)) = self.preview.borrow().current_paragraph_tabs() else {
            return self.set_notice(hwnd, "일반 본문 문단의 탭 설정을 읽을 수 없습니다.");
        };
        let Some(initial) = format_tabs(&original) else {
            return self.set_notice(hwnd, "현재 문단의 탭 종류를 편집할 수 없습니다.");
        };
        self.file_prompt.set(true);
        let edit_section = |parent| self.change_child_section_tabs(hwnd, parent, &scope);
        let edited = crate::story_dialog::edit_single_line_with_child(
            hwnd, "문단 탭 위치", "자동 탭(0/1); 위치(HWPUNIT):정렬:채움(0–3)", &initial,
            "구역 기본 간격…", &edit_section,
        );
        self.file_prompt.set(false);
        let text = match edited {
            Ok(Some(text)) => text,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "문단 탭 위치 창을 열 수 없습니다."),
        };
        let Some(tabs) = parse_tabs(&text) else {
            return self.set_notice(hwnd, "자동 탭과 위치:정렬:채움을 세미콜론으로 나누어 입력하세요.");
        };
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return self.set_notice(hwnd, "입력 조합을 마친 뒤 문단 탭을 다시 확인하세요.");
        }
        let mut applied = false;
        self.run_formatting_edit(hwnd, scope.into_inner(), |preview| {
            applied = preview.current_paragraph_tabs().is_ok_and(|(version, current, _)| {
                current == paragraph && preview.apply_paragraph_tabs(version, paragraph, tabs).is_ok()
            });
            if !applied {
                preview.show_notice("현재 문단에 탭 위치를 적용할 수 없습니다.");
            }
        });
        if applied {
            self.refresh_file_view(hwnd);
        }
    }

    fn change_child_section_tabs(
        &self, hwnd: HWND, parent: HWND, scope: &std::cell::RefCell<FormattingTarget>,
    ) -> Result<String, String> {
        let stale = "서식을 열었을 때의 대상이 변경되었습니다.";
        let current = || {
            if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
                return Err("입력 조합을 마친 뒤 기본 탭을 다시 확인하세요.");
            }
            let preview = self.preview.borrow();
            if !self.formatting_target_matches(&preview, &scope.borrow()) { return Err(stale); }
            preview.current_section_tabs().map_err(|_| "구역 기본 탭 간격을 읽을 수 없습니다.")
        };
        let captured = current()?;
        let value = crate::story_dialog::edit_single_line(parent, "구역 기본 탭 간격",
            "반복 간격 (HWPUNIT, 10–999900)", &captured.2.0.to_string())
            .map_err(|_| "구역 기본 탭 간격 창을 열 수 없습니다.")?;
        let Some(value) = value else { return Ok(String::new()); };
        let spacing = value.trim().parse::<u32>().ok().filter(|value| (10..=999900).contains(value))
            .ok_or("탭 간격을 10–999900 사이의 정수로 입력하세요.")?;
        if current()? != captured { return Err(stale.into()); }
        let after = {
            let mut preview = self.preview.borrow_mut();
            let after = preview.apply_section_tabs(captured, PageLength(spacing))
                .map_err(|_| "현재 구역에 기본 탭 간격을 적용할 수 없습니다.")?;
            self.sync_active_tsf(&mut preview);
            after
        };
        if !scope.borrow_mut().body.accept_section_tab_version(captured.0, after) {
            return Err(stale.into());
        }
        if after == captured.0 {
            Ok(format!("구역 기본 탭 {spacing} 유지"))
        } else {
            self.refresh_file_view(hwnd);
            Ok(format!("구역 기본 탭 {spacing} 적용됨 · 별도 Undo"))
        }
    }
}

pub(super) fn choose_basic_bullet(hwnd: HWND, available: &[char]) -> Result<Option<char>, &'static str> {
    let point = super::window_body_style::style_menu_position()?;
    let choices: Vec<_> = available.iter().enumerate()
        .map(|(index, character)| (index as u16, character.to_string())).collect();
    crate::preview::body_font_menu::choose_declaration(hwnd, point.x, point.y, &choices, None)
        .map(|choice| choice.and_then(|id| available.get(usize::from(id)).copied()))
        .map_err(|_| "글머리표 메뉴를 열 수 없습니다.")
}

pub(super) fn choose_basic_numbering(hwnd: HWND) -> Result<Option<BasicNumbering>, &'static str> {
    let input = crate::story_dialog::edit_single_line(hwnd, "새 기본 문단 번호",
        "형식:수준:시작값 · 형식 1=1. / 2=(1) / 3=1) · 수준 1–7 · 시작값 1–65535", "1:1:1")
        .map_err(|_| "새 기본 문단 번호 창을 열 수 없습니다.")?;
    input.map(|input| parse_basic_numbering(&input).ok_or("형식, 수준, 시작값을 확인하세요.")).transpose()
}

fn parse_basic_numbering(input: &str) -> Option<BasicNumbering> {
    let mut fields = input.split(':').map(str::trim);
    let pattern = match fields.next()? {
        "1" => BasicNumberingPattern::Decimal,
        "2" => BasicNumberingPattern::Parenthesized,
        "3" => BasicNumberingPattern::ClosingParenthesis,
        _ => return None,
    };
    let level = fields.next()?.parse::<u8>().ok().filter(|level| (1..=7).contains(level))? - 1;
    let start = fields.next()?.parse::<u16>().ok().filter(|&start| start != 0)?;
    fields.next().is_none().then_some(BasicNumbering { pattern, level, start })
}

pub(crate) fn format_tabs(tabs: &ParagraphTabs) -> Option<String> {
    let mut fields = vec![
        format!("자동왼쪽:{}", u8::from(tabs.auto_left)),
        format!("자동오른쪽:{}", u8::from(tabs.auto_right)),
    ];
    for stop in &tabs.stops {
        let alignment = ALIGNMENTS.get(usize::from(stop.alignment))?;
        fields.push(format!("{}:{}:{}", stop.position, alignment, stop.leader));
    }
    Some(fields.join("; "))
}

pub(super) const TAB_POSITION_UNITS: std::ops::RangeInclusive<u32> = 1..=283465;

fn parse_tab_position(text: &str) -> Option<u32> {
    text.parse().ok().filter(|position| TAB_POSITION_UNITS.contains(position))
}

pub(super) fn parse_tabs(text: &str) -> Option<ParagraphTabs> {
    let mut fields = text.split(';').map(str::trim);
    let flag = |field: &str, name: &str| match field.strip_prefix(name)?.trim() {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    };
    let auto_left = flag(fields.next()?, "자동왼쪽:")?;
    let auto_right = flag(fields.next()?, "자동오른쪽:")?;
    let stops = fields.map(|field| {
        let mut parts = field.split(':').map(str::trim);
        let position = parse_tab_position(parts.next()?)?;
        let name = parts.next()?;
        let alignment = ALIGNMENTS.iter().position(|&entry| entry == name)? as u8;
        let leader = parts.next()?.parse::<u8>().ok().filter(|&code| code <= 3)?;
        parts.next().is_none().then_some(ParagraphTabStop { position, alignment, leader })
    }).collect::<Option<Vec<_>>>()?;
    if stops.len() > 32 || stops.windows(2).any(|pair| pair[0].position >= pair[1].position) {
        return None;
    }
    Some(ParagraphTabs { stops, auto_left, auto_right })
}
