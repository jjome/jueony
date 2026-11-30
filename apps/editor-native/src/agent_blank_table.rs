use super::*;
use crate::agent_review::body_paragraph_insert::LegacyPlainParagraph;
use jueony_editor_native::{
    CellParagraph, EditReceipt, PageLength, PageOrientation, Paragraph, TableDimensions,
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

    /// The new empty table in an empty body paragraph, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        let location = format!("{}쪽 · 구역 {} · 문단 {}", self.page + 1, self.at.paragraph.section + 1,
            self.at.paragraph.index + 1);
        let width = self.width.map_or_else(|| "기본 너비".into(), |width| format!("{} HWPUNIT", width.0));
        vec![StructureUnit::insert(StructureKind::Table, &location,
            &format!("빈 표 {}행 × {}열 · {width}", self.dimensions.rows, self.dimensions.columns))]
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

pub(crate) struct LegacyFilledTableReview {
    owner: Arc<()>,
    version: DocumentVersion,
    at: TextPosition,
    format: DocumentFormat,
    width: PageLength,
    rows: Vec<Vec<String>>,
    anchor: LegacyPlainParagraph,
    following: Option<LegacyPlainParagraph>,
    source: Option<(PathBuf, DocumentContentFingerprint)>,
}

impl LegacyFilledTableReview {
    pub(crate) fn prepare(
        editor: &Jueony, version: DocumentVersion, paragraph: Paragraph, format: DocumentFormat, rows: &[Vec<String>],
    ) -> Result<Self, AgentEditError> {
        editor.check_document_edit_policy(version).map_err(document_error)?;
        let paper = editor.section_page_setup(version, paragraph.section).map_err(document_error)?;
        if paper.orientation != PageOrientation::Portrait || paper.margins.gutter.0 != 0
            || editor.section_columns(version, paragraph.section).map_err(document_error)?.0 != 1
            || editor.page_layout(version, 0..0).map_err(document_error)?.total_pages != 1
            || editor.next_paragraph_style(version, 0).map_err(document_error)?.is_some_and(|next| next != 0)
            || (format == DocumentFormat::Hwpx && editor.section_line_numbers(version, paragraph.section).map_err(document_error)?.enabled)
        {
            return Err(AgentEditError::ProtectedRange);
        }
        let anchor = LegacyPlainParagraph::read(editor, version, paragraph)?.ok_or(AgentEditError::InvalidRange)?;
        let at = TextPosition { paragraph, byte: anchor.text().len() };
        let following = LegacyPlainParagraph::read(editor, version, Paragraph { index: paragraph.index + 1, ..paragraph })?;
        let columns = rows.first().map(Vec::len).filter(|&columns| columns > 0).ok_or(AgentEditError::InvalidRange)? as u32;
        // Legacy rhwp creation divided the default content width into equal integral columns.
        let content_width = paper.paper_width.0.checked_sub(paper.margins.left.0).and_then(|width| {
            width.checked_sub(paper.margins.right.0)?.checked_sub(2 * 283)
        }).ok_or(AgentEditError::ProtectedRange)?.max(7200);
        let width = PageLength(content_width / columns * columns);
        let review = Self {
            owner: editor.review_identity(), version, at, format, width, rows: rows.to_vec(), anchor, following,
            source: source(editor, version)?,
        };
        preflight_document(editor, version, format, |copy, version| {
            let version = copy.insert_legacy_table_after(version, at, &review.rows, width).map_err(document_error)?;
            review.verify_after(copy, version)?;
            Ok(version)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, old, copy, new| {
            let result = verify_copy(before, old, copy, new);
            #[cfg(test)]
            if result.is_err() {
                review.log_projection_difference(before, old, copy, new);
            }
            result
        })?;
        Ok(review)
    }

    pub(crate) fn after_text(&self) -> String {
        let cells = self.rows.iter().enumerate().flat_map(|(row, cells)| {
            cells.iter().enumerate().map(move |(column, text)| {
                let text = if text.is_empty() { "빈 셀" } else { text };
                format!("{}행 {}열 · {text}", row + 1, column + 1)
            })
        }).collect::<Vec<_>>();
        format!("{}\r\n\r\n{}행 × {}열 표\r\n{}", self.anchor.text(), self.rows.len(), self.rows[0].len(), cells.join("\r\n"))
    }

    fn verify_after(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let paragraph = |offset| Paragraph { index: self.at.paragraph.index + offset, ..self.at.paragraph };
        if LegacyPlainParagraph::read(editor, version, paragraph(0))?.as_ref() != Some(&self.anchor)
            || editor.paragraph(version, paragraph(2)) != Ok("")
            || !editor.tables(version, paragraph(2)).map_err(document_error)?.is_empty()
            || LegacyPlainParagraph::read(editor, version, paragraph(3))? != self.following
        {
            return Err(AgentEditError::PreflightReadback);
        }
        let tables = editor.tables(version, paragraph(1)).map_err(document_error)?;
        let [table] = tables.as_slice() else { return Err(AgentEditError::PreflightReadback) };
        let layout = editor.page_layout(version, 0..1).map_err(document_error)?;
        let [page] = layout.pages.as_slice() else { return Err(AgentEditError::PreflightReadback) };
        if layout.total_pages != 1 || page.table_cells.iter().filter(|cell| cell.table == *table).count() != self.rows.len() * self.rows[0].len() {
            return Err(AgentEditError::PreflightReadback);
        }
        for (row, cells) in self.rows.iter().enumerate() {
            for (column, text) in cells.iter().enumerate() {
                let (row, column) = (row as u16, column as u16);
                if !page.table_cells.iter().any(|cell| cell.table == *table && cell.row == row && cell.column == column)
                    || editor.cell_paragraph(version, CellParagraph { table: *table, row, column, paragraph: 0 }) != Ok(text.as_str())
                {
                    return Err(AgentEditError::PreflightReadback);
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    fn log_projection_difference(&self, before: &Jueony, old: DocumentVersion, after: &Jueony, new: DocumentVersion) {
        let Ok(before) = before.page_layout(old, 0..1) else { return };
        let Ok(after) = after.page_layout(new, 0..1) else { return };
        let ([before], [after]) = (before.pages.as_slice(), after.pages.as_slice()) else { return };
        eprintln!("legacy table {:?} at {:?}, expected width {:?}: live tables {:?}, reopened tables {:?}",
            self.format, self.at, self.width, before.tables, after.tables);
        eprintln!("legacy table live cells {:?}, reopened cells {:?}", before.table_cells, after.table_cells);
        for (index, (old, new)) in before.text.iter().zip(&after.text).enumerate() {
            if old.bounds != new.bounds || old.baseline_y != new.baseline_y {
                eprintln!("legacy table text run {index}: live {:?} baseline {}, reopened {:?} baseline {}",
                    old.bounds, old.baseline_y, new.bounds, new.baseline_y);
            }
        }
    }

    pub(crate) fn apply(self, editor: &mut Jueony, version: DocumentVersion, format: DocumentFormat) -> Result<EditReceipt, AgentEditError> {
        if !Arc::ptr_eq(&self.owner, &editor.review_identity()) || version.document != self.version.document {
            return Err(AgentEditError::StaleDocument);
        }
        if version != self.version {
            return Err(AgentEditError::StaleRevision);
        }
        if format != self.format || source(editor, version)? != self.source {
            return Err(AgentEditError::ChangedContext);
        }
        let version = editor.insert_legacy_table_after(version, self.at, &self.rows, self.width).map_err(document_error)?;
        Ok(EditReceipt { version, caret: self.at })
    }
}
