use super::*;
use crate::agent_review::{AgentReviewText, document_error, preflight_document, verify_copy};
use jueony_editor_native::view_preferences::DocumentContentFingerprint;

use crate::window::window_agent_review::RepeatedRowWorkspace;

type Binding = (PathBuf, DocumentContentFingerprint);

pub(crate) struct MonthFillTarget {
    tab: Option<u64>,
    pub(crate) workspace: RepeatedRowWorkspace,
    source: Binding,
    format: DocumentFormat,
    proposal: TableFillPreview,
    seeds: Vec<(CellParagraph, String)>,
    targets: Vec<(CellParagraph, String)>,
    changed: usize,
    month_shortcut: bool,
}

impl MonthFillTarget {
    pub(crate) fn is_month_shortcut(&self) -> bool {
        self.month_shortcut
    }

    /// A fixed-value fill shares this review: the seed text is copied unchanged.
    pub(crate) fn is_copy_fill(&self) -> bool {
        matches!(self.proposal.kind, TableFillKind::Copies)
    }

    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: self.changed }
    }

    /// Each filled cell whose value changes, for the structure list. Seed cells are context.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the interval, the seed cells and one line per filled cell, and places a unit at
    /// each filled cell whose value changes.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let interval = match self.proposal.kind {
            TableFillKind::Copies => "같은 값 복사".to_owned(),
            TableFillKind::Dates(TableDateStep::Days(1)) => "하루".to_owned(),
            TableFillKind::Dates(TableDateStep::Days(7)) => "한 주".to_owned(),
            TableFillKind::Dates(TableDateStep::Years(1)) => "1년".to_owned(),
            TableFillKind::Dates(TableDateStep::Months(1)) => "한 달".to_owned(),
            TableFillKind::Dates(TableDateStep::Days(count)) => format!("{count:+}일"),
            TableFillKind::Dates(TableDateStep::Months(count)) => format!("{count:+}개월"),
            TableFillKind::Dates(TableDateStep::Years(count)) => format!("{count:+}년"),
            _ => unreachable!("date review captures a date fill"),
        };
        let shown = |value: &str| if value.is_empty() { "(빈 셀)".to_owned() } else { value.to_owned() };
        let mut text = ReviewTextBuilder::default();
        text.both(&format!("간격 · {interval}"));
        for (seed, value) in &self.seeds {
            text.both(&format!("\n기준 셀 · {}행 {}열 · {value}", u32::from(seed.row) + 1, u32::from(seed.column) + 1));
        }
        for (index, (cell, before)) in self.targets.iter().enumerate() {
            let location = format!("{}행 {}열", u32::from(cell.row) + 1, u32::from(cell.column) + 1);
            let Some(after) = self.proposal.values.get(index) else {
                // A target without a proposed value is shown on the before side only.
                text.sides(&format!("\n{location} · {}", shown(before)), "");
                continue;
            };
            text.both("\n");
            if before != after {
                text.unit(if before.is_empty() {
                    StructureUnit::insert(StructureKind::TableCell, &location, &shown(after))
                } else {
                    StructureUnit::replace(StructureKind::TableCell, &location, &shown(before), &shown(after))
                });
            }
            text.sides(&format!("{location} · {}", shown(before)), &format!("{location} · {}", shown(after)));
        }
        text.finish()
    }
}

impl Preview {
    pub(crate) fn agent_date_fill_selection(&self) -> Option<(TableFillSelection, bool)> {
        self.table_fill_grid_selection().map(|selection| (selection, true))
            .or_else(|| self.table_fill_selection(1).map(|selection| (selection, false)))
    }

    pub(crate) fn capture_agent_month_fill(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace, step: TableDateStep, month_shortcut: bool,
    ) -> Result<MonthFillTarget, AgentEditError> {
        if matches!(step, TableDateStep::Days(0) | TableDateStep::Months(0) | TableDateStep::Years(0))
            || (month_shortcut && step != TableDateStep::Months(1))
        {
            return Err(AgentEditError::InvalidRange);
        }
        self.capture_agent_table_fill(tab, workspace, TableFillKind::Dates(step), month_shortcut)
    }

    /// Captures a fixed-value fill of the selected line or rectangle for Agent review.
    pub(crate) fn capture_agent_copy_fill(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace,
    ) -> Result<MonthFillTarget, AgentEditError> {
        self.capture_agent_table_fill(tab, workspace, TableFillKind::Copies, false)
    }

