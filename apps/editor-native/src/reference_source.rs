use std::{error::Error, path::Path};

use jueony_editor_native::{
    pdf_reference::PopplerPdfExtractor,
    reference_agent::{AttachedReferences, AttachedSource},
    temporary_references::{ExcelReference, TemporaryReferenceId, TemporaryReferences, WordReference},
    workspaces::WorkspaceStore,
};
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

/// N033·G084·G126: the one file an AI reference question searches, attached to the active chat
/// of the explicit workspace profile. It keeps that store for the whole run.
pub(crate) struct ReferenceQuestionSource {
    store: WorkspaceStore,
    revision: u64,
    name: String,
    attached: AttachedFile,
}

enum AttachedFile {
    Native(TemporaryReferences, TemporaryReferenceId),
    Word(WordReference),
    Excel(ExcelReference),
}

impl ReferenceQuestionSource {
    /// Attaches the picked file by its format. HWP, HWPX, TXT and MD are ranked; DOCX and XLSX
    /// are searched literally.
    pub(crate) fn open(directory: &Path, path: &Path) -> Result<Self, &'static str> {
        let name = path.file_name().and_then(|name| name.to_str()).map(str::to_owned).ok_or("참고 파일 이름을 확인하세요.")?;
        let mut store = WorkspaceStore::open(directory).map_err(|_| "업무 프로필을 열 수 없습니다.")?;
        let extension = path.extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase);
        let attached = match extension.as_deref() {
            Some("hwp" | "hwpx" | "txt" | "md") => {
                let mut references = TemporaryReferences::new(&mut store).map_err(|_| "참고 자료를 쓸 업무 채팅을 확인하세요.")?;
                let id = references.attach(&mut store, path).map_err(|_| "선택한 참고 파일을 읽을 수 없습니다.")?;
                AttachedFile::Native(references, id)
            }
            Some("docx") => AttachedFile::Word(WordReference::attach(&mut store, path).map_err(|_| "선택한 Word 파일을 읽을 수 없습니다.")?),
            Some("xlsx") => AttachedFile::Excel(ExcelReference::attach(&mut store, path).map_err(|_| "선택한 Excel 파일을 읽을 수 없습니다.")?),
            _ => return Err("HWP, HWPX, TXT, MD, DOCX, XLSX 파일 한 개를 고르세요."),
        };
        let revision = store.state().revision();
        Ok(Self { store, revision, name, attached })
    }

    /// The display name the model sees for the file.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn hold_response_scope(&mut self) -> Result<std::fs::File, &'static str> {
        let workspace = self.store.state().active_workspace().ok_or("승인한 업무가 없습니다.")?;
        self.store.guard_workspace_activation(workspace.get(), self.revision)
            .map_err(|_| "자료를 승인한 업무 또는 채팅이 바뀌었습니다.")
    }

    /// The attachment under its display name, as the only source of a run.
    pub(crate) fn port(&mut self) -> Result<AttachedReferences<'_>, &'static str> {
        let (temporary, source) = match &self.attached {
            AttachedFile::Native(references, id) => (Some(references), AttachedSource::Native(*id)),
            AttachedFile::Word(word) => (None, AttachedSource::Word(word)),
            AttachedFile::Excel(book) => (None, AttachedSource::Excel(book)),
        };
        let mut port = AttachedReferences::new(&mut self.store, temporary);
        port.attach(&self.name, source).map_err(|_| "참고 파일 이름을 확인하세요.")?;
        Ok(port)
    }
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
