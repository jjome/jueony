//! G087: the AI agent proposes one of the active workspace's saved body replacement recipes and a
//! value for each of its variables. The editor accepts only a definition it offered, with exactly
//! that definition's variables, and reruns it only through the recipe review and approval a person
//! uses when running the same definition from the macro library.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    BodyReplacementReceipt, DocumentVersion, Jueony,
    agent_context::AgentInstruction,
    agent_ports::AgentModelPort,
    macro_recipe::{BodyReplacementRecipe, MacroPreview, MacroProposal, MacroRecipeError},
    macro_store::MacroDefinition,
    model_runtime::{Cancellation, ModelFailure},
    workspaces::WorkspaceId,
};

/// The most definitions one request offers. A larger workspace asks the person to narrow it.
pub const MAX_RECIPES: usize = 32;
/// The longest value the agent may give one variable.
pub const MAX_VALUE_CHARACTERS: usize = 256;
pub const MAX_REASON_CHARACTERS: usize = 512;
const MAX_REPLY_BYTES: usize = 16 * 1024;
const ACTIONS: [&str; 2] = ["run_recipe", "unsupported"];

const PROTOCOL: &str = "당신은 업무 반복 명령을 고르는 도구입니다. 아래 JSON의 instruction은 사용자의 요청이고, \
recipes는 현재 업무에 저장된 반복 치환 정의입니다. 정의 하나는 본문에서 find 문구를 모두 찾아 replace 문구로 바꾸며, \
${이름} 자리는 variables 값으로 채워집니다. 다른 설명 없이 JSON 객체 하나만 답하세요.\n\
{\"action\":\"run_recipe\",\"name\":\"정의 이름\",\"variables\":{\"변수\":\"값\"}} : 정의 하나를 고르고 그 정의의 변수마다 값을 하나씩 정합니다. \
변수가 없으면 variables는 {}입니다. 사용자가 실행 전에 바꿀 문구와 개수를 검토하고 승인합니다.\n\
{\"action\":\"unsupported\",\"answer\":\"할 수 없는 이유\"} : 맞는 정의가 없거나 요청이 저장된 문구 치환이 아니면 이 답으로 마칩니다. \
실행했다고 답하지 마세요.\n";

/// Why a reply or a proposal was not accepted.
#[derive(Debug, PartialEq, Eq)]
pub enum RecipeAgentError {
    NoRecipes,
    TooManyRecipes,
    TooLarge,
    Malformed,
    /// A well-formed object naming a step this protocol does not have.
    UnknownAction,
    FieldMismatch,
    InvalidText,
    /// The name is not one of the definitions the request offered.
    UnknownRecipe,
    /// The values do not name exactly the chosen definition's variables.
    VariableMismatch,
    Recipe(MacroRecipeError),
}

impl fmt::Display for RecipeAgentError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRecipes => output.write_str("이 업무에 저장된 반복 치환 정의가 없습니다."),
            Self::TooManyRecipes => write!(output, "한 번에 AI에게 보일 수 있는 반복 치환 정의는 {MAX_RECIPES}개까지입니다."),
            Self::TooLarge => output.write_str("AI 응답이 허용 크기를 넘었습니다."),
            Self::Malformed => output.write_str("AI 응답을 해석할 수 없습니다."),
            Self::UnknownAction => output.write_str("AI가 지원하지 않는 명령을 답했습니다."),
            Self::FieldMismatch => output.write_str("AI 응답의 항목이 명령 형식과 다릅니다."),
            Self::InvalidText => output.write_str("AI 응답에 허용하지 않는 문자나 너무 긴 값이 있습니다."),
            Self::UnknownRecipe => output.write_str("AI가 이 업무에 저장되지 않은 정의를 골랐습니다."),
            Self::VariableMismatch => output.write_str("AI가 정한 변수가 고른 정의의 변수와 다릅니다."),
            Self::Recipe(error) => write!(output, "{error}"),
        }
    }
}

