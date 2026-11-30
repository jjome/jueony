//! The link between a workspace record and a form file on disk.
//!
//! A repeat-work macro definition and a business template both remember a form by this link:
//! the file's place, its exact bytes and its generation. Code on the macro side inspects, holds,
//! opens and checks linked forms only through these functions, so the rules for what counts as
//! "the same reviewed file" stay on the business template side.

use std::fs::File;
use std::path::PathBuf;

pub use crate::business_form::{BusinessFormTemplate, LocalBusinessFormBinding};
use crate::FileError;
use crate::workspaces::CheckedDirectory;

/// Keeps a reviewed form file in place for as long as the value lives.
pub struct LinkedFormHold {
    _directory: CheckedDirectory,
    _file: File,
}

/// Holds the reviewed file while a record that names it is published.
/// `None` means the record is being detached, so nothing has to stay in place.
pub fn hold_reviewed(
    reviewed: Option<(&BusinessFormTemplate, &LocalBusinessFormBinding)>,
) -> Result<Option<LinkedFormHold>, FileError> {
    reviewed.map(|(form, link)| {
        form.hold_local_binding(link).map(|(directory, file)| LinkedFormHold { _directory: directory, _file: file })
    }).transpose()
}

/// Whether a stored link could name a local HWP or HWPX file. This never touches the disk.
pub fn storable(link: &LocalBusinessFormBinding) -> bool {
    link.valid()
}

/// Reads a candidate form once and returns it with the link that would name it.
pub fn inspect_candidate(path: PathBuf) -> Result<(BusinessFormTemplate, LocalBusinessFormBinding), FileError> {
    let form = BusinessFormTemplate::open(path)?;
    let link = form.local_binding()?;
    Ok((form, link))
}

/// Opens the linked file only while it is still the reviewed file.
pub fn open_linked(link: &LocalBusinessFormBinding) -> Result<BusinessFormTemplate, FileError> {
    BusinessFormTemplate::open_registered(link)
}