    fn capture_agent_table_fill(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace, kind: TableFillKind, month_shortcut: bool,
    ) -> Result<MonthFillTarget, AgentEditError> {
        let (selection, date_grid) = self.agent_date_fill_selection().ok_or(AgentEditError::InvalidRange)?;
        let TableFillSelection { version, page, first, through } = selection;
        let dr = i32::from(through.0) - i32::from(first.row);
        let dc = i32::from(through.1) - i32::from(first.column);
        let steps = dr.abs().max(dc.abs());
        let destinations = if date_grid { (dr.abs() + 1) * dc.abs() } else { steps };
        if page != 0 || destinations > 24 {
            return Err(AgentEditError::InvalidRange);
        }
        validate_date_fill_table(&self.editor, version, first.table)?;
        let source = source(&self.editor, version)?;
        let format = self.preferred_format();
        let proposal = self.preview_manual_table_fill(kind).map_err(document_error)?;
        let read_cell = |cell| -> Result<_, AgentEditError> {
            Ok((cell, checked_cell(&self.editor, version, cell)?.to_owned()))
        };
        let (seeds, targets) = if proposal.selection.is_grid() {
            let top = selection.top_left();
            let (bottom, right) = selection.bottom_right();
            let mut seeds = Vec::new();
            let mut targets = Vec::new();
            for row in top.row..=bottom {
                seeds.push(read_cell(CellParagraph { row, ..top })?);
                for column in top.column + 1..=right {
                    targets.push(read_cell(CellParagraph { row, column, ..top })?);
                }
            }
            (seeds, targets)
        } else {
            let targets = (1..=steps).map(|index| {
                read_cell(CellParagraph {
                    row: (i32::from(first.row) + index * dr.signum()) as u16,
                    column: (i32::from(first.column) + index * dc.signum()) as u16,
                    ..first
                })
            }).collect::<Result<Vec<_>, AgentEditError>>()?;
            (vec![read_cell(first)?], targets)
        };
        let changed = targets.iter().zip(&proposal.values).filter(|((_, before), after)| before != *after).count();
        if changed == 0 { return Err(AgentEditError::InvalidRange); }
        Ok(MonthFillTarget { tab, workspace, source, format, proposal, seeds, targets, changed, month_shortcut })
    }

    pub(crate) fn check_agent_month_fill(&self, tab: Option<u64>, target: &MonthFillTarget) -> Result<(), AgentEditError> {
        let proposal = &target.proposal;
        if !Arc::ptr_eq(&proposal.editor, &self.editor.review_identity()) { return Err(AgentEditError::StaleDocument); }
        if proposal.selection.version != self.version { return Err(AgentEditError::StaleRevision); }
        if target.tab != tab || target.format != self.preferred_format()
            || self.agent_date_fill_selection() != Some((proposal.selection, proposal.selection.is_grid()))
        {
            return Err(AgentEditError::ChangedContext);
        }
        if source(&self.editor, self.version)? != target.source { return Err(AgentEditError::SourceChanged); }
        Ok(())
    }

    pub(crate) fn apply_agent_month_fill(&mut self, tab: Option<u64>, target: MonthFillTarget) -> Result<bool, AgentEditError> {
        self.check_agent_month_fill(tab, &target)?;
        let selection = target.proposal.selection;
        let TableFillSelection { first, through, version, page } = selection;
        let kind = target.proposal.kind;
        if matches!(kind, TableFillKind::Integers) { return Err(AgentEditError::InvalidRange); }
        preflight_document(
            &self.editor, version, target.format,
            |copy, copy_version| {
                let (values, edit) = match kind {
                    TableFillKind::Copies => (copy.preview_table_copies(copy_version, first, through)
                        .map_err(document_error)?, TableValueEdit::FillCopies { first, through }),
                    TableFillKind::Dates(step) if selection.is_grid() => {
                        let top_left = selection.top_left();
                        let bottom_right = selection.bottom_right();
                        (copy.preview_table_date_grid(copy_version, top_left, bottom_right, step)
                            .map_err(document_error)?,
                            TableValueEdit::FillDateGrid { top_left, bottom_right, step })
                    }
                    TableFillKind::Dates(step) => (copy.preview_table_dates(copy_version, first, through, step)
                        .map_err(document_error)?, TableValueEdit::FillDates { seed: first, through, step }),
                    TableFillKind::Integers => return Err(AgentEditError::InvalidRange),
                };
                if values != target.proposal.values {
                    return Err(AgentEditError::PreflightReadback);
                }
                let receipt = copy.edit_table_values(copy_version, edit).map_err(document_error)?;
                if !matches!(receipt.outcome, TableValueOutcome::DatesFilled(n) | TableValueOutcome::CopiesFilled(n)
                    if n == target.changed)
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                for ((cell, _), result) in target.targets.iter().zip(&target.proposal.values) {
                    if checked_cell(copy, receipt.version, *cell)? != result {
                        return Err(AgentEditError::PreflightReadback);
                    }
                }
                // Merged cells beside the fill keep their place and size on the copy.
                let before = self.editor.page_layout(version, page..page + 1).map_err(document_error)?;
                let after = copy.page_layout(receipt.version, page..page + 1).map_err(document_error)?;
                if before.pages.first().map(|shown| &shown.merged_cells) != after.pages.first().map(|shown| &shown.merged_cells) {
                    return Err(AgentEditError::PreflightReadback);
                }
                if selection.is_grid() {
                    let layout = self.editor.page_layout(version, page..page + 1).map_err(document_error)?;
                    let [page] = layout.pages.as_slice() else { return Err(AgentEditError::PreflightReadback); };
                    for region in &page.table_cells {
                        let cell = CellParagraph { row: region.row, column: region.column, ..first };
                        if !target.targets.iter().any(|(destination, _)| *destination == cell)
                            && checked_cell(&self.editor, version, cell)? != checked_cell(copy, receipt.version, cell)?
                        {
                            return Err(AgentEditError::PreflightReadback);
                        }
                    }
                }
                Ok(receipt.version)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                for (cell, _) in target.seeds.iter().chain(&target.targets) {
                    if checked_cell(before, version, *cell)? != checked_cell(after, reopened, *cell)? {
                        return Err(AgentEditError::PreflightReadback);
                    }
                }
                Ok(())
            },
        )?;
        self.check_agent_month_fill(tab, &target)?;
        self.apply_table_fill(target.proposal).map_err(document_error)
    }
}