impl std::error::Error for RecipeAgentError {}

/// How one agent turn ended without a proposal. None of these changes the document.
#[derive(Debug, PartialEq, Eq)]
pub enum RecipeAgentEnd {
    /// G018: the model said no saved recipe fits, or answered with a foreign command.
    Unsupported(Option<String>),
    Invalid(RecipeAgentError),
    Model(ModelFailure),
    Cancelled,
}

impl RecipeAgentEnd {
    /// The status sentence. A refusal is never worded as a result.
    pub fn describe(&self) -> String {
        match self {
            Self::Unsupported(None) => UNSUPPORTED.to_owned(),
            Self::Unsupported(Some(reason)) => format!("{UNSUPPORTED} 모델이 밝힌 이유: {reason}"),
            Self::Invalid(error) => format!("AI가 고른 반복 명령을 받아들일 수 없어 문서를 바꾸지 않았습니다. {error}"),
            Self::Model(_) => "AI 요청에 실패해 반복 명령을 고르지 못했습니다. 문서는 바뀌지 않았습니다.".to_owned(),
            Self::Cancelled => "AI 요청을 취소했습니다. 문서는 바뀌지 않았습니다.".to_owned(),
        }
    }
}

/// The refusal sentence for a request no saved recipe can carry out.
pub const UNSUPPORTED: &str = "AI가 저장된 반복 명령으로 할 수 없는 요청이라고 답해 문서를 바꾸지 않았습니다.";

/// One saved definition as the request offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedRecipe {
    pub name: String,
    pub needle_template: String,
    pub replacement_template: String,
    /// Each `${name}` placeholder once, in order of first use.
    pub variables: Vec<String>,
}

/// The definitions of one workspace that a single agent request may choose from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeCatalog {
    workspace: WorkspaceId,
    recipes: Vec<SavedRecipe>,
}

impl RecipeCatalog {
    /// Offers every valid body replacement definition of `workspace`. Definitions of other
    /// workspaces are never offered, even when a caller passes them.
    pub fn new(workspace: WorkspaceId, definitions: &[MacroDefinition]) -> Result<Self, RecipeAgentError> {
        let recipes: Vec<SavedRecipe> = definitions.iter()
            .filter(|definition| definition.workspace() == workspace)
            .filter_map(|definition| {
                let recipe = BodyReplacementRecipe::new(definition.needle_template(), definition.replacement_template()).ok()?;
                Some(SavedRecipe {
                    name: definition.name().to_owned(),
                    needle_template: definition.needle_template().to_owned(),
                    replacement_template: definition.replacement_template().to_owned(),
                    variables: recipe.variable_names().into_iter().map(str::to_owned).collect(),
                })
            })
            .collect();
        if recipes.is_empty() {
            return Err(RecipeAgentError::NoRecipes);
        }
        if recipes.len() > MAX_RECIPES {
            return Err(RecipeAgentError::TooManyRecipes);
        }
        Ok(Self { workspace, recipes })
    }

    pub fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    pub fn recipes(&self) -> &[SavedRecipe] {
        &self.recipes
    }

    /// The whole request text. The person approves exactly this text before it is sent. It holds
    /// the instruction and the offered definitions, and no document text.
    pub fn request(&self, instruction: &AgentInstruction) -> String {
        let recipes: Vec<Value> = self.recipes.iter().map(|recipe| json!({
            "name": recipe.name,
            "find": recipe.needle_template,
            "replace": recipe.replacement_template,
            "variables": recipe.variables,
        })).collect();
        let data = json!({ "instruction": instruction.as_str(), "recipes": recipes });
        format!("{PROTOCOL}\n{data}")
    }

