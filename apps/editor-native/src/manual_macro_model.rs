use super::*;
use crate::macro_store::{MacroDefinition, MacroStore, MacroStoreError};
use crate::workspaces::WorkspaceId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManualTarget {
    Body(TextRange),
    Alignment(Paragraph),
    Table(CellParagraph),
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
        if recipe.manual_exchange_label().is_none() && !matches!(recipe.commands.as_slice(), [Command::InsertSimpleTableRow(_) | Command::InsertSimpleTableColumn(_) | Command::DeleteEmptyTableRow(_) | Command::DeleteEmptyTableColumn(_)]) {
            return Err(ManualModelError::InvalidPlan);
        }
        let slot = 1;
        let step = match recipe.commands.as_slice() {
            [Command::Replace { start, end, replacement, .. }] if start == end && !replacement.is_empty() =>
                Step::Insert { slot },
            [Command::Replace { replacement, .. }] if replacement.is_empty() => Step::Delete { slot },
            [Command::Replace { .. }] => Step::Replace { slot },
            [Command::InsertSimpleTableRow(_)] => Step::InsertEmptyRow { slot },
            [Command::InsertSimpleTableColumn(_)] => Step::InsertEmptyColumn { slot },
            [Command::DeleteEmptyTableRow(_)] => Step::DeleteEmptyRow { slot },
            [Command::DeleteEmptyTableColumn(_)] => Step::DeleteEmptyColumn { slot },
            [Command::CenterParagraph(_)] => Step::Align { slot, alignment: Alignment::Center },
            [Command::AlignParagraph { target, .. }] => Step::Align { slot, alignment: (*target).try_into()? },
            _ => return Err(ManualModelError::InvalidPlan),
        };
        let prepared = Self {
            owner: editor.host_identity(), context, name: name.into(), recipe, plan: Plan { steps: [step] }, save_as: None,
        };
        prepared.check(store, editor, &prepared.context)?;
        Ok(prepared)
    }

    pub fn with_table_recording_destination(mut self, store: &MacroStore, name: &str) -> Result<Self, ManualModelError> {
        if !matches!(self.plan.steps[0], Step::InsertEmptyRow { .. } | Step::InsertEmptyColumn { .. } | Step::DeleteEmptyRow { .. } | Step::DeleteEmptyColumn { .. })
        {
            return Err(ManualModelError::InvalidPlan);
        }
        self.save_as = Some(store.list(self.context.workspace).map_err(ManualModelError::Store)?
            .into_iter().find(|definition| definition.name() == name).ok_or(ManualModelError::ChangedContext)?);
        Ok(self)
    }

    pub fn can_save_table(&self) -> bool {
        matches!(self.context.target, ManualTarget::Table(_))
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
            ManualTarget::Table(cell) => {
                self.table_review(editor, current, *cell)?;
                Ok(())
            }
            ManualTarget::Body(range) => self.recipe.preview_recorded_body(editor, current.version, range.clone())
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Alignment(paragraph) => self.recipe.preview_center_paragraph(editor, current.version, *paragraph)
                .map(|_| ()).map_err(ManualModelError::Replay),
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
                let (_, column, dims) = self.recipe.preview_simple_table_column(editor, context.version, cell, context.format)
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
        if let ManualTarget::Table(cell) = self.0.context.target {
            let (position, dims, row, delete) = self.0.table_review(editor, &self.0.context, cell)?;
            let address = format!("구역 {} · 문단 {} · 표 {} · {}행 {}열", cell.table.anchor.section + 1,
                cell.table.anchor.index + 1, cell.table.control + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
            let axis = if row { "행" } else { "열" };
            let action = if delete { "삭제" } else { "삽입" };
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
    /// Publish a separately requested recording in the same edit transaction.
    /// Normal AI replay uses apply and does not write a new recording.
    pub fn apply_and_save_table_as(
        self, store: &MacroStore, editor: &mut Jueony, current: &ManualContext, name: &str,
    ) -> Result<DocumentVersion, ManualModelError> {
        let Some(destination) = self.0.save_as.as_ref().filter(|definition| definition.name() == name) else {
            return Err(ManualModelError::ChangedContext);
        };
        self.0.check(store, editor, current)?;
        let ManualTarget::Table(cell) = current.target else { return Err(ManualModelError::InvalidPlan) };
        let version = current.version;
        let publish = |recipe: &DocumentMacro| store.insert_recording_for_reviewed_definition(destination, recipe);
        let result = match self.0.plan.steps[0] {
            Step::InsertEmptyRow { .. } => self.0.recipe.preview_simple_table_row(editor, version, cell.table, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell.table, current.format, publish)),
            Step::InsertEmptyColumn { .. } => self.0.recipe.preview_simple_table_column(editor, version, cell, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell, current.format, publish)),
            Step::DeleteEmptyRow { .. } => self.0.recipe.preview_empty_table_row_delete(editor, version, cell, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell, current.format, publish)),
            Step::DeleteEmptyColumn { .. } => self.0.recipe.preview_delete_empty_table_column_macro(editor, version, cell, current.format)
                .and_then(|review| review.approve().apply_with_publication(editor, version, cell, current.format, publish)),
            _ => return Err(ManualModelError::InvalidPlan),
        };
        result.map_err(ManualModelError::Replay)?.map_err(ManualModelError::Store)
    }

    pub fn apply(
        self, store: &MacroStore, editor: &mut Jueony, current: &ManualContext,
    ) -> Result<DocumentVersion, ManualModelError> {
        self.0.check(store, editor, current)?;
        let version = current.version;
        match &current.target {
            ManualTarget::Table(cell) => match self.0.plan.steps[0] {
                Step::InsertEmptyRow { .. } => self.0.recipe.preview_simple_table_row(editor, version, cell.table, current.format)
                    .and_then(|review| review.approve().apply(editor, version, cell.table, current.format))
                    .map(|(receipt, _)| receipt.version).map_err(ManualModelError::Replay),
                Step::InsertEmptyColumn { .. } => self.0.recipe.preview_simple_table_column(editor, version, *cell, current.format)
                    .and_then(|review| review.approve().apply(editor, version, *cell, current.format))
                    .map(|receipt| receipt.version).map_err(ManualModelError::Replay),
                Step::DeleteEmptyRow { .. } => self.0.recipe.preview_empty_table_row_delete(editor, version, *cell, current.format)
                    .and_then(|review| review.approve().apply(editor, version, *cell, current.format))
                    .map_err(ManualModelError::Replay),
                Step::DeleteEmptyColumn { .. } => self.0.recipe.preview_delete_empty_table_column_macro(editor, version, *cell, current.format)
                    .and_then(|review| review.approve().apply_delete(editor, version, *cell, current.format))
                    .map_err(ManualModelError::Replay),
                _ => Err(ManualModelError::InvalidPlan),
            },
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