pub(super) fn source(editor: &Jueony, version: DocumentVersion) -> Result<Binding, AgentEditError> {
    editor.check_document_edit_policy(version).map_err(document_error)?;
    let binding = editor.view_source(version).map_err(|error| match error {
        FileError::ExternalChange | FileError::NotFound => AgentEditError::SourceChanged,
        _ => AgentEditError::SourceUnavailable,
    })?;
    let metadata = std::fs::metadata(&binding.0).map_err(|_| AgentEditError::SourceUnavailable)?;
    if metadata.permissions().readonly() { return Err(AgentEditError::SourceUnavailable); }
    Ok(binding)
}

pub(super) fn checked_cell(editor: &Jueony, version: DocumentVersion, cell: CellParagraph) -> Result<&str, AgentEditError> {
    let caret = editor.cell_caret_rect(version, CellTextPosition { paragraph: cell, byte: 0 })
        .map_err(document_error)?;
    if caret.page_index != 0 { return Err(AgentEditError::ChangedContext); }
    editor.cell_paragraph(version, cell).map_err(document_error)
}

/// Date fills may also run beside merged cells. Every seed and destination is still read as an
/// unmerged cell, and the engine accepts only a one-page table whose merged cells tile its grid.
fn validate_date_fill_table(editor: &Jueony, version: DocumentVersion, table: TableAddress) -> Result<(), AgentEditError> {
    let layout = editor.page_layout(version, 0..1).map_err(document_error)?;
    let [page] = layout.pages.as_slice() else { return Err(AgentEditError::InvalidRange); };
    if page.merged_cells.is_empty() {
        return validate_flat_table(editor, version, table);
    }
    if layout.total_pages != 1 || page.tables.len() != 1
        || page.table_cells.iter().chain(&page.merged_cells).any(|region| region.table != table)
    {
        return Err(AgentEditError::InvalidRange);
    }
    for region in &page.table_cells {
        editor.cell_paragraph(version, CellParagraph {
            table, row: region.row, column: region.column, paragraph: 0,
        }).map_err(document_error)?;
    }
    Ok(())
}

pub(super) fn validate_flat_table(editor: &Jueony, version: DocumentVersion, table: TableAddress) -> Result<(), AgentEditError> {
    let layout = editor.page_layout(version, 0..1).map_err(document_error)?;
    let [page] = layout.pages.as_slice() else { return Err(AgentEditError::InvalidRange); };
    if layout.total_pages != 1 || page.tables.len() != 1 || !page.merged_cells.is_empty()
        || page.table_cells.iter().any(|region| region.table != table)
    {
        return Err(AgentEditError::InvalidRange);
    }
    // The shared cell reader rejects contained tables and other controls.
    for region in &page.table_cells {
        editor.cell_paragraph(version, CellParagraph {
            table: table, row: region.row, column: region.column, paragraph: 0,
        }).map_err(document_error)?;
    }
    Ok(())
}
