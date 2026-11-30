//! One-off copies of a form file made from a repeat-work macro definition.
//!
//! The macro library owns the definition's templates and the variable values the user typed.
//! It hands them to this boundary, which turns them into a reviewable form copy. How the copy is
//! staged, checked against its source and published stays on the business template side.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use crate::FileError;
use crate::business_form::{BusinessForm, BusinessFormTemplate};
use crate::macro_replay::{DocumentMacro, VariableType};

/// Reads a form file picked for one copy and remembers its identity for the later checks.
/// Unlike a registered form, nothing about the file is stored.
pub fn open_source(path: PathBuf) -> Result<BusinessFormTemplate, FileError> {
    BusinessFormTemplate::open(path)
}

#[derive(Debug, Eq, PartialEq)]
pub enum ReplacementFormError {
    /// The named variable cannot be declared for a form copy.
    Variable(String),
    /// The find and replace templates do not make a valid replacement.
    Replacement,
}

impl fmt::Display for ReplacementFormError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Variable(_) => "양식 변수 이름을 확인하세요.",
            Self::Replacement => "양식 치환 정의를 확인하세요.",
        })
    }
}

impl std::error::Error for ReplacementFormError {}

/// Binds a definition's find and replace templates to an opened form.
/// Every supplied variable is declared as text, so the values are written exactly as typed.
pub fn replacement_form(
    form: BusinessFormTemplate, needle_template: &str, replacement_template: &str,
    variables: &BTreeMap<String, String>,
) -> Result<BusinessForm, ReplacementFormError> {
    let mut recipe = DocumentMacro::default();
    for name in variables.keys() {
        recipe.declare_variable(name, VariableType::Text).map_err(|_| ReplacementFormError::Variable(name.clone()))?;
    }
    recipe.add_replacement(needle_template, replacement_template).map_err(|_| ReplacementFormError::Replacement)?;
    Ok(form.with_recipe(recipe))
}
