use std::{
    ffi::OsString,
    fmt, fs, io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use jueony_editor_native::{DocumentFormat, business_review_bundle::MAX_REVIEW_ATTACHMENTS};
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
            CoInitializeEx, CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_ALLNONSTORAGEITEMS, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            FOS_NOCHANGEDIR, FOS_NOTESTFILECREATE, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
            FOS_STRICTFILETYPES, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog,
            FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FDEOR_DEFAULT, FDESVR_DEFAULT, IFileDialogEvents, IFileDialogEvents_Impl,
            IFileSaveDialog, IShellItem, SIGDN_FILESYSPATH,
        },
    },
    core::{Error, HRESULT, PCWSTR, Ref, implement, w},
};

#[derive(Debug)]
pub(crate) enum FileDialogError {
    Windows(Error),
    InvalidPath,
    UnsupportedFormat,
    UnsupportedPdfFormat,
    UnsupportedDocxFormat,
    UnsupportedZipFormat,
    TooManyReviewAttachments,
    AlreadyExists,
    InspectDestination(io::Error),
    WorkspaceSaveFolderUnavailable,
    WorkspaceSaveScopeChanged,
    InvalidWorkspaceSaveDestination,
}

impl fmt::Display for FileDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Windows(error) => write!(output, "파일 대화상자를 사용할 수 없습니다. {error}"),
            Self::InvalidPath => output.write_str("파일 시스템의 절대 경로를 선택하세요."),
            Self::UnsupportedFormat => output.write_str("확장자가 .hwp 또는 .hwpx인 파일을 선택하세요."),
            Self::UnsupportedPdfFormat => output.write_str("확장자가 .pdf인 새 파일 이름을 선택하세요."),
            Self::UnsupportedDocxFormat => output.write_str("확장자가 .docx인 Word 문서를 선택하세요."),
            Self::UnsupportedZipFormat => output.write_str("ZIP 형식의 검토 묶음 파일을 선택하세요."),
            Self::TooManyReviewAttachments => write!(output, "검토 묶음에는 붙임 파일을 {MAX_REVIEW_ATTACHMENTS}개까지 넣을 수 있습니다."),
            Self::AlreadyExists => output.write_str("같은 이름의 파일이 있습니다. 새 파일 이름을 선택하세요."),
            Self::WorkspaceSaveFolderUnavailable => output.write_str("업무 작업 폴더를 확인할 수 없습니다."),
            Self::InvalidWorkspaceSaveDestination => output.write_str("업무 작업 폴더 안의 접근 가능한 실제 폴더에 저장하세요."),
            Self::WorkspaceSaveScopeChanged => output.write_str("저장 중 업무 또는 작업 폴더가 변경되었습니다. 다시 저장하세요."),
            Self::InspectDestination(error) => write!(output, "저장 위치를 확인할 수 없습니다. {error}"),
        }
    }
}

impl From<Error> for FileDialogError {
    fn from(error: Error) -> Self {
        Self::Windows(error)
    }
}

pub(crate) fn open_document(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_open_dialog()?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(path) = modal_test::DOCUMENT_OPEN_REQUEST.take() {
        modal_test::DOCUMENT_OPEN_STAGE.set("shell-showing");
        let cancel = modal_test::DOCUMENT_OPEN_CANCEL.replace(false);
        let selected = modal_test::drive_form_save(&dialog, owner, &path, cancel);
        // Under the window procedure a failed check must not unwind; see `modal_test::HOOK_FAILURE`.
        modal_test::contained("document open stage", (), || if cancel {
            assert_eq!(modal_test::DOCUMENT_OPEN_STAGE.get(), "shell-owned");
            assert!(selected.is_none());
            modal_test::DOCUMENT_OPEN_STAGE.set("shell-cancelled");
        } else {
            assert_eq!(modal_test::DOCUMENT_OPEN_STAGE.get(), "shell-accepted");
            modal_test::DOCUMENT_OPEN_STAGE.set("shell-returned");
        });
        return Ok(selected);
    }
    // 텍스트 문서 open as a new document; DOCX only when 모든 오피스 문서 표시 lists it.
    if crate::phrases::preference(crate::phrases::ALL_OFFICE) {
        return selected_path_or(&dialog, owner, office_formats::OPENED);
    }
    selected_path_or(&dialog, owner, office_formats::OPENED)
}

pub(crate) fn open_work_import(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_open_dialog()?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = modal_test::WORK_IMPORT_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_path(&dialog, owner)
}

pub(crate) fn open_docx_import(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("가져올 Word 문서 선택", &[COMDLG_FILTERSPEC {
        pszName: w!("Word 문서 (*.docx)"), pszSpec: w!("*.docx"),
    }])?;
    let select = || selected_filesystem_path(&dialog, owner);
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    let select = || match modal_test::DOCX_SOURCE_REQUEST.take() {
        Some((path, cancel)) => Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel)),
        None => select(),
    };
    let path = select()?;
    if path.as_deref().is_some_and(|path| !jueony_editor_native::docx_copy::extension(path, "docx")) {
        return Err(FileDialogError::UnsupportedDocxFormat);
    }
    Ok(path)
}

