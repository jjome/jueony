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
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// Each line number setting of the current section that changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text field by field and places a unit at each changed field.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let fields = |value: SectionLineNumbers| [
            (if value.enabled { "표시" } else { "숨김" }).to_owned(),
            format!("{}마다 재시작", match value.restart {
                jueony_editor_native::LineNumberRestart::Page => "쪽",
                jueony_editor_native::LineNumberRestart::Section => "구역", jueony_editor_native::LineNumberRestart::Continue => "문서",
            }),
            format!("시작 {}", value.start),
            format!("주기 {}", value.interval),
            format!("거리 {} HWPUNIT", value.distance),
        ];
        let section = self.current.1 + 1;
        let location = format!("{section}구역 · 줄 번호");
        let mut text = ReviewTextBuilder::default();
        text.both(&format!("{section}구역 · "));
        for (index, (old, new)) in fields(self.current.2).into_iter().zip(fields(self.settings)).enumerate() {
            if index > 0 {
                text.both(", ");
            }
            if old != new {
                text.unit(StructureUnit::replace(StructureKind::Section, &location, &old, &new));
            }
            text.sides(&old, &new);
        }
        text.finish()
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
