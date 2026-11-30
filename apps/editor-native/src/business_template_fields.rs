//! The `{{항목}}` field inputs that macro input dialogs show and read.
//!
//! The macro input dialog collects `항목=값` lines for a form. It names the form field types only
//! through this boundary, so how fields are found and checked stays on the business template side.

pub use crate::business_form::{BodyFormFields, BodyFormSuggestionInput};
