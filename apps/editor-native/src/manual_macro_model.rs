use super::*;
use crate::macro_store::{MacroDefinition, MacroStore, MacroStoreError};
use crate::workspaces::WorkspaceId;
use serde::{Deserialize, Serialize};

#[path = "manual_recipe_extension.rs"]
mod recipe_extension;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManualTarget {
    Body(TextRange),
    Alignment(Paragraph),
    Table(CellParagraph),
    InlinePng(crate::BodyObjectAddress),
    Rectangle(crate::RectangleSelection),
    SectionPaper(usize),
    SectionBackground(usize),
    SectionTabs(usize),
    SectionLineNumbers(usize),
    SectionColumns(crate::TextPosition),
    SectionColumnsRemap(crate::TextPosition),
    MasterPosition(crate::TextPosition),
    MasterLine(crate::TextPosition),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManualContext {
    pub workspace: WorkspaceId,
    pub tab: u64,
    pub version: DocumentVersion,
    pub format: DocumentFormat,
    pub target: ManualTarget,
}

#[derive(Debug)]
pub enum ManualModelError {
    ChangedContext,
    InvalidPlan,
    Store(MacroStoreError),
    Replay(ReplayError),
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Alignment {
    Center,
    Left,
    Right,
    Justify,
    Distribute,
}

impl TryFrom<crate::ParagraphAlignment> for Alignment {
    type Error = ManualModelError;

