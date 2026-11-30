use std::sync::Arc;
use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, SectionLineNumbers};
use super::{AgentEditError, AgentReviewText, document_error, preflight_document, verify_copy};

pub(crate) struct LineNumberTarget {
    pub(crate) owner: Arc<()>,
    pub(crate) tab: Option<u64>,
    pub(crate) current: (DocumentVersion, usize, SectionLineNumbers),
    pub(crate) settings: SectionLineNumbers,
}

impl LineNumberTarget {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let describe = |value: SectionLineNumbers| {
            let enabled = if value.enabled { "표시" } else { "숨김" };
            let restart = match value.restart {
                jueony_editor_native::LineNumberRestart::Page => "쪽",
                jueony_editor_native::LineNumberRestart::Section => "구역",
            };
            format!("{}구역 · {enabled}, {restart}마다 재시작, 시작 {}, 주기 {}, 거리 {} HWPUNIT",
                self.current.1 + 1, value.start, value.interval, value.distance)
        };
        AgentReviewText { before: describe(self.current.2), after: describe(self.settings), changed: 1 }
    }

    /// Each line number setting of the current section that changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        let location = format!("{}구역", self.current.1 + 1);
        let fields = |value: SectionLineNumbers| [
            format!("줄 번호 {}", if value.enabled { "표시" } else { "숨김" }),
            format!("{}마다 재시작", match value.restart {
                jueony_editor_native::LineNumberRestart::Page => "쪽",
                jueony_editor_native::LineNumberRestart::Section => "구역",
            }),
            format!("시작 {}", value.start),
            format!("주기 {}", value.interval),
            format!("거리 {} HWPUNIT", value.distance),
        ];
        fields(self.current.2).into_iter().zip(fields(self.settings)).filter(|(old, new)| old != new)
            .map(|(old, new)| StructureUnit::replace(StructureKind::Section, &location, &old, &new))
            .collect()
    }

    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let (version, section, _) = self.current;
        preflight_document(editor, version, DocumentFormat::Hwpx,
            |copy, version| copy.set_section_line_numbers(version, section, self.settings).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                if before.section_line_numbers(version, section) != after.section_line_numbers(reopened, section) {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            })
    }
}
