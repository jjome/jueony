use std::sync::Arc;

use jueony_editor_native::{DocumentFormat, DocumentVersion, Jueony, PageHideFlags, PageHidePreview};

use super::{AgentEditError, AgentReviewText, document_error, preflight_document, verify_copy};

pub(crate) struct PageHideTarget {
    pub(crate) owner: Arc<()>,
    pub(crate) tab: Option<u64>,
    pub(crate) version: DocumentVersion,
    pub(crate) plan: PageHidePreview,
    pub(crate) flags: PageHideFlags,
}

impl PageHideTarget {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// Each page element whose hiding changes on the current page, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places a unit at the line of each changed setting.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let anchor = self.plan.paragraph();
        let location = format!("{}쪽 · {}구역 · 본문 {}문단", self.plan.page() + 1, anchor.section + 1, anchor.index + 1);
        let (current, proposed) = (self.plan.flags(), self.flags);
        let value = |name: &str, hidden: bool| format!("{name} {}", if hidden { "감춤" } else { "표시" });
        let mut text = ReviewTextBuilder::default();
        text.both(&location);
        for (name, old, new) in [
            ("머리말", current.header, proposed.header),
            ("꼬리말", current.footer, proposed.footer),
            ("바탕쪽", current.master_page, proposed.master_page),
            ("테두리", current.border, proposed.border),
            ("채우기", current.fill, proposed.fill),
            ("쪽 번호", current.page_number, proposed.page_number),
        ] {
            if old != new {
                let (old, new) = (value(name, old), value(name, new));
                text.both("\n").unit(StructureUnit::replace(StructureKind::Page, &location, &old, &new)).sides(&old, &new);
            }
        }
        text.finish()
    }

    pub(crate) fn preflight(&self, editor: &Jueony) -> Result<(), AgentEditError> {
        let page = self.plan.page();
        preflight_document(editor, self.version, DocumentFormat::Hwpx,
            |copy, version| {
                let plan = copy.preview_page_hide(version, page).map_err(document_error)?;
                copy.set_page_hide_flags(version, page, plan, self.flags).map_err(document_error)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                let flags = |editor: &Jueony, version| editor.preview_page_hide(version, page).map(|plan| plan.flags()).map_err(|_| AgentEditError::PreflightReadback);
                if flags(before, version)? != flags(after, reopened)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            })
    }
}