/// The kinds of data file 메일 머지 만들기 reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MailMergeData {
    Hangul,
    Sheet,
    Dbf,
}

/// 메일 머지 만들기's data file: a Hangul document, a CSV file or a dBASE table.
pub(crate) fn open_mail_merge_data(owner: HWND, kind: MailMergeData) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let (filters, title) = match kind {
        MailMergeData::Hangul => ([COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp; *.hwpx; *.txt)"), pszSpec: w!("*.hwp;*.hwpx;*.txt") }], "한글 파일 불러오기"),
        MailMergeData::Sheet => ([COMDLG_FILTERSPEC { pszName: w!("쉼표로 구분된 파일 (*.csv; *.txt)"), pszSpec: w!("*.csv;*.txt") }], "한셀/엑셀 파일 불러오기"),
        MailMergeData::Dbf => ([COMDLG_FILTERSPEC { pszName: w!("DBF 파일 (*.dbf)"), pszSpec: w!("*.dbf") }], "DBF 파일 불러오기"),
    };
    let dialog = configured_input_dialog(title, &filters)?;
    selected_filesystem_path(&dialog, owner)
}

/// 메일 머지 만들기 › 파일: a new HWPX file for the merged document.
pub(crate) fn save_mail_merge(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") }];
    let dialog = configured_output_dialog(&filters, 1, w!("hwpx"), w!("메일 머지 결과 저장"))?;
    show_new_document_dialog(&dialog, owner)
}

/// 주석 저장하기: a text file or a Hangul document.
pub(crate) fn save_notes(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [
        COMDLG_FILTERSPEC { pszName: w!("텍스트 문서 (*.txt)"), pszSpec: w!("*.txt") },
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") },
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp)"), pszSpec: w!("*.hwp") },
    ];
    let dialog = configured_output_dialog(&filters, 1, w!("txt"), w!("주석 저장하기"))?;
    show_new_document_dialog(&dialog, owner)
}

pub(crate) fn save_text_import(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") }];
    let dialog = configured_output_dialog(&filters, 1, w!("hwpx"), w!("새 HWPX 텍스트 사본 저장"))?;
    show_new_document_dialog(&dialog, owner)
}

pub(crate) fn open_pdf_import(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("가져올 PDF 선택", &[COMDLG_FILTERSPEC {
        pszName: w!("PDF 문서 (*.pdf)"), pszSpec: w!("*.pdf"),
    }])?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = modal_test::PDF_SOURCE_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

pub(crate) fn open_temporary_reference(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("이 요청에 첨부할 참고 파일", &[COMDLG_FILTERSPEC {
        pszName: w!("참고 파일 (*.hwp; *.hwpx; *.txt; *.md)"),
        pszSpec: w!("*.hwp;*.hwpx;*.txt;*.md"),
    }])?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_DONTADDTORECENT)?; }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = TEMPORARY_REFERENCE_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

/// The one reference file an AI reference question searches (N033·G084·G126).
pub(crate) fn open_reference_question_source(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("AI 질문에 쓸 참고 파일", &[COMDLG_FILTERSPEC {
        pszName: w!("참고 파일 (*.hwp; *.hwpx; *.txt; *.md; *.docx; *.xlsx)"),
        pszSpec: w!("*.hwp;*.hwpx;*.txt;*.md;*.docx;*.xlsx"),
    }])?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_DONTADDTORECENT)?; }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = TEMPORARY_REFERENCE_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

pub(crate) fn open_linked_reference(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("업무에 연결할 원본 참고 파일", &[COMDLG_FILTERSPEC {
        pszName: w!("참고 파일 (*.hwp; *.hwpx; *.pdf; *.docx; *.xlsx)"),
        pszSpec: w!("*.hwp;*.hwpx;*.pdf;*.docx;*.xlsx"),
    }])?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_DONTADDTORECENT)?; }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = LINKED_REFERENCE_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use modal_test::{LINKED_REFERENCE_REQUEST, REFERENCE_PICKER_OPENED};
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use modal_test::TEMPORARY_REFERENCE_REQUEST;

