use std::collections::BTreeMap;

use crate::{DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextRange};
use crate::macro_recipe::{BodyReplacementRecipe, MacroRecipeError, valid_variable_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(rename_all = "snake_case"))]
pub enum VariableType {
    Text,
    Integer,
    Boolean,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    Recipe(MacroRecipeError),
    InvalidVariable(String),
    ChangedText,
    MissingMatch,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct DocumentMacro {
    variables: BTreeMap<String, VariableType>,
    commands: Vec<Command>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields))]
enum Command {
    Replace {
        section: usize,
        paragraph: usize,
        start: usize,
        end: usize,
        paragraph_before: String,
        replacement: String,
    },
    ReplaceAll { needle: String, replacement: String },
}

impl DocumentMacro {
    pub fn declare_variable(&mut self, name: &str, kind: VariableType) -> Result<(), ReplayError> {
        if !valid_variable_name(name) || self.variables.contains_key(name) {
            return Err(ReplayError::InvalidVariable(name.into()));
        }
        self.variables.insert(name.into(), kind);
        Ok(())
    }

    /// Execute and record a successful body edit using its pre-edit paragraph as a guard.
    pub fn record_replace(
        &mut self,
        editor: &mut Jueony,
        edit: ReplaceText<'_>,
    ) -> Result<DocumentVersion, ReplayError> {
        let paragraph_before = editor.paragraph(edit.version, edit.range.paragraph)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        let command = Command::Replace {
            section: edit.range.paragraph.section,
            paragraph: edit.range.paragraph.index,
            start: edit.range.bytes.start,
            end: edit.range.bytes.end,
            paragraph_before: paragraph_before.to_owned(),
            replacement: edit.replacement.into(),
        };
        let before = edit.version;
        let after = editor.replace_text(edit)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        if before != after {
            self.commands.push(command);
        }
        Ok(after)
    }

    pub fn add_replacement(&mut self, needle: &str, replacement: &str) -> Result<(), ReplayError> {
        BodyReplacementRecipe::new(needle, replacement).map_err(ReplayError::Recipe)?;
        self.commands.push(Command::ReplaceAll {
            needle: needle.into(),
            replacement: replacement.into(),
        });
        Ok(())
    }

    #[cfg(windows)]
    pub(crate) fn is_valid_recording(&self) -> bool {
        self.variables.keys().all(|name| valid_variable_name(name))
            && self.commands.iter().all(|command| match command {
                Command::Replace { start, end, paragraph_before, .. } => {
                    start <= end
                        && paragraph_before.is_char_boundary(*start)
                        && paragraph_before.is_char_boundary(*end)
                }
                Command::ReplaceAll { needle, replacement } => {
                    BodyReplacementRecipe::new(needle, replacement)
                        .is_ok_and(|recipe| recipe.variables_declared_in(&self.variables))
                }
            })
    }

    pub fn replay(
        &self,
        source: &[u8],
        format: DocumentFormat,
        values: &BTreeMap<String, String>,
    ) -> Result<Vec<u8>, ReplayError> {
        let (editor, version) = self.stage(source, values)?;
        editor.encode_document(version, format)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))
    }

    /// Replays in a private editor so a failing command cannot leave partial edits.
    pub(crate) fn stage(
        &self,
        source: &[u8],
        values: &BTreeMap<String, String>,
    ) -> Result<(Jueony, DocumentVersion), ReplayError> {
        for (name, kind) in &self.variables {
            let valid = values.get(name).is_some_and(|value| match kind {
                VariableType::Text => !value.chars().any(char::is_control),
                VariableType::Integer => value.parse::<i64>().is_ok(),
                VariableType::Boolean => matches!(value.as_str(), "true" | "false"),
            });
            if !valid {
                return Err(ReplayError::InvalidVariable(name.clone()));
            }
        }
        for name in values.keys() {
            if !self.variables.contains_key(name) {
                return Err(ReplayError::InvalidVariable(name.clone()));
            }
        }

        let mut editor = crate::open();
        let mut version = editor.open_document(source)
            .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
        for command in &self.commands {
            version = match command {
                Command::Replace { section, paragraph, start, end, paragraph_before, replacement } => {
                    let range = TextRange {
                        paragraph: Paragraph { section: *section, index: *paragraph },
                        bytes: *start..*end,
                    };
                    let current = editor.paragraph(version, range.paragraph)
                        .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?;
                    if current != paragraph_before.as_str() {
                        return Err(ReplayError::ChangedText);
                    }
                    editor.replace_text(ReplaceText { version, range, replacement })
                        .map_err(|error| ReplayError::Recipe(MacroRecipeError::Document(error)))?
                }
                Command::ReplaceAll { needle, replacement } => {
                    let recipe = BodyReplacementRecipe::new(needle, replacement)
                        .map_err(ReplayError::Recipe)?;
                    let proposal = recipe.preview(&editor, version, values)
                        .map_err(ReplayError::Recipe)?;
                    if proposal.review().matches == 0 {
                        return Err(ReplayError::MissingMatch);
                    }
                    proposal.approve().apply(&mut editor, version)
                        .map_err(ReplayError::Recipe)?.version
                }
            };
        }
        Ok((editor, version))
    }
}
