//! The files XML 문서, 점자로 바꾸기 and DAISY로 저장하기 read and write.

use std::path::PathBuf;

use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::core::w;

use super::{DialogApartment, FileDialogError, HWND, configured_input_dialog, configured_output_dialog, new_destination, selected_filesystem_path};

/// What a new file will hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExchangeFile {
    Xml,
    Brf,
    BrailleText,
    Daisy,
}

/// An XML file; with `schema`, an XML Schema too.
pub(crate) fn open_xml(owner: HWND, title: &str, schema: bool) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let filters = if schema {
        [COMDLG_FILTERSPEC { pszName: w!("XML 스키마와 XML 문서 (*.xsd; *.xml)"), pszSpec: w!("*.xsd;*.xml") }]
    } else {
        [COMDLG_FILTERSPEC { pszName: w!("XML 문서 (*.xml)"), pszSpec: w!("*.xml") }]
    };
    let dialog = configured_input_dialog(title, &filters)?;
    selected_filesystem_path(&dialog, owner)
}

/// A file that does not exist yet.
pub(crate) fn save_exchange_file(owner: HWND, kind: ExchangeFile) -> Result<Option<PathBuf>, FileDialogError> {
    let _apartment = DialogApartment::enter()?;
    let (name, pattern, extension, title) = match kind {
        ExchangeFile::Xml => (w!("XML 문서 (*.xml)"), w!("*.xml"), w!("xml"), w!("XML 문서로 저장하기")),
        ExchangeFile::Brf => (w!("점자 파일 (*.brf)"), w!("*.brf"), w!("brf"), w!("점자 파일로 저장하기")),
        ExchangeFile::BrailleText => (w!("유니코드 점자 텍스트 (*.txt)"), w!("*.txt"), w!("txt"), w!("점자 텍스트로 저장하기")),
        ExchangeFile::Daisy => (w!("DAISY 도서 (*.opf)"), w!("*.opf"), w!("opf"), w!("DAISY로 저장하기")),
    };
    let filters = [COMDLG_FILTERSPEC { pszName: name, pszSpec: pattern }];
    let dialog = configured_output_dialog(&filters, 1, extension, title)?;
    selected_filesystem_path(&dialog, owner)?.map(new_destination).transpose()
}
