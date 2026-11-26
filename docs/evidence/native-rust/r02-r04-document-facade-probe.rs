use jueony_editor_native::{DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLayout};

pub fn inspect(editor: &Jueony, version: DocumentVersion) -> Result<PageLayout, DocumentError> {
    editor.page_layout(version, 0..1)
}

pub fn reopen(editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, DocumentError> {
    let bytes = editor.encode_document(version, DocumentFormat::Hwpx)?;
    editor.open_document(&bytes)
}

#[cfg(raw_handle)]
pub fn raw_handle(editor: &Jueony, version: DocumentVersion) {
    let _ = editor.picture_document(version);
}

#[cfg(raw_type)]
pub use jueony_editor_native::DocumentCore;