fn configured_open_dialog() -> Result<IFileOpenDialog, FileDialogError> {
    let mut filters = Vec::new();
    // 환경 설정 › 모든 오피스 문서 표시: one list of every document Jueony can bring in, Word's
    // DOCX included (it comes in as a reviewed HWPX copy).
    if crate::phrases::preference(crate::phrases::ALL_OFFICE) {
        filters.push(COMDLG_FILTERSPEC {
            pszName: w!("모든 오피스 문서 (*.hwp; *.hwpx; *.docx; *.doc; *.rtf; *.odt; *.hml; *.txt; *.htm; *.html)"),
            pszSpec: w!("*.hwp;*.hwpx;*.docx;*.doc;*.rtf;*.odt;*.hml;*.txt;*.htm;*.html"),
        });
    }
    filters.extend([
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp; *.hwpx)"), pszSpec: w!("*.hwp;*.hwpx") },
        // 텍스트 문서 open as a new document, read as 환경 설정 › 코드 형식 says.
        COMDLG_FILTERSPEC { pszName: w!("텍스트 문서 (*.txt)"), pszSpec: w!("*.txt") },
        COMDLG_FILTERSPEC { pszName: w!("인터넷 문서 (*.htm; *.html)"), pszSpec: w!("*.htm;*.html") },
    ]);
    office_formats::push_open_types(&mut filters);
    configured_input_dialog("불러오기", &filters)
}

pub(crate) fn open_workspace_export(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_workspace_export_dialog()?;
    selected_filesystem_path(&dialog, owner)
}

/// One HWP or HWPX file, for 문서 비교's 원본 and 수정한 문서.
pub(crate) fn open_one_document(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp; *.hwpx)"), pszSpec: w!("*.hwp;*.hwpx") }];
    let dialog = configured_input_dialog("문서 고르기", &filters)?;
    selected_path(&dialog, owner)
}

/// 문서 끼워 넣기 (Ctrl+O): HWP or HWPX files whose bodies go in at the caret, in the list's order.
pub(crate) fn open_documents_to_insert(owner: HWND) -> Result<Option<Vec<PathBuf>>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp; *.hwpx)"), pszSpec: w!("*.hwp;*.hwpx") }];
    let dialog = configured_input_dialog("문서 끼워 넣기", &filters)?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT)?; }
    office_formats::chosen_files(&dialog, owner)
}

/// 하이퍼링크's 찾아보기 on the 한글 문서 tab. Hangul 2024 (12-15) titles it 연결할 한글 문서.
pub(crate) fn open_linked_document(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 파일 (*.hwp;*.hwpx)"), pszSpec: w!("*.hwp;*.hwpx") }];
    let dialog = configured_input_dialog("연결할 한글 문서", &filters)?;
    selected_filesystem_path(&dialog, owner)
}

/// 상호 참조's 파일 선택 ("..."). Hangul 2024 (12-18) titles it 참조할 한글 문서.
pub(crate) const REFERENCED_DOCUMENT_TITLE: &str = "참조할 한글 문서";

/// 상호 참조's 파일 선택: a Hangul document whose targets the reference may name.
pub(crate) fn open_referenced_document(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 파일 (*.hwp;*.hwpx)"), pszSpec: w!("*.hwp;*.hwpx") }];
    let dialog = configured_input_dialog(REFERENCED_DOCUMENT_TITLE, &filters)?;
    selected_filesystem_path(&dialog, owner)
}

/// 하이퍼링크's 찾아보기 for 기존 파일. Hangul 2024 (12-15) titles it 찾아보기 and gives it no
/// 파일 형식 list: every file shows.
pub(crate) const LINKED_FILE_TITLE: &str = "찾아보기";

/// 하이퍼링크's 찾아보기 for 기존 파일: any file.
pub(crate) fn open_linked_file(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog(LINKED_FILE_TITLE, &[])?;
    selected_filesystem_path(&dialog, owner)
}

/// 하이퍼링크's 새 문서 만들기: where the new document goes. Hangul 2024 (12-15) titles it 새 문서
/// 만들기 and gives a name without an extension .hwpx.
pub(crate) fn save_linked_new_document(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") },
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp)"), pszSpec: w!("*.hwp") },
    ];
    let dialog = configured_output_dialog(&filters, 1, w!("hwpx"), w!("새 문서 만들기"))?;
    selected_filesystem_path(&dialog, owner)?.map(new_destination).transpose()
}

/// 배경 그림's 그림 선택: a PNG or JPEG picture for a table's cells.
pub(crate) fn open_fill_picture(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("그림 넣기", &[
        COMDLG_FILTERSPEC { pszName: w!("그림 파일 (*.png;*.jpg;*.jpeg)"), pszSpec: w!("*.png;*.jpg;*.jpeg") },
    ])?;
    selected_filesystem_path(&dialog, owner)
}

/// 프레젠테이션 설정's 효과음 선택: a WAV sound played when a page comes on.
pub(crate) fn open_presentation_sound(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("효과음 불러오기", &[
        COMDLG_FILTERSPEC { pszName: w!("소리 파일 (*.wav)"), pszSpec: w!("*.wav") },
    ])?;
    selected_filesystem_path(&dialog, owner)
}

