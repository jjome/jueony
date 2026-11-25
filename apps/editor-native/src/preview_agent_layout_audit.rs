use std::{ops::Range, sync::Arc};

use jueony_editor_native::{DocumentError, DocumentVersion};
use jueony_editor_native::layout_audit::{LayoutIssue, projected_cells};
use rhwp_wrap::Rect;

use super::Preview;

pub(crate) struct LayoutAuditRequest {
    editor: Arc<()>,
    version: DocumentVersion,
    pages: Range<u32>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum CellWarningKind {
    Overlap { other: projected_cells::Cell },
    TextOutside { bounds: Rect },
}

#[derive(Debug, PartialEq)]
pub(crate) struct CellWarning {
    pub(crate) cell: projected_cells::Cell,
    pub(crate) kind: CellWarningKind,
}

#[derive(Debug, PartialEq)]
pub(crate) struct LayoutAuditWarnings {
    pub(crate) version: DocumentVersion,
    pub(crate) pages: Range<u32>,
    pub(crate) layout: Vec<LayoutIssue>,
    pub(crate) cells: Vec<CellWarning>,
    pub(crate) layout_truncated: bool,
    pub(crate) overlap_scan_limited: bool,
    pub(crate) cell_scan_limited: bool,
}

impl Preview {
    pub(crate) fn capture_agent_layout_audit(&self, pages: Range<u32>) -> Result<LayoutAuditRequest, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        if pages != (page..page + 1) {
            return Err(DocumentError::InvalidPageRange);
        }
        Ok(LayoutAuditRequest { editor: self.editor.review_identity(), version: self.version, pages })
    }

    pub(crate) fn read_agent_layout_audit(&self, request: &LayoutAuditRequest) -> Result<LayoutAuditWarnings, DocumentError> {
        if request.version != self.version || !Arc::ptr_eq(&request.editor, &self.editor.review_identity()) {
            return Err(DocumentError::StaleVersion);
        }
        if self.page().map(|page| page.index) != Some(request.pages.start) {
            return Err(DocumentError::InvalidPageRange);
        }
        let (layout, projected) = self.current_cell_audit()?;
        if layout.version != request.version || layout.pages != request.pages
            || layout.issues.iter().any(|issue| issue.page_index != request.pages.start)
            || projected.issues.iter().any(|issue| issue.page_index != request.pages.start)
        {
            return Err(DocumentError::EngineFailure);
        }
        let cells = projected.issues.into_iter().map(|issue| CellWarning {
            cell: issue.cell,
            kind: match issue.kind {
                projected_cells::Kind::Overlap { other } => CellWarningKind::Overlap { other },
                projected_cells::Kind::TextOutside { bounds, .. } => CellWarningKind::TextOutside { bounds },
            },
        }).collect();
        Ok(LayoutAuditWarnings {
            version: layout.version,
            pages: layout.pages,
            layout: layout.issues,
            cells,
            layout_truncated: layout.truncated,
            overlap_scan_limited: layout.overlap_scan_limited,
            cell_scan_limited: projected.limited,
        })
    }
}

#[cfg(all(test, windows))]
#[path = "preview_agent_layout_audit_tests.rs"]
mod tests;
