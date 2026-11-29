use std::{ops::Range, sync::Arc};
use std::path::PathBuf;

use jueony_editor_native::{DocumentError, DocumentVersion, PageRect};
use jueony_editor_native::layout_audit::{LayoutIssue, projected_cells};

use super::Preview;

pub(crate) struct LayoutAuditRequest {
    editor: Arc<()>,
    version: DocumentVersion,
    pages: Range<u32>,
}

pub(crate) struct LayoutAuditTarget {
    tab: Option<u64>,
    request: LayoutAuditRequest,
    environment: Option<LayoutAuditEnvironment>,
    body: Option<jueony_editor_native::TextRange>,
    local_context: Option<(LayoutAuditPolicy, u64)>,
}

pub(crate) type LayoutAuditPolicy = Option<(PathBuf, [u8; 32])>;

#[derive(PartialEq, Eq)]
pub(crate) struct LayoutAuditEnvironment {
    pub(crate) source: Option<(PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint)>,
    pub(crate) workspace: Option<(PathBuf, Option<(jueony_editor_native::workspaces::WorkspaceId,
        jueony_editor_native::workspaces::ThreadId, u64)>)>,
}

impl LayoutAuditTarget {
    pub(crate) fn bind_body(&mut self, body: jueony_editor_native::TextRange) {
        self.body = Some(body);
    }

    pub(crate) fn bind_environment(&mut self, environment: LayoutAuditEnvironment) {
        self.environment = Some(environment);
    }

    pub(crate) fn matches_environment(&self, environment: &LayoutAuditEnvironment) -> bool {
        self.environment.as_ref() == Some(environment)
    }

    pub(crate) fn bind_local_context(&mut self, policy: LayoutAuditPolicy, tab_epoch: u64) {
        self.local_context = Some((policy, tab_epoch));
    }

    pub(crate) fn local_context(&self) -> Option<(&LayoutAuditPolicy, u64)> {
        self.local_context.as_ref().map(|(policy, epoch)| (policy, *epoch))
    }

    pub(crate) fn includes_selected_body(&self) -> bool {
        self.body.is_some()
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
thread_local! {
    pub(crate) static MODEL_LAYOUT_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static MODEL_LAYOUT_BODY_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Debug, PartialEq)]
pub(crate) enum CellWarningKind {
    Overlap { other: projected_cells::Cell },
    TextOutside { bounds: PageRect },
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
    pub(crate) fn prepare_model_layout_audit(&self, tab: Option<u64>) -> Result<(LayoutAuditTarget, String), DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        let request = self.capture_agent_layout_audit(page..page + 1)?;
        #[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
        MODEL_LAYOUT_SCANS.set(MODEL_LAYOUT_SCANS.get() + 1);
        let warnings = self.read_agent_layout_audit(&request)?;
        let mut cells = Vec::new();
        let geometry = |rect: PageRect| [rect.x, rect.y, rect.width, rect.height];
        for warning in warnings.cells {
            let CellWarningKind::TextOutside { bounds } = warning.kind else { continue };
            let cell = warning.cell;
            let owner = cell.owner;
            let parents: Vec<_> = owner.ancestors.iter()
                .map(|step| [step.control, step.cell, step.paragraph]).collect();
            let cell_bounds = geometry(cell.bounds);
            let overflow_bounds = geometry(bounds);
            if !cell_bounds.iter().chain(&overflow_bounds).all(|value| value.is_finite()) {
                return Err(DocumentError::EngineFailure);
            }
            cells.push(serde_json::json!({
                "kind": "table_cell_text_overflow",
                "section": owner.anchor.section, "paragraph": owner.anchor.index,
                "parents": parents, "table": owner.control, "cell": cell.model_cell,
                "rows": [cell.rows.start, cell.rows.end],
                "columns": [cell.columns.start, cell.columns.end],
                "cell_xywh_dip": cell_bounds, "overflow_xywh_dip": overflow_bounds,
            }));
        }
        if cells.len() != 1 || warnings.cell_scan_limited {
            return Err(DocumentError::InvalidRange);
        }
        let metadata = serde_json::json!({ "page_index": page, "warnings": cells });
        let prompt = format!(
            "현재 표시 쪽의 표 셀 넘침 경고와 숫자 주소·좌표만 전송합니다. 개선 방향을 줄바꿈 없이 1,024자 이내의 일반 텍스트로 제안하세요. 도구 호출이나 문서 수정은 요청하지 않습니다.\n\n{metadata}"
        );
        Ok((LayoutAuditTarget { tab, request, environment: None, body: None, local_context: None }, prompt))
    }

    pub(crate) fn model_layout_audit_is_current(&self, tab: Option<u64>, target: &LayoutAuditTarget) -> bool {
        target.tab == tab && self.check_layout_audit_request(&target.request).is_ok()
            && target.body.as_ref().is_none_or(|body| {
                self.local_read_selection().is_some_and(|(_, current)| &current == body)
            })
    }

    pub(crate) fn capture_agent_layout_audit(&self, pages: Range<u32>) -> Result<LayoutAuditRequest, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?.index;
        if pages != (page..page + 1) {
            return Err(DocumentError::InvalidPageRange);
        }
        Ok(LayoutAuditRequest { editor: self.editor.review_identity(), version: self.version, pages })
    }

    fn check_layout_audit_request(&self, request: &LayoutAuditRequest) -> Result<(), DocumentError> {
        if request.version != self.version || !Arc::ptr_eq(&request.editor, &self.editor.review_identity()) {
            return Err(DocumentError::StaleVersion);
        }
        if self.page().map(|page| page.index) != Some(request.pages.start) {
            return Err(DocumentError::InvalidPageRange);
        }
        Ok(())
    }

    pub(crate) fn read_agent_layout_audit(&self, request: &LayoutAuditRequest) -> Result<LayoutAuditWarnings, DocumentError> {
        self.check_layout_audit_request(request)?;
        let (layout, projected) = self.current_cell_audit()?;
        if layout.version != request.version || layout.pages != request.pages
            || layout.issues.iter().any(|issue| issue.page_index != request.pages.start)
            || projected.issues.iter().any(|issue| issue.page_index != request.pages.start)
        {
            return Err(DocumentError::EngineFailure);
        }
        let cells = projected.issues.into_iter().filter_map(|issue| {
            let kind = match issue.kind {
                projected_cells::Kind::Overlap { other } => CellWarningKind::Overlap { other },
                projected_cells::Kind::TextOutside { bounds, .. } => CellWarningKind::TextOutside { bounds },
                // This contract describes source cells. A repeated title has no source-cell position on this page.
                projected_cells::Kind::RepeatedTitleOutside { .. } => return None,
            };
            Some(CellWarning { cell: issue.cell, kind })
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
