//! The file types of other programs in 불러오기 and 다른 이름으로 저장하기, and the dialogs of 블록 저장,
//! 모바일 최적화 문서로 저장하기 and the PDF and picture conversions.
use super::*;
use jueony_editor_native::office_formats::OfficeFormat;
use std::cell::Cell;

/// Extensions 불러오기 takes besides HWP and HWPX.
pub(super) const OPENED: &[&str] = &["txt", "htm", "html", "docx", "rtf", "odt", "hml", "doc"];
/// Extensions 다른 이름으로 저장하기 takes besides HWP, HWPX and what 환경 설정 adds.
const SAVED: &[&str] = &["html", "docx", "doc", "rtf", "odt", "hml"];

thread_local! {
    /// The place of 한글 97 문서 in the last list of types, and whether it was chosen: its
    /// extension is the same as 한글 문서's.
    static HWP97_PLACE: Cell<u32> = const { Cell::new(0) };
    static HWP97_CHOSEN: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn push_open_types(filters: &mut Vec<COMDLG_FILTERSPEC>) {
    filters.extend([
        COMDLG_FILTERSPEC { pszName: w!("Word 문서 (*.docx; *.doc)"), pszSpec: w!("*.docx;*.doc") },
        COMDLG_FILTERSPEC { pszName: w!("서식 있는 문자열 (*.rtf)"), pszSpec: w!("*.rtf") },
        COMDLG_FILTERSPEC { pszName: w!("개방형 문서 (*.odt)"), pszSpec: w!("*.odt") },
        COMDLG_FILTERSPEC { pszName: w!("HWPML 문서 (*.hml)"), pszSpec: w!("*.hml") },
    ]);
}

pub(super) fn push_save_types(filters: &mut Vec<COMDLG_FILTERSPEC>) {
    filters.extend([
        COMDLG_FILTERSPEC { pszName: w!("Word 문서 (*.docx)"), pszSpec: w!("*.docx") },
        COMDLG_FILTERSPEC { pszName: w!("Word 97-2003 문서 - RTF 내용 (*.doc)"), pszSpec: w!("*.doc") },
        COMDLG_FILTERSPEC { pszName: w!("서식 있는 문자열 (*.rtf)"), pszSpec: w!("*.rtf") },
        COMDLG_FILTERSPEC { pszName: w!("개방형 문서 (*.odt)"), pszSpec: w!("*.odt") },
        COMDLG_FILTERSPEC { pszName: w!("서식 있는 인터넷 문서 (*.html)"), pszSpec: w!("*.html") },
        COMDLG_FILTERSPEC { pszName: w!("HWPML 문서 (*.hml)"), pszSpec: w!("*.hml") },
        COMDLG_FILTERSPEC { pszName: w!("한글 97 문서 (*.hwp)"), pszSpec: w!("*.hwp") },
    ]);
    HWP97_PLACE.set(filters.len() as u32);
}

pub(super) fn show_save_as(dialog: &IFileSaveDialog, owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    HWP97_CHOSEN.set(false);
    let selected = show_new_document_dialog_with(dialog, owner, SAVED)?;
    if selected.is_some() {
        HWP97_CHOSEN.set(unsafe { dialog.GetFileTypeIndex() }.is_ok_and(|index| index == HWP97_PLACE.get()));
    }
    Ok(selected)
}

/// The other format the path just chosen in 다른 이름으로 저장하기 asks for; none for HWP, HWPX and
/// the kinds 환경 설정 rules.
pub(crate) fn chosen_format(path: &Path) -> Option<OfficeFormat> {
    if document_format(path) == Some(DocumentFormat::Hwp) {
        return HWP97_CHOSEN.get().then_some(OfficeFormat::Hwp97);
    }
    OfficeFormat::of(path).filter(|_| path.extension().is_some_and(|extension| SAVED.iter().any(|known| extension.eq_ignore_ascii_case(known))))
}

/// 블록 저장: the file the selected block goes into, and its format when it is not HWP or HWPX.
pub(crate) fn save_block(owner: HWND) -> Result<Option<(PathBuf, Option<OfficeFormat>)>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let mut filters = vec![
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp)"), pszSpec: w!("*.hwp") },
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") },
        COMDLG_FILTERSPEC { pszName: w!("텍스트 문서 (*.txt)"), pszSpec: w!("*.txt") },
    ];
    push_save_types(&mut filters);
    let dialog = configured_output_dialog(&filters, 2, w!("hwpx"), w!("블록 저장"))?;
    let path = show_save_as(&dialog, owner)?;
    Ok(path.map(|path| {
        let format = chosen_format(&path).or_else(|| OfficeFormat::of(&path));
        (path, format)
    }))
}

/// 한글 97 문서로 저장하기.
pub(crate) fn save_hwp97(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [COMDLG_FILTERSPEC { pszName: w!("한글 97 문서 (*.hwp)"), pszSpec: w!("*.hwp") }];
    let dialog = configured_output_dialog(&filters, 1, w!("hwp"), w!("한글 97 문서로 저장하기"))?;
    selected_path(&dialog, owner)?.map(new_destination).transpose()
}

/// 모바일 최적화 문서로 저장하기.
pub(crate) fn save_phone_copy(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") },
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwp)"), pszSpec: w!("*.hwp") },
    ];
    let dialog = configured_output_dialog(&filters, 1, w!("hwpx"), w!("모바일 최적화 문서로 저장하기"))?;
    selected_path(&dialog, owner)?.map(new_destination).transpose()
}

/// The file a PDF or picture is converted into: HWPX or DOCX.
pub(crate) fn save_converted(owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = [
        COMDLG_FILTERSPEC { pszName: w!("한글 문서 (*.hwpx)"), pszSpec: w!("*.hwpx") },
        COMDLG_FILTERSPEC { pszName: w!("Word 문서 (*.docx)"), pszSpec: w!("*.docx") },
    ];
    let dialog = configured_output_dialog(&filters, 1, w!("hwpx"), w!("변환한 문서 저장"))?;
    let path = selected_filesystem_path(&dialog, owner)?;
    if path.as_deref().is_some_and(|path| document_format(path) != Some(DocumentFormat::Hwpx) && OfficeFormat::of(path) != Some(OfficeFormat::Docx)) {
        return Err(FileDialogError::UnsupportedFormat);
    }
    path.map(new_destination).transpose()
}

/// The pictures 그림을 오피스 문서로 변환하기 reads.
pub(crate) fn open_pictures(owner: HWND) -> Result<Option<Vec<PathBuf>>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_input_dialog("그림에서 글자 가져오기", &[COMDLG_FILTERSPEC {
        pszName: w!("그림 파일 (*.png; *.jpg; *.jpeg; *.bmp; *.tif; *.tiff; *.gif)"), pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.tif;*.tiff;*.gif"),
    }])?;
    unsafe { dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT)?; }
    chosen_files(&dialog, owner)
}

/// The files chosen in a dialog that takes several.
pub(super) fn chosen_files(dialog: &IFileOpenDialog, owner: HWND) -> Result<Option<Vec<PathBuf>>, FileDialogError> {
    if !show_filesystem_dialog(dialog, owner)? {
        return Ok(None);
    }
    let items = unsafe { dialog.GetResults()? };
    let count = unsafe { items.GetCount()? };
    let mut paths = Vec::new();
    for index in 0..count {
        let item = unsafe { items.GetItemAt(index)? };
        paths.push(filesystem_item_path(&item)?);
    }
    Ok(Some(paths))
}