/// 스킨 그림's 찾아보기: a picture for the 도구 상자 background.
pub(crate) fn open_skin_picture(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("도구 상자 배경용 그림 파일", &[
        COMDLG_FILTERSPEC { pszName: w!("그림 파일 (*.bmp;*.png;*.jpg;*.jpeg;*.gif;*.tif;*.tiff)"), pszSpec: w!("*.bmp;*.png;*.jpg;*.jpeg;*.gif;*.tif;*.tiff") },
        COMDLG_FILTERSPEC { pszName: w!("모든 파일 (*.*)"), pszSpec: w!("*.*") },
    ])?;
    selected_filesystem_path(&dialog, owner)
}

pub(crate) fn open_style_gallery(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("기관 스타일 프로필 선택", &[COMDLG_FILTERSPEC {
        pszName: w!("스타일 프로필 (*.json)"), pszSpec: w!("*.json"),
    }])?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_DONTADDTORECENT)?; }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = STYLE_GALLERY_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use modal_test::STYLE_GALLERY_REQUEST;

pub(crate) fn open_macro_export(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("이전 반복 치환 정의 선택", &[COMDLG_FILTERSPEC {
        pszName: w!("반복 치환 정의 (*.json)"), pszSpec: w!("*.json"),
    }])?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = VIEW_BACKUP_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use modal_test::VIEW_BACKUP_REQUEST;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use startup_view_input::AFTER_VIEW_BACKUP_APPROVAL;

#[path = "file_dialog/startup_view_input.rs"]
mod startup_view_input;
pub(crate) use startup_view_input::{common_snippets_backup_input, new_document_defaults_backup_input, startup_view_backup_input};

pub(crate) fn startup_view_backup_destination(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    settings_backup_destination(owner, w!("시작 보기 백업 (*.json)"), w!("시작 보기 백업"))
}

pub(crate) fn new_document_defaults_backup_destination(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    settings_backup_destination(owner, w!("새 문서 기본값 백업 (*.json)"), w!("새 문서 기본값 백업"))
}

pub(crate) fn common_snippets_backup_destination(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    settings_backup_destination(owner, w!("상용구 백업 (*.json)"), w!("상용구 백업"))
}

fn settings_backup_destination(
    owner: HWND, filter: PCWSTR, title: PCWSTR,
) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: filter, pszSpec: w!("*.json") }];
    let dialog: IFileDialog = configured_output_dialog(&filters, 1, w!("json"), title)?.into();
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = VIEW_BACKUP_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

pub(crate) fn final_two_line_exchange_path(owner: HWND, exporting: bool) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, exporting, w!("두 줄 업무 기록 (*.json)"), w!("두 줄 기록 내보내기"), "두 줄 기록 가져오기")
}

pub(crate) fn save_style_gallery(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, true, w!("기관 스타일 프로필 (*.json)"), w!("기관 스타일 프로필 내보내기"), "")
}

pub(crate) fn manual_macro_exchange_path(owner: HWND, exporting: bool) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, exporting, w!("반복 작업 기록 (*.json)"), w!("반복 작업 기록 내보내기"), "반복 작업 기록 가져오기")
}

pub(crate) fn legacy_body_exchange_path(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, false, w!("레거시 v1 본문 기록 (*.json)"), w!(""), "레거시 본문 기록 열기")
}

fn macro_exchange_path(owner: HWND, exporting: bool, filter: PCWSTR, save_title: PCWSTR, open_title: &str) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: filter, pszSpec: w!("*.json") }];
    let dialog: IFileDialog = if exporting {
        configured_output_dialog(&filters, 1, w!("json"), save_title)?.into()
    } else {
        configured_input_dialog(open_title, &filters)?.into()
    };
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = VIEW_BACKUP_REQUEST.take() {
        return Ok(modal_test::drive_view_backup(&dialog, owner, &path, cancel));
    }
    selected_filesystem_path(&dialog, owner)
}

fn configured_workspace_export_dialog() -> Result<IFileOpenDialog, FileDialogError> {
    configured_input_dialog("이전 업무 파일 선택", &[COMDLG_FILTERSPEC {
        pszName: w!("업무 내보내기 (*.json)"),
        pszSpec: w!("*.json"),
    }])
}

fn configured_input_dialog(title: &str, filters: &[COMDLG_FILTERSPEC]) -> Result<IFileOpenDialog, FileDialogError> {
    // The COM apartment stays alive until the dialog and returned Shell item are released.
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
    let title: Vec<_> = title.encode_utf16().chain([0]).collect();
    // These filters and names refer to static UTF-16 strings.
    unsafe {
        let options = dialog.GetOptions()? & !FOS_ALLNONSTORAGEITEMS;
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_FILEMUSTEXIST)?;
        // Without file types the dialog has no 파일 형식 list and shows every file.
        if !filters.is_empty() {
            dialog.SetFileTypes(filters)?;
        }
        dialog.SetTitle(PCWSTR(title.as_ptr()))?;
    }
    Ok(dialog)
}

pub(crate) mod exchange_files;
mod workspace_save;
pub(crate) use workspace_save::save_first_workspace_document;