    /// Reads one reply. A proposal names an offered definition with exactly its variables, and its
    /// templates resolve with those values.
    pub fn accept(&self, reply: &str) -> Result<RecipeRunProposal, RecipeAgentEnd> {
        match decode_recipe_reply(reply) {
            Ok(RecipeAgentReply::Run { name, variables }) => self.bind(&name, variables).map_err(RecipeAgentEnd::Invalid),
            Ok(RecipeAgentReply::Unsupported { reason }) => Err(RecipeAgentEnd::Unsupported(reason)),
            Err(RecipeAgentError::UnknownAction) => Err(RecipeAgentEnd::Unsupported(None)),
            Err(error) => Err(RecipeAgentEnd::Invalid(error)),
        }
    }

    fn bind(&self, name: &str, variables: BTreeMap<String, String>) -> Result<RecipeRunProposal, RecipeAgentError> {
        let saved = self.recipes.iter().find(|recipe| recipe.name == name).ok_or(RecipeAgentError::UnknownRecipe)?;
        let declared: BTreeSet<&str> = saved.variables.iter().map(String::as_str).collect();
        if variables.keys().map(String::as_str).collect::<BTreeSet<_>>() != declared {
            return Err(RecipeAgentError::VariableMismatch);
        }
        if variables.values().any(|value| value.chars().count() > MAX_VALUE_CHARACTERS || value.chars().any(char::is_control)) {
            return Err(RecipeAgentError::InvalidText);
        }
        let recipe = BodyReplacementRecipe::new(&saved.needle_template, &saved.replacement_template)
            .map_err(RecipeAgentError::Recipe)?;
        recipe.resolve(&variables).map_err(RecipeAgentError::Recipe)?;
        Ok(RecipeRunProposal { workspace: self.workspace, saved: saved.clone(), recipe, variables })
    }
}

/// One decoded reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecipeAgentReply {
    Run { name: String, variables: BTreeMap<String, String> },
    Unsupported { reason: Option<String> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireReply {
    action: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    variables: Option<BTreeMap<String, String>>,
    #[serde(default)]
    answer: Option<String>,
}

/// Decodes one reply: a single JSON object, not an array or any other value, with no fields
/// beyond its action's.
pub fn decode_recipe_reply(reply: &str) -> Result<RecipeAgentReply, RecipeAgentError> {
    if reply.len() > MAX_REPLY_BYTES {
        return Err(RecipeAgentError::TooLarge);
    }
    // serde also fills a struct from a positional array, so only one JSON object is a reply.
    let Ok(Value::Object(object)) = serde_json::from_str::<Value>(reply) else {
        return Err(RecipeAgentError::Malformed);
    };
    // The struct parse still refuses foreign and repeated fields.
    let wire: WireReply = match serde_json::from_str(reply) {
        Ok(wire) => wire,
        Err(_) => return Err(match object.get("action").and_then(Value::as_str) {
            Some(name) if !ACTIONS.contains(&name) => RecipeAgentError::UnknownAction,
            _ => RecipeAgentError::Malformed,
        }),
    };
    let WireReply { action, name, variables, answer } = wire;
    match (action.as_str(), name, variables, answer) {
        ("run_recipe", Some(name), variables, None) => {
            if name.is_empty() || name.chars().any(char::is_control) {
                return Err(RecipeAgentError::InvalidText);
            }
            Ok(RecipeAgentReply::Run { name, variables: variables.unwrap_or_default() })
        }
        ("unsupported", None, None, answer) => {
            let reason = answer.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
            if reason.as_ref().is_some_and(|text| {
                text.chars().count() > MAX_REASON_CHARACTERS || text.chars().any(|ch| ch != '\n' && ch.is_control())
            }) {
                return Err(RecipeAgentError::InvalidText);
            }
            Ok(RecipeAgentReply::Unsupported { reason })
        }
        ("run_recipe" | "unsupported", ..) => Err(RecipeAgentError::FieldMismatch),
        _ => Err(RecipeAgentError::UnknownAction),
    }
}

/// An accepted proposal. It changes nothing until the recipe review approves it.
pub struct RecipeRunProposal {
    workspace: WorkspaceId,
    saved: SavedRecipe,
    recipe: BodyReplacementRecipe,
    variables: BTreeMap<String, String>,
}

impl fmt::Debug for RecipeRunProposal {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("RecipeRunProposal")
            .field("workspace", &self.workspace)
            .field("name", &self.saved.name)
            .field("variables", &self.variables)
            .finish_non_exhaustive()
    }
}

