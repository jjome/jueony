use std::{error::Error, path::Path};

use jueony_editor_native::{pdf_reference::PopplerPdfExtractor, workspaces::WorkspaceStore};
use windows::Win32::Foundation::HWND;

use crate::reference_selection_dialog::{OpenTabAccess, SelectedReference, select_workspace_citation, select_workspace_citation_with_open_tab};

pub(crate) type ReferenceSource = (WorkspaceStore, SelectedReference);

/// Prepare only the explicit profile and configured extractor. The selector
/// owns all document reads and returns the same store used for approval.
pub(crate) fn select(
    owner: HWND, directory: &Path, pdf_tool: Option<&Path>,
) -> Result<Option<ReferenceSource>, Box<dyn Error>> {
    with_selection(directory, pdf_tool, |store, pdf| {
        Ok(select_workspace_citation(owner, store, pdf, WorkspaceStore::read_linked_original_snapshot,
            |owner| crate::file_dialog::open_temporary_reference(owner).map_err(|error| error.to_string().into()))?)
    })
}

pub(crate) fn select_with_open_tab(
    owner: HWND, directory: &Path, pdf_tool: Option<&Path>, access: &OpenTabAccess<'_>,
) -> Result<Option<ReferenceSource>, Box<dyn Error>> {
    with_selection(directory, pdf_tool, |store, pdf| {
        Ok(select_workspace_citation_with_open_tab(owner, store, pdf, WorkspaceStore::read_linked_original_snapshot,
            |owner| crate::file_dialog::open_temporary_reference(owner).map_err(|error| error.to_string().into()),
            Some(access))?)
    })
}

fn with_selection(
    directory: &Path, pdf_tool: Option<&Path>,
    choose: impl FnOnce(&mut WorkspaceStore, Option<&PopplerPdfExtractor>) -> Result<Option<SelectedReference>, Box<dyn Error>>,
) -> Result<Option<ReferenceSource>, Box<dyn Error>> {
    let mut store = WorkspaceStore::open(directory)?;
    let pdf = pdf_tool.map(PopplerPdfExtractor::new).transpose()?;
    Ok(choose(&mut store, pdf.as_ref())?.map(|source| (store, source)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{
        reference_index::ReferenceError,
        temporary_references::{TemporaryReferenceError, TemporaryReferences},
        workspaces::{WorkspaceChange, WorkspaceCommand},
    };

    #[test]
    fn reference_selection_preparation_passes_only_the_explicit_profile() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 참조 업무" }).unwrap()
        else { panic!("workspace") };
        let reference = scratch.path().join("selected.md");
        std::fs::write(&reference, "명시 선택 근거").unwrap();
        let mut checks = 0;
        let (mut returned, source) = with_selection(&profile, None, |store, pdf| {
            checks += 1;
            assert!(pdf.is_none());
            assert_eq!(store.state().active_workspace(), Some(workspace));
            let mut references = TemporaryReferences::new(store)?;
            let id = references.attach(store, &reference)?;
            assert!(matches!(references.find(store, &[id], "  "),
                Err(TemporaryReferenceError::Index(ReferenceError::InvalidQuery))));
            assert!(matches!(references.find_question(store, &[id], "  "),
                Err(TemporaryReferenceError::Index(ReferenceError::InvalidQuery))));
            assert!(references.find_question(store, &[id], "일치 없는 질의")?.citations.is_empty());
            let citation = references.find(store, &[id], "근거")?.citations.remove(0);
            Ok(Some(SelectedReference::Temporary { references, citation, revision: store.state().revision() }))
        }).unwrap().unwrap();
        assert_eq!(checks, 1);
        let SelectedReference::Temporary { references, citation, revision } = source else { panic!("temporary reference") };
        assert_eq!(returned.state().revision(), revision);
        assert_eq!(references.read_citation(&mut returned, &citation).unwrap(), ("selected.md", "근거"));
        returned.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap();
        assert!(references.read_citation(&mut returned, &citation).is_err());
    }

    #[test]
    fn reference_selection_preparation_rejects_invalid_tool_and_preserves_cancel() {
        let scratch = tempfile::tempdir().unwrap();
        let cancel = with_selection(scratch.path(), None, |_, pdf| {
            assert!(pdf.is_none());
            Ok(None)
        }).unwrap();
        assert!(cancel.is_none());
        let invalid = with_selection(scratch.path(), Some(Path::new("relative.exe")), |_, _| {
            panic!("an invalid tool must fail before selection");
        });
        assert!(invalid.is_err());
    }
}
