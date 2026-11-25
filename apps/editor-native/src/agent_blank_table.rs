use super::*;
use jueony_editor_native::{
    CellParagraph, PageLength, TableDimensions,
    macro_replay::DocumentMacro, view_preferences::DocumentContentFingerprint,
};

pub(crate) struct BlankTableReview {
    owner: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    page: u32,
    format: DocumentFormat,
    dimensions: TableDimensions,
    width: Option<PageLength>,
    source: Option<(PathBuf, DocumentContentFingerprint)>,
    recipe: DocumentMacro,
}

impl BlankTableReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, at: TextPosition, format: DocumentFormat,
        dimensions: TableDimensions, width: Option<PageLength>,
    ) -> Result<Self, AgentEditError> {
        editor.check_document_edit_policy(version).map_err(document_error)?;
        editor.check_body_format_source(version, at).map_err(document_error)?;
        if editor.paragraph_numbering(version, at.paragraph).map_err(document_error)?.is_some() {
            return Err(AgentEditError::ProtectedRange);
        }
        let recipe = DocumentMacro::blank_table(editor, version, at, dimensions, width)
            .map_err(|_| AgentEditError::ProtectedRange)?;
        let page = editor.caret_rect(version, at).map_err(document_error)?.page_index;
        let review = Self { owner: editor.review_identity(), version, at, page, format, dimensions, width,
            source: source(editor, version)?, recipe };
        let pages = editor.page_layout(version, 0..0).map_err(document_error)?.total_pages;
        preflight_document(editor, version, format, |copy, version| {
            let version = review.insert(copy, version)?;
            review.verify_table(copy, version)?;
            if copy.page_layout(version, 0..0).map_err(document_error)?.total_pages != pages {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(version)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        Ok(review)
    }

    pub(crate) fn check(
        &self, editor: &Jueony, version: DocumentVersion, at: TextPosition, format: DocumentFormat,
    ) -> Result<(), AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || version.document != self.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != self.version {
            return Err(AgentEditError::StaleRevision);
        }
        if at != self.at || format != self.format || source(editor, version)? != self.source {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_document_edit_policy(version).map_err(document_error)
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let location = format!("{}쪽 · 구역 {} · 문단 {}", self.page + 1, self.at.paragraph.section + 1,
            self.at.paragraph.index + 1);
        let width = self.width.map_or_else(|| "기본 너비".into(), |width| format!("{} HWPUNIT", width.0));
        AgentReviewText { before: format!("{location} · 빈 본문 문단"),
            after: format!("{location} · 빈 표 {}행 × {}열 · {width}", self.dimensions.rows, self.dimensions.columns),
            changed: 1 }
    }

    fn insert(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, AgentEditError> {
        let proposal = self.recipe.preview_blank_table(editor, version, self.at)
            .map_err(|_| AgentEditError::ProtectedRange)?;
        proposal.approve().apply(editor, version, self.at)
            .map_err(|_| AgentEditError::Engine(DocumentError::EngineFailure))
    }

    fn verify_table(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let layout = editor.page_layout(version, self.page..self.page + 1).map_err(document_error)?;
        let page = layout.pages.first().ok_or(AgentEditError::PreflightReadback)?;
        let cells: Vec<_> = page.table_cells.iter().filter(|cell| cell.table.anchor == self.at.paragraph).collect();
        let table = cells.first().ok_or(AgentEditError::PreflightReadback)?.table;
        for row in 0..self.dimensions.rows {
            for column in 0..self.dimensions.columns {
                if !cells.iter().any(|region| region.table == table && region.row == row && region.column == column)
                    || editor.cell_paragraph(version, CellParagraph { table, row, column, paragraph: 0 }) != Ok("")
                {
                    return Err(AgentEditError::PreflightReadback);
                }
            }
        }
        if cells.len() != usize::from(self.dimensions.rows) * usize::from(self.dimensions.columns) {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(())
    }

    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, at: TextPosition, format: DocumentFormat,
    ) -> Result<DocumentVersion, AgentEditError> {
        self.check(editor, version, at, format)?;
        self.insert(editor, version)
    }
}

fn source(editor: &Jueony, version: DocumentVersion) -> Result<Option<(PathBuf, DocumentContentFingerprint)>, AgentEditError> {
    super::agent_split_primary::bound_source(editor, version)
}
