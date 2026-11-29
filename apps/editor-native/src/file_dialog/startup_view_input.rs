use super::*;
use std::{cell::RefCell, io::Read, os::windows::fs::OpenOptionsExt, rc::Rc};
use windows::Win32::UI::Shell::{
    FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FDEOR_REFUSE, FDESVR_REFUSE,
    IFileDialogEvents, IFileDialogEvents_Impl, IShellItem,
};
use windows::core::{Ref, implement};

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static AFTER_VIEW_BACKUP_APPROVAL: RefCell<Option<Box<dyn FnOnce()>>> = RefCell::new(None);
}

pub(crate) struct SettingsBackupInput {
    path: PathBuf,
    bytes: Vec<u8>,
    // No writer or delete can acquire a conflicting handle until the import ends.
    _approved_file: fs::File,
}

impl SettingsBackupInput {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn capture(path: PathBuf, limit: u64) -> io::Result<Self> {
        if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json")) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "확장자가 .json인 파일을 선택하세요."));
        }
        const FILE_SHARE_READ: u32 = 1;
        let mut file = fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path)?;
        let mut bytes = Vec::new();
        (&mut file).take(limit + 1).read_to_end(&mut bytes)?;
        Ok(Self { path, bytes, _approved_file: file })
    }
}

type ApprovedInput = Rc<RefCell<Option<Result<SettingsBackupInput, Box<dyn std::error::Error>>>>>;

pub(crate) fn startup_view_backup_input(owner: HWND) -> Result<Option<SettingsBackupInput>, Box<dyn std::error::Error>> {
    settings_backup_input(owner, "시작 보기 가져오기", w!("시작 보기 백업 (*.json)"), "시작 보기 백업", 512)
}

pub(crate) fn new_document_defaults_backup_input(owner: HWND) -> Result<Option<SettingsBackupInput>, Box<dyn std::error::Error>> {
    settings_backup_input(owner, "새 문서 기본값 가져오기", w!("새 문서 기본값 백업 (*.json)"), "새 문서 기본값 백업",
        jueony_editor_native::view_preferences::NEW_DOCUMENT_DEFAULTS_BACKUP_LIMIT)
}

pub(crate) fn common_snippets_backup_input(owner: HWND) -> Result<Option<SettingsBackupInput>, Box<dyn std::error::Error>> {
    settings_backup_input(owner, "상용구 가져오기", w!("상용구 백업 (*.json)"), "상용구 백업",
        jueony_editor_native::view_preferences::COMMON_SNIPPETS_BACKUP_LIMIT)
}

fn settings_backup_input(
    owner: HWND, title: &str, filter: PCWSTR, name: &str, limit: u64,
) -> Result<Option<SettingsBackupInput>, Box<dyn std::error::Error>> {
    let _apartment = DialogApartment::enter().map_err(|error| error.to_string())?;
    let dialog: IFileDialog = configured_input_dialog(title, &[COMDLG_FILTERSPEC {
        pszName: filter, pszSpec: w!("*.json"),
    }]).map_err(|error| error.to_string())?.into();
    let approved = ApprovedInput::default();
    let listener: IFileDialogEvents = Approval { approved: approved.clone(), limit }.into();
    let subscription = unsafe { dialog.Advise(&listener)? };
    let selection = selected_backup_path(&dialog, owner);
    unsafe { dialog.Unadvise(subscription)? };
    let Some(path) = selection.map_err(|error| error.to_string())? else { return Ok(None) };
    let input = approved.borrow_mut().take().ok_or_else(|| format!("승인한 {name}을 확인할 수 없습니다."))??;
    if path != input.path {
        return Err(format!("승인한 {name}과 선택한 경로가 다릅니다.").into());
    }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(after_approval) = AFTER_VIEW_BACKUP_APPROVAL.with_borrow_mut(Option::take) {
        after_approval();
    }
    Ok(Some(input))
}

fn selected_backup_path(dialog: &IFileDialog, owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = VIEW_BACKUP_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(dialog, owner, &path, cancel));
    }
    selected_filesystem_path(dialog, owner)
}

#[implement(IFileDialogEvents)]
struct Approval {
    approved: ApprovedInput,
    limit: u64,
}

#[allow(non_snake_case)]
impl IFileDialogEvents_Impl for Approval_Impl {
    fn OnFileOk(&self, dialog: Ref<IFileDialog>) -> windows::core::Result<()> {
        let result = (|| {
            let item = unsafe { dialog.ok()?.GetResult()? };
            let path = filesystem_item_path(&item).map_err(|error| error.to_string())?;
            Ok(SettingsBackupInput::capture(path, self.limit)?)
        })();
        self.approved.replace(Some(result));
        Ok(())
    }

    fn OnFolderChanging(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn OnFolderChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> { Ok(()) }
    fn OnSelectionChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> { Ok(()) }
    fn OnTypeChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> { Ok(()) }
    fn OnShareViolation(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<FDE_SHAREVIOLATION_RESPONSE> { Ok(FDESVR_REFUSE) }
    fn OnOverwrite(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<FDE_OVERWRITE_RESPONSE> { Ok(FDEOR_REFUSE) }
}
