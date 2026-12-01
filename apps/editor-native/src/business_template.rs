//! Workspace-scoped agency form templates.
//!
//! A business template names one registered HWP/HWPX form file, the `{{항목}}` fields found in it,
//! and the agency facts a workspace reuses whenever the form is filled. Repeat-work macros keep
//! their own definitions and recordings in `macro_store`; everything a macro needs to know about
//! a form file goes through this module instead of reaching into `business_form` directly.
//!
//! The store never copies a form into the profile. It keeps the file identity and exact byte
//! fingerprint that the user reviewed, and refuses to fill a form whose file or field list
//! changed until the template is linked again.

#[path = "business_template_link.rs"]
pub mod form_link;
#[path = "business_template_copy.rs"]
pub mod form_copy;
#[path = "business_template_drafts.rs"]
pub mod drafts;
#[path = "business_template_draft_agent.rs"]
pub mod draft_agent;
#[path = "business_template_fields.rs"]
pub mod form_fields;
#[path = "business_template_store.rs"]
mod store;
#[path = "business_template_review.rs"]
mod review;
#[path = "business_template_sample.rs"]
mod sample;
#[path = "business_template_migration.rs"]
mod migration;

pub use migration::{MacroFormImport, MacroFormMove, MacroFormOutcome, MacroFormRow};
pub use review::{TemplateFieldSource, TemplateReviewRow, TemplateReviewSheet};
pub use sample::{
    SYNTHETIC_FORM_NOTICE, SYNTHETIC_OFFICIAL_LETTER_ROWS, save_synthetic_official_letter,
    synthetic_official_letter,
};
pub use store::{
    BusinessTemplate, BusinessTemplateError, BusinessTemplateKind, BusinessTemplateStore, InspectedForm,
    MAX_TEMPLATES, TemplateField, TemplateLabel,
};

#[cfg(test)]
#[path = "business_template_tests.rs"]
mod tests;