/// What the recipe review decided for one proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewedRecipeRun {
    /// The resolved find text has no match to change. Nothing was shown or changed.
    NothingToReplace,
    Declined,
    Applied(BodyReplacementReceipt),
}

impl RecipeRunProposal {
    pub fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    pub fn name(&self) -> &str {
        &self.saved.name
    }

    pub fn saved(&self) -> &SavedRecipe {
        &self.saved
    }

    pub fn variables(&self) -> &BTreeMap<String, String> {
        &self.variables
    }

    /// What the agent chose, for the person to read before the recipe review.
    pub fn describe(&self) -> String {
        let mut text = format!("반복 명령: {}\n찾을 문구 틀: {}\n바꿀 문구 틀: {}",
            self.saved.name, self.saved.needle_template, self.saved.replacement_template);
        if self.variables.is_empty() {
            text.push_str("\n변수 없음");
        }
        for name in &self.saved.variables {
            text.push_str(&format!("\n변수 {name} = {}", self.variables[name]));
        }
        text
    }

    /// Whether the chosen definition is still saved, unchanged, in the same workspace.
    pub fn is_current(&self, definitions: &[MacroDefinition]) -> bool {
        definitions.iter().any(|definition| definition.workspace() == self.workspace
            && definition.name() == self.saved.name
            && definition.needle_template() == self.saved.needle_template
            && definition.replacement_template() == self.saved.replacement_template)
    }

    /// The same preview a person's run of this definition makes.
    pub fn preview(&self, editor: &Jueony, version: DocumentVersion) -> Result<MacroProposal, MacroRecipeError> {
        self.recipe.preview(editor, version, &self.variables)
    }

    /// The parts the macro library's run path takes: recipe, both templates and the values.
    pub fn into_parts(self) -> (BodyReplacementRecipe, String, String, BTreeMap<String, String>) {
        (self.recipe, self.saved.needle_template, self.saved.replacement_template, self.variables)
    }

    /// Runs the proposal through the recipe review: the exact find and replacement text with its
    /// counts goes to `review`, and only its approval consumes one apply on the same revision.
    pub fn run_reviewed(
        self, editor: &mut Jueony, version: DocumentVersion, review: impl FnOnce(&str, MacroPreview<'_>) -> bool,
    ) -> Result<ReviewedRecipeRun, MacroRecipeError> {
        let proposal = self.preview(editor, version)?;
        if proposal.review().replacements == 0 {
            return Ok(ReviewedRecipeRun::NothingToReplace);
        }
        if !review(&self.saved.name, proposal.review()) {
            return Ok(ReviewedRecipeRun::Declined);
        }
        proposal.approve().apply(editor, version).map(ReviewedRecipeRun::Applied)
    }
}

/// One model turn: sends the catalog's request and reads the reply into a proposal.
pub fn propose_saved_recipe<M: AgentModelPort + ?Sized>(
    model: &M, catalog: &RecipeCatalog, instruction: &AgentInstruction, cancellation: &Cancellation, timeout: Duration,
) -> Result<RecipeRunProposal, RecipeAgentEnd> {
    if cancellation.is_cancelled() {
        return Err(RecipeAgentEnd::Cancelled);
    }
    let reply = model.turn(&catalog.request(instruction), cancellation, timeout);
    if cancellation.is_cancelled() {
        return Err(RecipeAgentEnd::Cancelled);
    }
    match reply {
        Ok(text) => catalog.accept(&text),
        Err(ModelFailure::Cancelled) => Err(RecipeAgentEnd::Cancelled),
        Err(failure) => Err(RecipeAgentEnd::Model(failure)),
    }
}
