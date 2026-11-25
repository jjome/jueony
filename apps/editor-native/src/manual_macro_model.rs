use super::*;
use crate::macro_store::{MacroStore, MacroStoreError};
use crate::workspaces::WorkspaceId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ManualTarget {
    Body(TextRange),
    Alignment(Paragraph),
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
        if recipe.manual_exchange_label().is_none() {
            return Err(ManualModelError::InvalidPlan);
        }
        let slot = 1;
        let step = match recipe.commands.as_slice() {
            [Command::Replace { start, end, replacement, .. }] if start == end && !replacement.is_empty() =>
                Step::Insert { slot },
            [Command::Replace { replacement, .. }] if replacement.is_empty() => Step::Delete { slot },
            [Command::Replace { .. }] => Step::Replace { slot },
            [Command::CenterParagraph(_)] => Step::Align { slot, alignment: Alignment::Center },
            [Command::AlignParagraph { target, .. }] => Step::Align { slot, alignment: (*target).try_into()? },
            _ => return Err(ManualModelError::InvalidPlan),
        };
        let prepared = Self {
            owner: editor.host_identity(), context, name: name.into(), recipe, plan: Plan { steps: [step] },
        };
        prepared.check(store, editor, &prepared.context)?;
        Ok(prepared)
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
            ManualTarget::Body(range) => self.recipe.preview_recorded_body(editor, current.version, range.clone())
                .map(|_| ()).map_err(ManualModelError::Replay),
            ManualTarget::Alignment(paragraph) => self.recipe.preview_center_paragraph(editor, current.version, *paragraph)
                .map(|_| ()).map_err(ManualModelError::Replay),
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
        }
        self.0.check(store, editor, current)?;
        Ok(ManualReplayReview(self.0))
    }
}

impl ManualReplayReview {
    pub fn local_review(&self) -> (&str, &str) {
        match self.0.recipe.commands.as_slice() {
            [Command::Replace { start, end, paragraph_before, replacement, .. }] => (&paragraph_before[*start..*end], replacement),
            [Command::CenterParagraph(source)] | [Command::AlignParagraph { source, .. }] =>
                (&source.before_text, self.0.recipe.manual_exchange_label().unwrap_or_default()),
            _ => unreachable!("only approved manual commands reach review"),
        }
    }

    pub fn approve(self) -> ApprovedManualReplay {
        ApprovedManualReplay(self.0)
    }
}

impl ApprovedManualReplay {
    pub fn apply(
        self, store: &MacroStore, editor: &mut Jueony, current: &ManualContext,
    ) -> Result<DocumentVersion, ManualModelError> {
        self.0.check(store, editor, current)?;
        let version = current.version;
        match &current.target {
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
