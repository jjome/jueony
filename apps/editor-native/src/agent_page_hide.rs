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
        let describe = |flags: PageHideFlags| {
            let value = |hidden| if hidden { "감춤" } else { "표시" };
            format!("{}쪽 · 머리말 {}, 꼬리말 {}, 바탕쪽 {}, 테두리 {}, 채우기 {}, 쪽 번호 {}",
                self.plan.page() + 1, value(flags.header), value(flags.footer), value(flags.master_page),
                value(flags.border), value(flags.fill), value(flags.page_number))
        };
        AgentReviewText { before: describe(self.plan.flags()), after: describe(self.flags), changed: 1 }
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
