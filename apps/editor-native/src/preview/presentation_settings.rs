//! 프레젠테이션 설정과 실행이 읽고 쓰는 문서 쪽 값: 구역마다의 프레젠테이션 설정, 포함된 배경
//! 그림과 효과음, 쪽이 속한 구역.

use super::*;
use jueony_editor_native::{Presentation, PresentationAsset};

impl Preview {
    /// 문서의 모든 구역의 프레젠테이션 설정, 구역 순서대로.
    pub(crate) fn presentation_sections(&self) -> Result<Vec<Option<Presentation>>, DocumentError> {
        self.editor.presentation_sections(self.version)
    }

    /// 프레젠테이션 배경 그림이나 효과음의 바이트.
    pub(crate) fn presentation_asset(&self, id: u16) -> Option<Vec<u8>> {
        self.editor.presentation_asset(self.version, id).ok().flatten()
    }

    /// 프레젠테이션 설정 창이 여는 판과 캐럿 구역.
    pub(crate) fn presentation_target(&self) -> (DocumentVersion, usize) {
        (self.version, self.active_section())
    }

    /// 쪽마다 그 쪽이 시작하는 구역. 읽을 수 없는 쪽은 앞 쪽의 구역을 잇는다.
    pub(crate) fn page_sections(&self, count: u32) -> Vec<usize> {
        let mut last = 0;
        (0..count).map(|page| {
            if let Ok(position) = self.page_start_position(page) {
                last = position.paragraph.section;
            }
            last
        }).collect()
    }

    /// 창을 연 뒤 판이 그대로일 때만 구역 `sections`에 프레젠테이션 설정을 쓴다. `new_section`이면
    /// 캐럿 구역도 그대로여야 하며, 먼저 캐럿에서 구역을 나누고 뒤 구역(새 구역)에만 쓴다. 프레젠테이션
    /// 범위에서 연 설정은 캐럿이 아닌 구역(`captured.1`)을 쓴다. 바뀐 것이 있으면 `true`.
    pub(crate) fn apply_presentation(
        &mut self, captured: (DocumentVersion, usize), sections: std::ops::Range<usize>, new_section: bool,
        value: Option<Presentation>, assets: Vec<PresentationAsset>,
    ) -> Result<bool, DocumentError> {
        if self.version != captured.0 || (new_section && self.presentation_target() != captured) {
            return Err(DocumentError::StaleVersion);
        }
        let sections = if new_section {
            if !self.insert_section_break() {
                return Err(DocumentError::Unsupported);
            }
            let (_, at) = self.presentation_target();
            if at == captured.1 {
                return Err(DocumentError::Unsupported);
            }
            at..at + 1
        } else {
            sections
        };
        let version = self.version;
        let updated = self.editor.set_presentation_sections(version, sections, value, assets)?;
        if updated != version {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        Ok(updated != version)
    }

    /// 프레젠테이션 범위의 설정: 창을 연 판(`captured`) 그대로일 때만 `chosen[i]`인 구역을 프레젠테이션
    /// 구역으로 남긴다. 새로 고른 구역은 한글이 범위 창에서 주는 처음 설정([`range_added`])을 받는다.
    pub(crate) fn apply_presentation_range(&mut self, captured: DocumentVersion, chosen: Vec<bool>) -> Result<bool, DocumentError> {
        if self.version != captured {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.version;
        let updated = self.editor.set_presentation_range(version, chosen, range_added())?;
        if updated != version {
            self.cancel_pending_input();
            self.refresh_formatted_body(updated);
        }
        Ok(updated != version)
    }
}

/// 프레젠테이션 범위가 새로 고른 구역에 쓰는 설정. 12-13 한글 2024가 저장한 값: 흰 배경, 효과 없음,
/// 문서 전체, 전환 시간 0.
pub(crate) fn range_added() -> Presentation {
    Presentation { show_time: 0, ..Presentation::default() }
}