pub(crate) fn save_new_document(
    owner: HWND,
    format: DocumentFormat,
) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_save_dialog(format)?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    modal_test::select_test_document_format(&dialog, format);
    let selected = office_formats::show_save_as(&dialog, owner)?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if selected.is_some() && let Some(after_selection) = modal_test::AFTER_DOCUMENT_SAVE_SELECTION.take() {
        modal_test::contained("after document save selection", (), after_selection);
    }
    Ok(selected)
}

pub(crate) fn open_portable_styles(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, false, w!("스타일 (*.json)"), w!(""), "스타일 가져오기")
}

pub(crate) fn save_portable_styles(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, true, w!("스타일 (*.json)"), w!("스타일 내보내기"), "")?
        .map(new_destination).transpose()
}

pub(crate) fn open_paragraph_outline_binding(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, false, w!("문단 개요 연결 (*.json)"), w!(""), "문단 개요 연결 가져오기")
}

pub(crate) fn save_paragraph_outline_binding(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    macro_exchange_path(owner, true, w!("문단 개요 연결 (*.json)"), w!("문단 개요 연결 내보내기"), "")?
        .map(new_destination).transpose()
}

pub(crate) fn save_paragraph_style_copy(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") }];
    let dialog = configured_output_dialog(&filters, 1, w!("hwpx"), w!("문단 스타일 사본 내보내기"))?;
    show_new_document_dialog(&dialog, owner)
}

pub(crate) fn save_password_copy(owner: HWND, format: DocumentFormat) -> Result<Option<PathBuf>, FileDialogError> {
    let selected = save_same_format_copy(owner, format, w!("암호 사본 저장"))?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if selected.is_some() {
        if let Some(after_selection) = modal_test::AFTER_PASSWORD_COPY_SELECTION.take() {
            modal_test::contained("after password copy selection", (), after_selection);
        }
    }
    Ok(selected)
}

pub(crate) fn save_unprotected_copy(owner: HWND, format: DocumentFormat) -> Result<Option<PathBuf>, FileDialogError> {
    save_same_format_copy(owner, format, w!("암호 없는 별도 사본 저장"))
}

/// 배포용 문서로 저장: an unused HWP file name.
pub(crate) fn save_distribution_copy(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    save_same_format_copy(owner, DocumentFormat::Hwp, w!("배포용 문서로 저장"))
}

pub(crate) fn save_hwp_sum_copy(owner: HWND, title: &str) -> Result<Option<PathBuf>, FileDialogError> {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    save_same_format_copy(owner, DocumentFormat::Hwp, PCWSTR(title.as_ptr()))
}

pub(crate) fn save_cell_endnote_document(owner: HWND, format: DocumentFormat) -> Result<Option<PathBuf>, FileDialogError> {
    let selected = save_same_format_copy(owner, format, w!("다른 이름으로 저장"))?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if selected.is_some() && let Some(after_selection) = modal_test::AFTER_CELL_ENDNOTE_SAVE_SELECTION.take() {
        modal_test::contained("after cell endnote save selection", (), after_selection);
    }
    Ok(selected)
}

fn save_same_format_copy(
    owner: HWND, format: DocumentFormat, title: PCWSTR,
) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let (filter, extension) = match format {
        DocumentFormat::Hwp => (COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp)"), pszSpec: w!("*.hwp") }, w!("hwp")),
        DocumentFormat::Hwpx => (COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") }, w!("hwpx")),
    };
    let filters = [filter];
    let dialog = configured_output_dialog(&filters, 1, extension, title)?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    modal_test::assert_password_save_filter(&dialog, &filters, extension);
    show_new_document_dialog(&dialog, owner)
}

pub(crate) mod office_formats;

fn show_new_document_dialog(dialog: &IFileSaveDialog, owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    show_new_document_dialog_with(dialog, owner, &[])
}

/// As [`show_new_document_dialog`], also taking the extensions in `more`.
fn show_new_document_dialog_with(dialog: &IFileSaveDialog, owner: HWND, more: &[&str]) -> Result<Option<PathBuf>, FileDialogError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = modal_test::FORM_SAVE_REQUEST.take() {
        return modal_test::drive_form_save(dialog, owner, &path, cancel).map(new_destination).transpose();
    }
    // 인터넷 문서 (*.htm) when 환경 설정 adds it to the types.
    let other: &[&str] = if crate::phrases::preference(crate::phrases::HTML_TYPE) { &["txt", "htm", "html"] } else { &["txt"] };
    let taken = [other, more].concat();
    let typed = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let listener: IFileDialogEvents = TypedName(typed.clone()).into();
    let subscription = unsafe { dialog.Advise(&listener)? };
    let chosen = selected_path_or(dialog, owner, &taken);
    unsafe { dialog.Unadvise(subscription)? };
    let mut path = chosen?;
    if !more.is_empty() && let Some(named) = path.as_deref().and_then(|chosen| as_typed(chosen, &typed.borrow(), &taken)) {
        path = Some(named);
    }
    path.map(new_destination).transpose()
}