    fn try_from(value: crate::ParagraphAlignment) -> Result<Self, Self::Error> {
        use crate::ParagraphAlignment::*;
        match value {
            Center => Ok(Self::Center),
            Left => Ok(Self::Left),
            Right => Ok(Self::Right),
            Justify => Ok(Self::Justify),
            Distribute => Ok(Self::Distribute),
            Split => Err(ManualModelError::InvalidPlan),
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
enum Step {
    Insert { slot: u8 },
    Delete { slot: u8 },
    Replace { slot: u8 },
    Align { slot: u8, alignment: Alignment },
    InsertEmptyRow { slot: u8 },
    InsertEmptyColumn { slot: u8 },
    DeleteEmptyRow { slot: u8 },
    DeleteEmptyColumn { slot: u8 },
    ReplaceCell { slot: u8 },
    SetCellBold { slot: u8 },
    SetCellAlignment { slot: u8 },
    SetTableRowBreak { slot: u8 },
    SetTableCellBreak { slot: u8 },
    SetTableNoBreak { slot: u8 },
    EnableTableHeadingRepeat { slot: u8 },
    DisableTableHeadingRepeat { slot: u8 },
    ResizeInlinePng { slot: u8 },
    ResizeRectangleAxis { slot: u8 },
    ResizeRectangleSize { slot: u8 },
    SetSectionPageSetup { slot: u8 },
    SetSectionBackground { slot: u8 },
    SetSectionTabs { slot: u8 },
    SetSectionLineNumbers { slot: u8 },
    SetSectionColumns { slot: u8 },
    SetMasterPosition { slot: u8 },
    ReplaceMasterLine { slot: u8 },
    DeleteMasterLine { slot: u8 },
    SetSectionPageBorder { slot: u8 },
    SetSectionParityBackground { slot: u8 },
    CreateMasterLine { slot: u8 },
    SetCellFill { slot: u8 },
    SetCellPadding { slot: u8 },
    SetCellSize { slot: u8 },
    SetTableMargins { slot: u8 },
    ReplaceObjectText { slot: u8 },
    SetPageNumberPosition { slot: u8 },
    SetPageHide { slot: u8 },
    SetSectionGradient { slot: u8 },
    SetSectionPngBackground { slot: u8 },
    InsertSectionBreak { slot: u8 },
    MergeSections { slot: u8 },
    EditTableSpan { slot: u8 },
    ReplaceNestedCellText { slot: u8 },
    ReplaceEquationScript { slot: u8 },
    EditNestedTableSpan { slot: u8 },
    SetRectangleFill { slot: u8 },
    ResizeInlinePicture { slot: u8 },
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    steps: [Step; 1],
}

pub struct PreparedManualRequest {
    context: ManualContext,
    owner: Arc<()>,
    name: String,
    recipe: DocumentMacro,
    plan: Plan,
    save_as: Option<MacroDefinition>,
    source_fingerprint: Option<[u8; 32]>,
}

pub struct ApprovedManualTransmission(PreparedManualRequest);
pub struct ManualReplayReview(PreparedManualRequest);
pub struct ApprovedManualReplay(PreparedManualRequest);

impl PreparedManualRequest {
    pub fn prepare(
        store: &MacroStore, name: &str, editor: &Jueony, context: ManualContext,
    ) -> Result<Self, ManualModelError> {
        let recipe = store.load_recording(context.workspace, name).map_err(ManualModelError::Store)?
            .ok_or(ManualModelError::ChangedContext)?;
        if recipe.manual_exchange_label().is_none() && !matches!(recipe.commands.as_slice(),
            [Command::InsertSimpleTableRow(_) | Command::InsertSimpleTableColumn(_) | Command::InsertLeftTableColumn(_)
                | Command::DeleteEmptyTableRow(_) | Command::DeleteEmptyTableColumn(_) | Command::ReplaceCellParagraph(_)
                | Command::SetCellBold(_) | Command::CenterTableCell(_) | Command::AlignTableCell(_)
                | Command::SetTableRowBreak(_) | Command::SetTableCellBreak(_) | Command::SetTableNoBreak(_)
                | Command::EnableTableHeadingRepeat(_) | Command::DisableTableHeadingRepeat(_)
                | Command::ResizeInlinePng(_)
                | Command::ResizeRectangleAxis(_) | Command::ResizeRectangleSize(_)
                | Command::SetSectionPageSetup(_) | Command::SetSectionBackground(_)
                | Command::SetMasterPosition(_) | Command::SetSectionTabs(_) | Command::SetSectionLineNumbers(_)
                | Command::SetSectionColumns(_) | Command::ReplaceMasterLine(_) | Command::DeleteMasterLine(_)])
        {
            return Err(ManualModelError::InvalidPlan);
        }
        let slot = 1;
        let step = match recipe.commands.as_slice() {
            [Command::Replace { start, end, replacement, .. }] if start == end && !replacement.is_empty() =>
                Step::Insert { slot },
            [Command::Replace { replacement, .. }] if replacement.is_empty() => Step::Delete { slot },
            [Command::Replace { .. }] => Step::Replace { slot },
            [Command::InsertSimpleTableRow(_)] => Step::InsertEmptyRow { slot },
            [Command::InsertSimpleTableColumn(_) | Command::InsertLeftTableColumn(_)] => Step::InsertEmptyColumn { slot },
            [Command::DeleteEmptyTableRow(_)] => Step::DeleteEmptyRow { slot },
            [Command::DeleteEmptyTableColumn(_)] => Step::DeleteEmptyColumn { slot },
            [Command::ReplaceCellParagraph(_)] => Step::ReplaceCell { slot },
            [Command::SetCellBold(_)] => Step::SetCellBold { slot },
            [Command::CenterTableCell(_) | Command::AlignTableCell(_)] if matches!(context.target, ManualTarget::Table(_)) =>
                Step::SetCellAlignment { slot },
            [Command::SetTableRowBreak(_)] => Step::SetTableRowBreak { slot },
            [Command::SetTableCellBreak(_)] => Step::SetTableCellBreak { slot },
            [Command::SetTableNoBreak(_)] => Step::SetTableNoBreak { slot },
            [Command::EnableTableHeadingRepeat(_)] => Step::EnableTableHeadingRepeat { slot },
            [Command::DisableTableHeadingRepeat(_)] => Step::DisableTableHeadingRepeat { slot },
            [Command::ResizeInlinePng(_)] => Step::ResizeInlinePng { slot },
            [Command::ResizeRectangleAxis(_)] => Step::ResizeRectangleAxis { slot },
            [Command::ResizeRectangleSize(_)] => Step::ResizeRectangleSize { slot },
            [Command::SetSectionPageSetup(_)] => Step::SetSectionPageSetup { slot },
            [Command::SetSectionBackground(_)] => Step::SetSectionBackground { slot },
            [Command::SetMasterPosition(_)] => Step::SetMasterPosition { slot },
            [Command::ReplaceMasterLine(_)] if matches!(context.target, ManualTarget::MasterLine(_))
                => Step::ReplaceMasterLine { slot },
            [Command::DeleteMasterLine(_)] if matches!(context.target, ManualTarget::MasterLine(_))
                => Step::DeleteMasterLine { slot },
            [Command::SetSectionTabs(_)] => Step::SetSectionTabs { slot },
            [Command::SetSectionLineNumbers(_)] if context.format == DocumentFormat::Hwpx
                && matches!(context.target, ManualTarget::SectionLineNumbers(_)) => Step::SetSectionLineNumbers { slot },
            [Command::SetSectionColumns(_)] if matches!(context.target, ManualTarget::SectionColumns(_) | ManualTarget::SectionColumnsRemap(_))
                => Step::SetSectionColumns { slot },
            [Command::CenterParagraph(_)] => Step::Align { slot, alignment: Alignment::Center },
            [Command::AlignParagraph { target, .. }] => Step::Align { slot, alignment: (*target).try_into()? },
            _ => recipe_extension::step(&recipe, &context.target, slot).ok_or(ManualModelError::InvalidPlan)?,
        };
        let source_fingerprint = match step {
            Step::ReplaceCell { .. } => {
                let ManualTarget::Table(cell) = context.target else { return Err(ManualModelError::ChangedContext) };
                Some(review_flat_cell(&recipe, editor, &context, cell)?)
            }
            Step::SetTableRowBreak { .. } | Step::SetTableCellBreak { .. } | Step::SetTableNoBreak { .. }
            | Step::EnableTableHeadingRepeat { .. } | Step::DisableTableHeadingRepeat { .. }
            | Step::SetSectionPageSetup { .. } | Step::SetSectionBackground { .. } | Step::SetMasterPosition { .. }
            | Step::SetSectionTabs { .. } | Step::SetSectionLineNumbers { .. } | Step::SetSectionColumns { .. }
            | Step::ReplaceMasterLine { .. } | Step::DeleteMasterLine { .. } => Some(document_fingerprint(editor, &context)?),
            step if recipe_extension::owns(step) => Some(document_fingerprint(editor, &context)?),
            _ => None,
        };
        let prepared = Self {
            owner: editor.host_identity(), context, name: name.into(), recipe, plan: Plan { steps: [step] }, save_as: None, source_fingerprint,
        };
        prepared.check(store, editor, &prepared.context)?;
        Ok(prepared)
    }

    pub fn section_columns_remap_confirmation(
        &self, editor: &Jueony,
    ) -> Result<((usize, usize), [(u8, crate::PageLength); 2]), ManualModelError> {
        let ManualTarget::SectionColumnsRemap(at) = self.context.target else {
            return Err(ManualModelError::InvalidPlan);
        };
        let selected = at.paragraph.section;
        let proposal = self.section_columns_proposal(editor, &self.context, selected)?;
        let recorded = proposal.remapped_from().ok_or(ManualModelError::ChangedContext)?;
        Ok(((recorded, selected), proposal.review()))
    }

    fn section_columns_proposal(
        &self, editor: &Jueony, context: &ManualContext, section: usize,
    ) -> Result<SectionColumnsProposal, ManualModelError> {
        if matches!(context.target, ManualTarget::SectionColumnsRemap(_)) {
            let proposal = self.recipe.preview_section_columns_at_selected_section(editor, context.version, section, context.format)
                .map_err(ManualModelError::Replay)?;
            if proposal.remapped_from().is_none() {
                return Err(ManualModelError::ChangedContext);
            }
            Ok(proposal)
        } else {
            self.recipe.preview_recorded_section_columns(editor, context.version, section, context.format)
                .map_err(ManualModelError::Replay)
        }
    }

    pub fn with_recording_destination(mut self, store: &MacroStore, name: &str) -> Result<Self, ManualModelError> {
        if !self.can_save_recording() {
            return Err(ManualModelError::InvalidPlan);
        }
        self.save_as = Some(store.list(self.context.workspace).map_err(ManualModelError::Store)?
            .into_iter().find(|definition| definition.name() == name).ok_or(ManualModelError::ChangedContext)?);
        Ok(self)
    }

    pub fn can_save_recording(&self) -> bool {
        matches!(self.context.target, ManualTarget::Table(_) | ManualTarget::InlinePng(_) | ManualTarget::Rectangle(_) | ManualTarget::SectionPaper(_) | ManualTarget::SectionBackground(_) | ManualTarget::MasterPosition(_) | ManualTarget::SectionTabs(_) | ManualTarget::SectionLineNumbers(_) | ManualTarget::SectionColumns(_) | ManualTarget::MasterLine(_))
            || recipe_extension::owns(self.plan.steps[0])
    }

    pub fn request_preview(&self) -> Result<String, ManualModelError> {
        serde_json::to_string(&self.plan).map_err(|_| ManualModelError::InvalidPlan)
    }

    pub fn approve_transmission(self) -> ApprovedManualTransmission {
        ApprovedManualTransmission(self)
    }

    fn check(&self, store: &MacroStore, editor: &Jueony, current: &ManualContext) -> Result<(), ManualModelError> {
        if current != &self.context || !Arc::ptr_eq(&self.owner, &editor.host_identity())
            || store.load_recording(current.workspace, &self.name).map_err(ManualModelError::Store)?.as_ref() != Some(&self.recipe)
        {
            return Err(ManualModelError::ChangedContext);
        }
        crate::macro_recipe::check_bound_source(editor, current.version)
            .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(error)))?;
        match &current.target {
            _ if recipe_extension::owns(self.plan.steps[0]) => recipe_extension::check(self, editor, current),
            ManualTarget::Table(cell) if matches!(self.plan.steps[0], Step::ReplaceCell { .. }) => {
                if self.source_fingerprint != Some(review_flat_cell(&self.recipe, editor, current, *cell)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::Table(cell) if matches!(self.plan.steps[0], Step::SetTableRowBreak { .. } | Step::SetTableCellBreak { .. } | Step::SetTableNoBreak { .. }) => {
                self.recipe.preview_recorded_table_row_break(editor, current.version, *cell)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::Table(cell) if matches!(self.plan.steps[0], Step::EnableTableHeadingRepeat { .. } | Step::DisableTableHeadingRepeat { .. }) => {
                let table = editor.comparison_source_table(current.version, 256)
                    .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))?
                    .filter(|table| table.address == cell.table)
                    .ok_or(ManualModelError::ChangedContext)?;
                let [before, _] = self.recipe.preview_recorded_table_heading_repeat(editor, current.version, *cell)
                    .map_err(ManualModelError::Replay)?.review();
                let (rows, _) = table.dimensions;
                if before.header_rows >= rows
                    || table.cells.iter().any(|entry| entry.span != (1, 1) || entry.paragraphs.len() != 1)
                    || self.source_fingerprint != Some(document_fingerprint(editor, current)?)
                {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::Table(cell) if matches!(self.plan.steps[0], Step::SetCellBold { .. }) => self.recipe
                .preview_recorded_cell_bold(editor, current.version, *cell, current.format)
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Table(cell) if matches!(self.plan.steps[0], Step::SetCellAlignment { .. }) => self.recipe
                .preview_recorded_cell_alignment(editor, current.version, *cell, current.format)
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Table(cell) => {
                self.table_review(editor, current, *cell)?;
                Ok(())
            }
            ManualTarget::InlinePng(owner) => self.recipe.preview_recorded_inline_png_resize(editor, current.version, *owner)
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Rectangle(selection) if self.recipe.is_rectangle_size_recording() => self.recipe
                .preview_recorded_rectangle_size(editor, *selection, current.format)
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Rectangle(selection) => self.recipe.preview_recorded_rectangle_resize(editor, *selection, current.format)
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::SectionPaper(section) => {
                self.recipe.preview_recorded_section(editor, current.version, *section)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::SectionBackground(section) => {
                self.recipe.preview_recorded_background(editor, current.version, *section)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::MasterLine(at) => {
                self.recipe.preview_recorded_master_line_edit(editor, current.version, at.paragraph.section, current.format)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::MasterPosition(at) => {
                self.recipe.preview_recorded_master_position(editor, current.version, at.paragraph.section)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::SectionTabs(section) => {
                self.recipe.preview_recorded_section_tabs(editor, current.version, *section)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::SectionColumns(at) | ManualTarget::SectionColumnsRemap(at) => {
                self.section_columns_proposal(editor, current, at.paragraph.section)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::SectionLineNumbers(section) => {
                self.recipe.preview_recorded_section_line_numbers(editor, current.version, *section)
                    .map_err(ManualModelError::Replay)?;
                if self.source_fingerprint != Some(document_fingerprint(editor, current)?) {
                    return Err(ManualModelError::ChangedContext);
                }
                Ok(())
            }
            ManualTarget::Body(range) => self.recipe.preview_recorded_body(editor, current.version, range.clone())
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Alignment(paragraph) => self.recipe.preview_center_paragraph(editor, current.version, *paragraph)
                .map(|_| ()).map_err(ManualModelError::Replay),
        }
    }

    fn preview_fixed_column_insertion(
        &self, editor: &Jueony, context: &ManualContext, cell: CellParagraph,
    ) -> Result<SimpleTableColumnReview, ReplayError> {
        if self.recipe.is_left_table_column_recording() {
            self.recipe.preview_insert_left_table_column(editor, context.version, cell, context.format)
        } else {
            self.recipe.preview_simple_table_column(editor, context.version, cell, context.format)
        }
    }

    fn table_review(&self, editor: &Jueony, context: &ManualContext, cell: CellParagraph)
        -> Result<(u16, crate::TableDimensions, bool, bool), ManualModelError>
    {
        if cell.paragraph != 0 {
            return Err(ManualModelError::ChangedContext);
        }
        match self.plan.steps[0] {
            Step::InsertEmptyRow { .. } => {
                let (_, row, dims) = self.recipe.preview_simple_table_row(editor, context.version, cell.table, context.format)
                    .map_err(ManualModelError::Replay)?.review();
                if cell.row.checked_add(1) != Some(row) { return Err(ManualModelError::ChangedContext); }
                Ok((row, dims, true, false))
            }
            Step::InsertEmptyColumn { .. } => {
                let (_, column, dims) = self.preview_fixed_column_insertion(editor, context, cell)
                    .map_err(ManualModelError::Replay)?.review();
                Ok((column, dims, false, false))
            }
            Step::DeleteEmptyRow { .. } => {
                let (_, dims) = self.recipe.preview_empty_table_row_delete(editor, context.version, cell, context.format)
                    .map_err(ManualModelError::Replay)?.review();
                Ok((cell.row, dims, true, true))
            }
            Step::DeleteEmptyColumn { .. } => {
                let (_, column, dims) = self.recipe.preview_delete_empty_table_column_macro(editor, context.version, cell, context.format)
                    .map_err(ManualModelError::Replay)?.review();
                Ok((column, dims, false, true))
            }
            _ => Err(ManualModelError::InvalidPlan),
        }
    }
}

impl ApprovedManualTransmission {
    pub fn wire_plan(
        &self, store: &MacroStore, editor: &Jueony, current: &ManualContext,
    ) -> Result<String, ManualModelError> {
        self.0.check(store, editor, current)?;
        serde_json::to_string(&self.0.plan).map_err(|_| ManualModelError::InvalidPlan)
    }

    pub fn accept_response(
        self, response: &str, store: &MacroStore, editor: &Jueony, current: &ManualContext,
    ) -> Result<ManualReplayReview, ManualModelError> {
        if response.len() > 512 || serde_json::from_str::<Plan>(response).ok() != Some(self.0.plan) {
            return Err(ManualModelError::InvalidPlan);
        };
        self.0.check(store, editor, current)?;
        Ok(ManualReplayReview(self.0))
    }
}

impl ManualReplayReview {
    pub fn local_review(&self, editor: &Jueony) -> Result<(String, String), ManualModelError> {
        if recipe_extension::owns(self.0.plan.steps[0]) {
            return recipe_extension::review_text(&self.0, editor);
        }
        if let ManualTarget::MasterLine(at) = self.0.context.target {
            let section = at.paragraph.section;
            let version = self.0.context.version;
            let format = self.0.context.format;
            let proposal = self.0.recipe.preview_recorded_master_line_edit(editor, version, section, format)
                .map_err(ManualModelError::Replay)?;
            let style = editor.section_master_line_style(version, section)
                .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))?;
            let kind = match format { DocumentFormat::Hwp => "HWP", DocumentFormat::Hwpx => "HWPX" };
            let weight = if style.bold { "굵게" } else { "보통" };
            let [red, green, blue] = style.color;
            let describe = |text: &str| format!(
                "구역 {} · {kind} · 양쪽 공통 바탕쪽\n위치 ({}, {}) HWPUNIT · 크기 {:.2} pt · #{red:02X}{green:02X}{blue:02X} · {weight}\n{text}",
                section + 1, style.x, style.y, f64::from(style.font_size) / 100.0,
            );
            let (before, after) = proposal.review();
            let after = after.unwrap_or("직접 설정한 바탕쪽 삭제");
            return Ok((describe(before), describe(after)));
        }
        if let ManualTarget::MasterPosition(at) = self.0.context.target {
            let section = at.paragraph.section;
            let version = self.0.context.version;
            let change = self.0.recipe.preview_recorded_master_position(editor, version, section)
                .map_err(ManualModelError::Replay)?.review();
            let text = editor.section_master_line(version, section)
                .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))?
                .ok_or(ManualModelError::ChangedContext)?;
            let describe = |position: crate::PageLength|
                format!("구역 {} · 바탕쪽 가로 위치 {} HWPUNIT\n{text}", section + 1, position.0);
            return Ok((describe(change.before), describe(change.after)));
        }
        if let ManualTarget::SectionColumns(at) | ManualTarget::SectionColumnsRemap(at) = self.0.context.target {
            let section = at.paragraph.section;
            let proposal = self.0.section_columns_proposal(editor, &self.0.context, section)?;
            let [before, after] = proposal.review();
            let describe = |(count, gap): (u8, crate::PageLength)| {
                format!("구역 {} · {} · {count}단 · 간격 {} HWPUNIT", section + 1,
                    match self.0.context.format { DocumentFormat::Hwp => "HWP", DocumentFormat::Hwpx => "HWPX" }, gap.0)
            };
            let before = if let Some(recorded) = proposal.remapped_from() {
                format!("기록된 구역 {}\n현재 선택한 {}", recorded + 1, describe(before))
            } else {
                describe(before)
            };
            return Ok((before, describe(after)));
        }
        if let ManualTarget::SectionLineNumbers(section) = self.0.context.target {
            let version = self.0.context.version;
            let before = editor.section_line_numbers(version, section)
                .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))?;
            let after = self.0.recipe.preview_recorded_section_line_numbers(editor, version, section)
                .map_err(ManualModelError::Replay)?.settings();
            let describe = |settings: crate::SectionLineNumbers| {
                let display = if settings.enabled { "표시" } else { "숨김" };
                let restart = match settings.restart {
                    crate::LineNumberRestart::Page => "쪽",
                    crate::LineNumberRestart::Section => "구역",
                    crate::LineNumberRestart::Continue => "문서",
                };
                format!("구역 {} · 줄 번호 {display}\n{restart}마다 다시 시작 · 시작 {} · 주기 {} · 거리 {} HWPUNIT",
                    section + 1, settings.start, settings.interval, settings.distance)
            };
            return Ok((describe(before), describe(after)));
        }
        if let ManualTarget::SectionTabs(section) = self.0.context.target {
            let (before, after) = self.0.recipe.preview_recorded_section_tabs(editor, self.0.context.version, section)
                .map_err(ManualModelError::Replay)?.review();
            let describe = |spacing: crate::PageLength| format!("구역 {} · 기본 탭 간격 {} HWPUNIT", section + 1, spacing.0);
            return Ok((describe(before), describe(after)));
        }
        if let ManualTarget::SectionBackground(section) = self.0.context.target {
            let change = self.0.recipe.preview_recorded_background(editor, self.0.context.version, section)
                .map_err(ManualModelError::Replay)?.review();
            let describe = |color: Option<[u8; 3]>| {
                let fill = color.map_or_else(|| "배경 없음".into(), |[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"));
                format!("구역 {} · 모든 쪽\n{fill}", section + 1)
            };
            return Ok((describe(change.before), describe(change.after)));
        }
        if let ManualTarget::SectionPaper(section) = self.0.context.target {
            let change = self.0.recipe.preview_recorded_section(editor, self.0.context.version, section)
                .map_err(ManualModelError::Replay)?.review();
            let describe = |setup: crate::SectionPageSetup| {
                let direction = match setup.orientation {
                    crate::PageOrientation::Portrait => "세로",
                    crate::PageOrientation::Landscape => "가로",
                };
                let margins = setup.margins;
                format!("구역 {} · 용지 {} × {} ({direction})\n여백 왼쪽 {} / 오른쪽 {} / 위 {} / 아래 {}\n머리말 {} / 꼬리말 {} / 제본 {} HWPUNIT",
                    section + 1, setup.paper_width.0, setup.paper_height.0, margins.left.0, margins.right.0,
                    margins.top.0, margins.bottom.0, margins.header.0, margins.footer.0, margins.gutter.0)
            };
            return Ok((describe(change.before), describe(change.after)));
        }
        if let ManualTarget::Rectangle(selection) = self.0.context.target {
            let owner = selection.owner;
            let location = format!(
                "{}쪽 · 구역 {} · 문단 {} · 사각형 {}",
                selection.page + 1, owner.anchor.section + 1, owner.anchor.index + 1, owner.control + 1,
            );
            if self.0.recipe.is_rectangle_size_recording() {
                let (before, after) = self.0.recipe.preview_recorded_rectangle_size(
                    editor, selection, self.0.context.format,
                ).map_err(ManualModelError::Replay)?.review();
                let describe = |size: (crate::PageLength, crate::PageLength)| format!(
                    "{location}\n너비 {} × 높이 {} HWPUNIT", size.0.0, size.1.0,
                );
                return Ok((describe(before), describe(after)));
            }
            let (axis, before, after) = self.0.recipe.preview_recorded_rectangle_resize(
                editor, selection, self.0.context.format,
            ).map_err(ManualModelError::Replay)?.review();
            let axis = match axis {
                crate::RectangleAxis::Width => "너비",
                crate::RectangleAxis::Height => "높이",
            };
            let describe = |extent: crate::PageLength| format!("{location}\n{axis} {} HWPUNIT", extent.0);
            return Ok((describe(before), describe(after)));
        }
        if let ManualTarget::InlinePng(owner) = self.0.context.target {
            let [before, after] = self.0.recipe.preview_recorded_inline_png_resize(
                editor, self.0.context.version, owner,
            ).map_err(ManualModelError::Replay)?.review();
            let describe = |size: (crate::PageLength, crate::PageLength)| format!(
                "구역 {} · 문단 {} · 인라인 PNG {}\n너비 {} × 높이 {} HWPUNIT",
                owner.anchor.section + 1, owner.anchor.index + 1, owner.control + 1,
                size.0.0, size.1.0,
            );
            return Ok((describe(before), describe(after)));
        }
        if let [Command::ReplaceCellParagraph(change)] = self.0.recipe.commands.as_slice() {
            let cell = change.target;
            let label = format!("구역 {} · 문단 {} · 표 {} · {}행 {}열", cell.table.anchor.section + 1,
                cell.table.anchor.index + 1, cell.table.control + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
            return Ok((format!("{label}\n{}", change.before), format!("{label}\n{}", change.after)));
        }
        if let ManualTarget::Table(cell) = self.0.context.target {
            if matches!(self.0.plan.steps[0], Step::SetCellBold { .. }) {
                return self.0.recipe.preview_recorded_cell_bold(editor, self.0.context.version, cell, self.0.context.format)
                    .map(|proposal| proposal.review_text(cell)).map_err(ManualModelError::Replay);
            }
            if matches!(self.0.plan.steps[0], Step::SetCellAlignment { .. }) {
                let version = self.0.context.version;
                let proposal = self.0.recipe.preview_recorded_cell_alignment(editor, version, cell, self.0.context.format)
                    .map_err(ManualModelError::Replay)?;
                let text = editor.cell_paragraph(version, cell)
                    .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))?;
                return Ok(proposal.review_text(text));
            }
            if matches!(self.0.plan.steps[0], Step::EnableTableHeadingRepeat { .. } | Step::DisableTableHeadingRepeat { .. }) {
                let [before, after] = self.0.recipe.preview_recorded_table_heading_repeat(editor, self.0.context.version, cell)
                    .map_err(ManualModelError::Replay)?.review();
                let describe = |settings: crate::TablePagination| format!(
                    "구역 {} · 문단 {} · 표 {} · {}행 {}열\n제목 행 {}개 · 반복 {}",
                    cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
                    u32::from(cell.row) + 1, u32::from(cell.column) + 1, settings.header_rows,
                    if settings.repeat_header { "켜짐" } else { "꺼짐" },
                );
                return Ok((describe(before), describe(after)));
            }
            if matches!(self.0.plan.steps[0], Step::SetTableRowBreak { .. } | Step::SetTableCellBreak { .. } | Step::SetTableNoBreak { .. }) {
                let (before, after) = self.0.recipe.preview_recorded_table_row_break(editor, self.0.context.version, cell)
                    .map_err(ManualModelError::Replay)?.review();
                let label = |mode| match mode {
                    crate::TablePageBreak::None => "나누지 않음",
                    crate::TablePageBreak::Cell => "셀 단위",
                    crate::TablePageBreak::Row => "행 단위",
                };
                let address = format!("구역 {} · 문단 {} · 표 {} · {}행 {}열", cell.table.anchor.section + 1,
                    cell.table.anchor.index + 1, cell.table.control + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
                return Ok((format!("{address}\n쪽 나눔: {}", label(before)), format!("{address}\n쪽 나눔: {}", label(after))));
            }
            let (position, dims, row, delete) = self.0.table_review(editor, &self.0.context, cell)?;
            let address = format!("구역 {} · 문단 {} · 표 {} · {}행 {}열", cell.table.anchor.section + 1,
                cell.table.anchor.index + 1, cell.table.control + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
            let axis = if row { "행" } else { "열" };
            let action = if delete { "삭제" }
                else if self.0.recipe.is_left_table_column_recording() { "왼쪽 삽입" }
                else { "삽입" };
            let prior = |count: u16, changed: bool| if delete { count + u16::from(changed) } else { count - u16::from(changed) };
            let (rows, columns) = (prior(dims.rows, row), prior(dims.columns, !row));
            return Ok((format!("{address}\n{rows}행 × {columns}열"), format!("{address}\n{}{axis} 위치에 빈 {axis} {action} · {}행 × {}열",
                u32::from(position) + 1, dims.rows, dims.columns)));
        }
        let (before, after) = match self.0.recipe.commands.as_slice() {
            [Command::Replace { start, end, paragraph_before, replacement, .. }] => (&paragraph_before[*start..*end], replacement.as_str()),
            [Command::CenterParagraph(source)] | [Command::AlignParagraph { source, .. }] =>
                (source.before_text.as_str(), self.0.recipe.manual_exchange_label().unwrap_or_default()),
            _ => return Err(ManualModelError::InvalidPlan),
        };
        Ok((before.into(), after.into()))
    }

    pub fn approve(self) -> ApprovedManualReplay {
        ApprovedManualReplay(self.0)
    }
}

impl ApprovedManualReplay {
    pub fn inserts_left_table_column(&self) -> bool {
        self.0.recipe.is_left_table_column_recording()
    }

    /// Publish a separately requested recording in the same edit transaction.
    /// Normal AI replay uses apply and does not write a new recording.
    pub fn apply_and_save_as(
        self, store: &MacroStore, editor: &mut Jueony, current: &ManualContext, name: &str,
    ) -> Result<DocumentVersion, ManualModelError> {
        let Some(destination) = self.0.save_as.as_ref().filter(|definition| definition.name() == name) else {
            return Err(ManualModelError::ChangedContext);
        };
        self.0.check(store, editor, current)?;
        let version = current.version;
        let publish = |recipe: &DocumentMacro| store.insert_recording_for_reviewed_definition(destination, recipe);
        if recipe_extension::owns(self.0.plan.steps[0]) {
            return recipe_extension::apply_and_save(&self.0, editor, current, publish)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::InlinePng(owner) = current.target {
            return self.0.recipe.preview_recorded_inline_png_resize(editor, version, owner)
                .and_then(|review| review.approve().record(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::Rectangle(selection) = current.target {
            if self.0.recipe.is_rectangle_size_recording() {
                return self.0.recipe.preview_recorded_rectangle_size(editor, selection, current.format)
                    .and_then(|review| review.approve().record(editor, selection, publish))
                    .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
            }
            return self.0.recipe.preview_recorded_rectangle_resize(editor, selection, current.format)
                .and_then(|review| review.approve().record(editor, selection, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::SectionPaper(section) = current.target {
            return self.0.recipe.preview_recorded_section(editor, version, section)
                .and_then(|review| review.approve().record(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::SectionBackground(section) = current.target {
            return self.0.recipe.preview_recorded_background(editor, version, section)
                .and_then(|review| review.approve().record(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::MasterLine(at) = current.target {
            return self.0.recipe.preview_recorded_master_line_edit(editor, version, at.paragraph.section, current.format)
                .and_then(|review| review.approve().apply(editor, version, Some(publish)))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::MasterPosition(at) = current.target {
            return self.0.recipe.preview_recorded_master_position(editor, version, at.paragraph.section)
                .and_then(|review| review.approve().apply_with_recording(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::SectionTabs(section) = current.target {
            return self.0.recipe.preview_recorded_section_tabs(editor, version, section)
                .and_then(|review| review.approve().record(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::SectionColumns(at) = current.target {
            return self.0.recipe.preview_recorded_section_columns(editor, version, at.paragraph.section, current.format)
                .and_then(|review| review.approve().record(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        if let ManualTarget::SectionLineNumbers(section) = current.target {
            return self.0.recipe.preview_recorded_section_line_numbers(editor, version, section)
                .and_then(|review| review.approve().record(editor, version, publish))
                .map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store);
        }
        let ManualTarget::Table(cell) = current.target else { return Err(ManualModelError::InvalidPlan) };
        let result = match self.0.plan.steps[0] {
            Step::InsertEmptyRow { .. } => self.0.recipe.preview_simple_table_row(editor, version, cell.table, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell.table, current.format, publish)),
            Step::InsertEmptyColumn { .. } => self.0.preview_fixed_column_insertion(editor, current, cell)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell, current.format, publish)),
            Step::DeleteEmptyRow { .. } => self.0.recipe.preview_empty_table_row_delete(editor, version, cell, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell, current.format, publish)),
            Step::DeleteEmptyColumn { .. } => self.0.recipe.preview_delete_empty_table_column_macro(editor, version, cell, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell, current.format, publish)),
            Step::EnableTableHeadingRepeat { .. } | Step::DisableTableHeadingRepeat { .. } =>
                self.0.recipe.preview_recorded_table_heading_repeat(editor, version, cell)
                .and_then(|review| review.approve().record(editor, version, publish)),
            Step::SetTableRowBreak { .. } | Step::SetTableCellBreak { .. } | Step::SetTableNoBreak { .. } =>
                self.0.recipe.preview_recorded_table_row_break(editor, version, cell)
                .and_then(|review| review.approve().record(editor, version, publish)),
            Step::SetCellBold { .. } => self.0.recipe.preview_recorded_cell_bold(editor, version, cell, current.format)
                .and_then(|review| review.approve().record(editor, version, publish)),
            Step::SetCellAlignment { .. } => self.0.recipe.preview_recorded_cell_alignment(editor, version, cell, current.format)
                .and_then(|review| review.apply_confirmed(editor, version, cell, current.format, Some(publish))),
            Step::ReplaceCell { .. } => {
                let request = cell_request(&self.0.recipe, version)?;
                editor.replace_cell_text_with_recording(request, || publish(&self.0.recipe))
                    .map_err(document_error).map_err(ReplayError::Recipe)
            }
            _ => return Err(ManualModelError::InvalidPlan),
        };
        result.map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store)
    }

    pub fn apply(
        self, store: &MacroStore, editor: &mut Jueony, current: &ManualContext,
    ) -> Result<DocumentVersion, ManualModelError> {
        self.0.check(store, editor, current)?;
        let version = current.version;
        if recipe_extension::owns(self.0.plan.steps[0]) {
            return recipe_extension::apply(&self.0, editor, current);
        }
        match &current.target {
            ManualTarget::Table(cell) => match self.0.plan.steps[0] {
                Step::InsertEmptyRow { .. } => self.0.recipe.preview_simple_table_row(editor, version, cell.table, current.format)
                    .and_then(|review| review.approve().apply(editor, version, cell.table, current.format))
                    .map(|(receipt, _)| receipt.version).map_err(ManualModelError::Replay),
                Step::InsertEmptyColumn { .. } => self.0.preview_fixed_column_insertion(editor, current, *cell)
                    .and_then(|review| review.approve().apply(editor, version, *cell, current.format))
                    .map(|receipt| receipt.version).map_err(ManualModelError::Replay),
                Step::DeleteEmptyRow { .. } => self.0.recipe.preview_empty_table_row_delete(editor, version, *cell, current.format)
                    .and_then(|review| review.approve().apply(editor, version, *cell, current.format))
                    .map_err(ManualModelError::Replay),
                Step::DeleteEmptyColumn { .. } => self.0.recipe.preview_delete_empty_table_column_macro(editor, version, *cell, current.format)
                    .and_then(|review| review.approve().apply_delete(editor, version, *cell, current.format))
                    .map_err(ManualModelError::Replay),
                Step::EnableTableHeadingRepeat { .. } | Step::DisableTableHeadingRepeat { .. } =>
                    self.0.recipe.preview_recorded_table_heading_repeat(editor, version, *cell)
                    .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
                Step::SetTableRowBreak { .. } | Step::SetTableCellBreak { .. } | Step::SetTableNoBreak { .. } =>
                    self.0.recipe.preview_recorded_table_row_break(editor, version, *cell)
                    .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
                Step::SetCellBold { .. } => self.0.recipe.preview_recorded_cell_bold(editor, version, *cell, current.format)
                    .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
                Step::SetCellAlignment { .. } => self.0.recipe.preview_recorded_cell_alignment(editor, version, *cell, current.format)
                    .and_then(|review| review.apply_confirmed(
                        editor, version, *cell, current.format, None::<fn(&DocumentMacro) -> Result<(), ManualModelError>>,
                    )).map_err(ManualModelError::Replay)?,
                Step::ReplaceCell { .. } => {
                    let request = cell_request(&self.0.recipe, version)?;
                    editor.replace_cell_text(request).map(|receipt| receipt.version)
                        .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))
                }
                _ => Err(ManualModelError::InvalidPlan),
            },
            ManualTarget::InlinePng(owner) => self.0.recipe.preview_recorded_inline_png_resize(editor, version, *owner)
                .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
            ManualTarget::Rectangle(selection) if self.0.recipe.is_rectangle_size_recording() => self.0.recipe
                .preview_recorded_rectangle_size(editor, *selection, current.format)
                .and_then(|review| review.approve().apply(editor, *selection)).map_err(ManualModelError::Replay),
            ManualTarget::Rectangle(selection) => self.0.recipe.preview_recorded_rectangle_resize(editor, *selection, current.format)
                .and_then(|review| review.approve().apply(editor, *selection)).map_err(ManualModelError::Replay),
            ManualTarget::SectionPaper(section) => self.0.recipe.preview_recorded_section(editor, version, *section)
                .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
            ManualTarget::SectionBackground(section) => self.0.recipe.preview_recorded_background(editor, version, *section)
                .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
            ManualTarget::MasterLine(at) => self.0.recipe.preview_recorded_master_line_edit(editor, version, at.paragraph.section, current.format)
                .and_then(|review| review.approve().apply(
                    editor, version, None::<fn(&DocumentMacro) -> Result<(), ManualModelError>>,
                )).map_err(ManualModelError::Replay)?,
            ManualTarget::MasterPosition(at) => self.0.recipe.preview_recorded_master_position(editor, version, at.paragraph.section)
                .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
            ManualTarget::SectionTabs(section) => self.0.recipe.preview_recorded_section_tabs(editor, version, *section)
                .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
            ManualTarget::SectionColumns(at) | ManualTarget::SectionColumnsRemap(at) =>
                self.0.section_columns_proposal(editor, current, at.paragraph.section)?
                    .approve().apply(editor, version).map_err(ManualModelError::Replay),
            ManualTarget::SectionLineNumbers(section) => self.0.recipe.preview_recorded_section_line_numbers(editor, version, *section)
                .and_then(|review| review.approve().apply(editor, version)).map_err(ManualModelError::Replay),
            ManualTarget::Body(range) => {
                let pending = self.0.recipe.preview_recorded_body(editor, version, range.clone())
                    .map_err(ManualModelError::Replay)?.approve();
                DocumentMacro::default().record_approved_body(editor, version, pending)
                    .map_err(ManualModelError::Replay)
            }
            ManualTarget::Alignment(paragraph) => self.0.recipe.preview_center_paragraph(editor, version, *paragraph)
                .map_err(ManualModelError::Replay)?.approve().apply(editor, version, *paragraph)
                .map_err(ManualModelError::Replay),
        }
    }
}

fn document_fingerprint(editor: &Jueony, context: &ManualContext) -> Result<[u8; 32], ManualModelError> {
    let bytes = editor.encode_document(context.version, context.format)
        .map_err(|error| ManualModelError::Replay(ReplayError::Recipe(document_error(error))))?;
    Ok(Sha256::digest(bytes).into())
}

fn cell_request(recipe: &DocumentMacro, version: DocumentVersion) -> Result<ReplaceCellText<'_>, ManualModelError> {
    let [Command::ReplaceCellParagraph(change)] = recipe.commands.as_slice() else {
        return Err(ManualModelError::InvalidPlan);
    };
    Ok(ReplaceCellText { version, range: CellTextRange { paragraph: change.target, bytes: 0..change.before.len() }, replacement: &change.after })
}

fn review_flat_cell(recipe: &DocumentMacro, editor: &Jueony, context: &ManualContext, cell: CellParagraph)
    -> Result<[u8; 32], ManualModelError>
{
    let failure = |error| ManualModelError::Replay(ReplayError::Recipe(document_error(error)));
    let proposal = recipe.preview_recorded_cell(editor, context.version, cell).map_err(ManualModelError::Replay)?;
    let change = proposal.review();
    if cell.paragraph != 0 || change.before.is_empty() || change.after.is_empty() || change.before == change.after
        || change.after.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
    {
        return Err(ManualModelError::InvalidPlan);
    }
    let table = editor.comparison_source_table(context.version, 256).map_err(failure)?
        .filter(|table| table.address == cell.table)
        .ok_or(ManualModelError::ChangedContext)?;
    if table.cells.iter().any(|entry| entry.span != (1, 1) || entry.paragraphs.len() != 1) {
        return Err(ManualModelError::ChangedContext);
    }
    let bytes = editor.encode_document(context.version, context.format).map_err(failure)?;
    let mut copy = crate::open();
    let source = copy.open_document(&bytes).map_err(failure)?;
    let geometry = cell_geometry(&copy, source, cell).map_err(ManualModelError::Replay)?;
    let properties = |editor: &Jueony, version, cell| -> Result<_, crate::DocumentError> {
        use crate::CellCharacterFormat::{Bold, FontSize, TextColor};
        Ok((editor.cell_alignment(version, cell)?, [
            editor.cell_character_format(version, cell, Bold(false))?,
            editor.cell_character_format(version, cell, FontSize(0))?,
            editor.cell_character_format(version, cell, TextColor([0; 3]))?,
        ]))
    };
    let styled_cells: Vec<_> = table.cells.iter()
        .filter(|entry| !entry.paragraphs[0].is_empty())
        .map(|entry| CellParagraph { row: entry.start.0, column: entry.start.1, ..cell })
        .map(|address| properties(&copy, source, address).map(|style| (address, style)))
        .collect::<Result<_, _>>().map_err(failure)?;
    let edited = copy.replace_cell_text(cell_request(recipe, source)?).map_err(failure)?.version;
    let saved = copy.encode_document(edited, context.format).map_err(failure)?;
    let reopened = copy.open_document(&saved).map_err(failure)?;
    let result = copy.comparison_source_table(reopened, 256).map_err(failure)?
        .filter(|result| result.address == table.address && result.dimensions == table.dimensions)
        .ok_or(ManualModelError::ChangedContext)?;
    if result.cells.len() != table.cells.len()
        || !result.cells.iter().zip(&table.cells).all(|(after, before)| {
            let expected = if before.start == (cell.row, cell.column) { change.after.as_str() } else { before.paragraphs[0] };
            after.start == before.start && after.span == before.span && after.paragraphs == [expected]
        })
        || cell_geometry(&copy, reopened, cell).map_err(ManualModelError::Replay)? != geometry
    {
        return Err(ManualModelError::ChangedContext);
    }
    for (address, style) in styled_cells {
        if properties(&copy, reopened, address).map_err(failure)? != style {
            return Err(ManualModelError::ChangedContext);
        }
    }
    Ok(Sha256::digest(&bytes).into())
}