/// Keeps the name as it stood in the box when 저장 was pressed, before Windows adds an extension.
#[implement(IFileDialogEvents)]
struct TypedName(std::rc::Rc<std::cell::RefCell<String>>);

#[allow(non_snake_case)]
impl IFileDialogEvents_Impl for TypedName_Impl {
    fn OnFileOk(&self, dialog: Ref<IFileDialog>) -> windows::core::Result<()> {
        let name = unsafe { dialog.ok()?.GetFileName()? };
        self.0.replace(String::from_utf16_lossy(unsafe { name.as_wide() }));
        unsafe { CoTaskMemFree(Some(name.0.cast())) };
        Ok(())
    }

    fn OnFolderChanging(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<()> { Ok(()) }
    fn OnFolderChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> { Ok(()) }
    fn OnSelectionChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> { Ok(()) }
    fn OnTypeChange(&self, _: Ref<IFileDialog>) -> windows::core::Result<()> { Ok(()) }
    fn OnShareViolation(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<FDE_SHAREVIOLATION_RESPONSE> { Ok(FDESVR_DEFAULT) }
    fn OnOverwrite(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> windows::core::Result<FDE_OVERWRITE_RESPONSE> { Ok(FDEOR_DEFAULT) }
}

/// The path without the extension Windows put after one that was typed: `a.docx` while 파일 형식
/// says *.hwp comes back as `a.docx.hwp`, though its name asks for a Word document.
fn as_typed(path: &Path, typed: &str, taken: &[&str]) -> Option<PathBuf> {
    let named = path.with_extension("");
    let extension = named.extension()?.to_str()?;
    let known = ["hwp", "hwpx"].iter().chain(taken).any(|known| extension.eq_ignore_ascii_case(known));
    let wanted = Path::new(typed).extension()?.to_str()?.eq_ignore_ascii_case(extension);
    (known && wanted).then_some(named)
}

#[cfg(test)]
#[test]
fn a_typed_extension_is_the_one_saved() {
    let taken = ["txt", "docx"];
    let named = |path: &str, typed: &str| as_typed(Path::new(path), typed, &taken);
    assert_eq!(named("C:/a.docx.hwp", "a.docx"), Some(PathBuf::from("C:/a.docx")));
    assert_eq!(named("C:/a.hwpx.hwp", "C:/a.HWPX"), Some(PathBuf::from("C:/a.hwpx")));
    assert_eq!(named("C:/a.docx.hwp", "a.docx.hwp"), None);
    assert_eq!(named("C:/v1.2.hwp", "v1.2"), None);
    assert_eq!(named("C:/a.hwp", "a"), None);
}

fn configured_save_dialog(format: DocumentFormat) -> Result<IFileSaveDialog, FileDialogError> {
    let mut filters = vec![
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp)"), pszSpec: w!("*.hwp") },
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") },
    ];
    // 텍스트 문서: the body text in 환경 설정 › 코드 형식 › 텍스트 저장's code.
    filters.push(COMDLG_FILTERSPEC { pszName: w!("텍스트 문서 (*.txt)"), pszSpec: w!("*.txt") });
    // 환경 설정 › 저장 파일 형식에 인터넷 문서(*.htm) 추가.
    if crate::phrases::preference(crate::phrases::HTML_TYPE) {
        filters.push(COMDLG_FILTERSPEC { pszName: w!("인터넷 문서 (*.htm)"), pszSpec: w!("*.htm;*.html") });
    }
    office_formats::push_save_types(&mut filters);
    let (index, extension) = match format {
        DocumentFormat::Hwp => (1, w!("hwp")),
        DocumentFormat::Hwpx => (2, w!("hwpx")),
    };
    configured_output_dialog(&filters, index, extension, w!("다른 이름으로 저장하기"))
}

/// 인쇄's 파일로 인쇄: where the printer's output is written.
pub(crate) fn save_print_file(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("인쇄 파일 (*.prn)"), pszSpec: w!("*.prn") }];
    let dialog = configured_output_dialog(&filters, 1, w!("prn"), w!("파일로 인쇄"))?;
    selected_filesystem_path(&dialog, owner)
}

pub(crate) fn save_new_pdf(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("PDF 문서 (*.pdf)"), pszSpec: w!("*.pdf") }];
    let dialog = configured_output_dialog(&filters, 1, w!("pdf"), w!("PDF로 내보내기"))?;
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = modal_test::PDF_SAVE_REQUEST.take() {
        return modal_test::drive_pdf_save(&dialog, owner, &path, cancel).map(new_pdf_destination).transpose();
    }
    selected_filesystem_path(&dialog, owner)?.map(new_pdf_destination).transpose()
}

pub(crate) fn open_review_attachments(owner: HWND) -> Result<Option<Vec<PathBuf>>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("검토 묶음에 넣을 붙임 선택", &[COMDLG_FILTERSPEC {
        pszName: w!("모든 파일 (*.*)"), pszSpec: w!("*.*"),
    }])?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT)?; }
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(paths) = modal_test::REVIEW_ATTACHMENT_REQUEST.take() {
        return Ok(Some(modal_test::drive_review_attachments(&dialog, owner, &paths)));
    }
    selected_review_attachments(&dialog, owner)
}

fn selected_review_attachments(dialog: &IFileOpenDialog, owner: HWND) -> Result<Option<Vec<PathBuf>>, FileDialogError> {
    if !show_filesystem_dialog(dialog, owner)? {
        return Ok(None);
    }
    let items = unsafe { dialog.GetResults()? };
    let count = unsafe { items.GetCount()? };
    if count as usize > MAX_REVIEW_ATTACHMENTS {
        return Err(FileDialogError::TooManyReviewAttachments);
    }
    if count == 0 {
        return Err(FileDialogError::InvalidPath);
    }
    let paths = (0..count).map(|index| {
        let item = unsafe { items.GetItemAt(index)? };
        filesystem_item_path(&item)
    }).collect::<Result<Vec<_>, FileDialogError>>()?;
    Ok(Some(paths))
}

pub(crate) fn save_new_review_bundle(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("검토 묶음 (*.zip)"), pszSpec: w!("*.zip") }];
    let dialog = configured_output_dialog(&filters, 1, w!("zip"), w!("새 검토 묶음 저장"))?;
    let validate = |path: PathBuf| {
        if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip")) {
            return Err(FileDialogError::UnsupportedZipFormat);
        }
        new_destination(path)
    };
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = modal_test::FORM_SAVE_REQUEST.take() {
        return modal_test::drive_filesystem_picker(&dialog, owner, &path, cancel).map(validate).transpose();
    }
    selected_filesystem_path(&dialog, owner)?.map(validate).transpose()
}

pub(crate) fn open_business_review_bundle(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("문서 검토 묶음 열기", &[COMDLG_FILTERSPEC {
        pszName: w!("검토 묶음 (*.zip)"), pszSpec: w!("*.zip"),
    }])?;
    let select = || selected_filesystem_path(&dialog, owner);
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    let select = || match modal_test::REVIEW_ARCHIVE_REQUEST.take() {
        Some(path) => Ok(modal_test::drive_filesystem_picker(&dialog, owner, &path, false)),
        None => select(),
    };
    let path = select()?;
    if path.as_ref().is_some_and(|path| !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))) {
        return Err(FileDialogError::UnsupportedZipFormat);
    }
    Ok(path)
}

fn configured_output_dialog(
    filters: &[COMDLG_FILTERSPEC],
    index: u32,
    extension: PCWSTR,
    title: PCWSTR,
) -> Result<IFileSaveDialog, FileDialogError> {
    // The COM apartment stays alive until the dialog and returned Shell item are released.
    let dialog: IFileSaveDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)? };
    // The picker supplies a name. The storage port checks rights and creates the file.
    unsafe {
        let options = dialog.GetOptions()? & !(FOS_ALLNONSTORAGEITEMS | FOS_OVERWRITEPROMPT);
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_PATHMUSTEXIST
            | FOS_STRICTFILETYPES | FOS_NOTESTFILECREATE)?;
        dialog.SetFileTypes(filters)?;
        dialog.SetFileTypeIndex(index)?;
        dialog.SetDefaultExtension(extension)?;
        dialog.SetTitle(title)?;
    }
    Ok(dialog)
}

fn selected_path(dialog: &IFileDialog, owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    selected_path_or(dialog, owner, &[])
}

/// As [`selected_path`], also accepting an absolute path with one of the `extra` extensions.
fn selected_path_or(dialog: &IFileDialog, owner: HWND, extra: &[&str]) -> Result<Option<PathBuf>, FileDialogError> {
    let path = selected_filesystem_path(dialog, owner)?;
    if let Some(path) = &path {
        let other = path.is_absolute() && path.extension().is_some_and(|extension| {
            extra.iter().any(|wanted| extension.eq_ignore_ascii_case(wanted))
        });
        if !other {
            validate_document_path(path)?;
        }
    }
    Ok(path)
}

fn show_filesystem_dialog(dialog: &IFileDialog, owner: HWND) -> Result<bool, FileDialogError> {
    // The caller supplies its live top-level HWND on the UI thread that opened the dialog.
    match unsafe { dialog.Show(Some(owner)) } {
        Ok(()) => Ok(true),
        Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn selected_filesystem_path(dialog: &IFileDialog, owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    if !show_filesystem_dialog(dialog, owner)? { return Ok(None); }
    // Successfully shown dialogs return an item and a task-allocated UTF-16 path.
    let item = unsafe { dialog.GetResult()? };
    Ok(Some(filesystem_item_path(&item)?))
}

fn filesystem_item_path(item: &windows::Win32::UI::Shell::IShellItem) -> Result<PathBuf, FileDialogError> {
    let wide = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH)? };
    if wide.is_null() {
        return Err(FileDialogError::InvalidPath);
    }
    let path = PathBuf::from(OsString::from_wide(unsafe { wide.as_wide() }));
    unsafe { CoTaskMemFree(Some(wide.0.cast())) };
    if !path.is_absolute() {
        return Err(FileDialogError::InvalidPath);
    }
    Ok(path)
}

fn validate_document_path(path: &Path) -> Result<(), FileDialogError> {
    if !path.is_absolute() {
        return Err(FileDialogError::InvalidPath);
    }
    document_format(path).map(|_| ()).ok_or(FileDialogError::UnsupportedFormat)
}

pub(crate) fn document_format(path: &Path) -> Option<DocumentFormat> {
    let extension = path.extension()?;
    if extension.eq_ignore_ascii_case("hwp") {
        Some(DocumentFormat::Hwp)
    } else if extension.eq_ignore_ascii_case("hwpx") {
        Some(DocumentFormat::Hwpx)
    } else {
        None
    }
}

fn new_destination(path: PathBuf) -> Result<PathBuf, FileDialogError> {
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
        Ok(_) => Err(FileDialogError::AlreadyExists),
        Err(error) => Err(FileDialogError::InspectDestination(error)),
    }
}

fn new_pdf_destination(path: PathBuf) -> Result<PathBuf, FileDialogError> {
    if !path.is_absolute() {
        return Err(FileDialogError::InvalidPath);
    }
    if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("pdf")) {
        return Err(FileDialogError::UnsupportedPdfFormat);
    }
    new_destination(path)
}

pub(crate) struct DialogApartment;

impl DialogApartment {
    pub(crate) fn enter() -> Result<Self, FileDialogError> {
        // Both successful initialization and an existing STA require a matching CoUninitialize.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()? };
        Ok(Self)
    }
}

impl Drop for DialogApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
pub(crate) mod modal_test;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_path_requires_an_absolute_supported_document() {
        for path in [r"C:\업무\계획.HWPX", r"\\server\shared\결과.hwp"] {
            assert!(validate_document_path(Path::new(path)).is_ok());
        }
        for path in [r"상대\계획.hwp", r"C:계획.hwp", r"\계획.hwp"] {
            assert!(matches!(validate_document_path(Path::new(path)), Err(FileDialogError::InvalidPath)));
        }
        assert!(matches!(validate_document_path(Path::new(r"C:\업무\계획.pdf")), Err(FileDialogError::UnsupportedFormat)));
    }

    #[test]
    fn new_save_selection_checks_existence_without_creating_or_replacing_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("계획.hwpx");
        assert_eq!(new_destination(path.clone()).unwrap(), path);
        assert!(!path.exists());
        fs::write(&path, b"prior content").unwrap();
        assert!(matches!(new_destination(path.clone()), Err(FileDialogError::AlreadyExists)));
        assert_eq!(fs::read(&path).unwrap(), b"prior content");
    }

    /// Hangul 2024 (12-15): 하이퍼링크's 기존 파일 찾아보기 is a 찾아보기 window without a 파일 형식
    /// list. A dialog made without file types must still be made.
    #[test]
    fn the_linked_file_dialog_is_hangul_s_browse_window_without_file_types() {
        assert_eq!(LINKED_FILE_TITLE, "찾아보기");
        let _apartment = DialogApartment::enter().unwrap();
        assert!(configured_input_dialog(LINKED_FILE_TITLE, &[]).is_ok());
        assert!(configured_input_dialog("연결할 한글 문서", &[COMDLG_FILTERSPEC { pszName: w!("한글 파일 (*.hwp;*.hwpx)"), pszSpec: w!("*.hwp;*.hwpx") }]).is_ok());
    }

    #[test]
    fn pdf_selection_is_absolute_pdf_and_new_only() {
        let directory = tempfile::tempdir().unwrap();
        let wrong = directory.path().join("문서.hwpx");
        assert!(matches!(new_pdf_destination(wrong), Err(FileDialogError::UnsupportedPdfFormat)));
        assert!(matches!(new_pdf_destination("상대.pdf".into()), Err(FileDialogError::InvalidPath)));
        let target = directory.path().join("문서.PDF");
        assert_eq!(new_pdf_destination(target.clone()).unwrap(), target);
        assert!(!target.exists());
        fs::write(&target, b"original").unwrap();
        assert!(matches!(new_pdf_destination(target.clone()), Err(FileDialogError::AlreadyExists)));
        assert_eq!(fs::read(target).unwrap(), b"original");
    }
}
