//! What 다른 이름으로 저장하기's other formats, 블록 저장 and 불러오기 need of the document shown.
use super::*;
use jueony_editor_native::CopyPart;

impl Preview {
    /// A document made from another program's file: untitled, so 저장 asks for a name and the
    /// file it came from is never written.
    pub(crate) fn new_converted(bytes: &[u8]) -> Result<Self, DocumentError> {
        let mut preview = Self::new_with_defaults(Default::default())?;
        let version = preview.editor.open_document(bytes)?;
        preview.activate_document(version)?;
        preview.saved_version = None;
        Ok(preview)
    }

    /// What makes the document's HWPX on another thread, and the name its copies go by.
    pub(crate) fn conversion_work(&self) -> Option<(jueony_editor_native::ConversionJob, String)> {
        // Tests keep to the one document they made.
        if cfg!(test) {
            let (bytes, title) = self.conversion_source()?;
            return Some((Box::new(move || Some(bytes)), title));
        }
        if self.protection().distribution.is_some() {
            return None;
        }
        Some((self.editor.conversion_job(self.version)?, self.copy_title()))
    }

    fn copy_title(&self) -> String {
        self.file_path().and_then(Path::file_stem).map_or_else(|| "빈 문서".to_owned(), |stem| stem.to_string_lossy().into_owned())
    }

    /// The document as HWPX and the name its copies go by.
    pub(crate) fn conversion_source(&self) -> Option<(Vec<u8>, String)> {
        // No other file is made from a 배포용 문서.
        if self.protection().distribution.is_some() {
            return None;
        }
        Some((self.editor.conversion_hwpx(self.version)?, self.copy_title()))
    }

    /// The selected block as a copy of its own, when it is of a kind [`Self::selected_part`] does
    /// not name: several paragraphs of one cell, and text or cells of a table inside another.
    pub(crate) fn selected_piece(&self) -> Option<Vec<u8>> {
        use jueony_editor_native::clip_model::ClipRead;
        let source = self.clip_source()?;
        self.editor.clip_read(self.version, ClipRead::Piece(&source)).ok().map(|piece| piece.document)
    }

    /// The selected block: body text, text in one cell paragraph, a block of cells or one object.
    pub(crate) fn selected_part(&self) -> Option<CopyPart> {
        if let Some((path, CellViewLocation::Block { anchor, focus })) = self.cell_view_location() {
            return path.owners().is_empty().then(|| CopyPart::Cells {
                table: path.root(),
                rows: (anchor.row.min(focus.row), anchor.row.max(focus.row)),
                columns: (anchor.column.min(focus.column), anchor.column.max(focus.column)),
            });
        }
        if let Some((version, _, object)) = self.picture_focus
            && version == self.version
        {
            return Some(CopyPart::Object(object));
        }
        if let Some((rectangle, _)) = self.selected_rectangle() {
            return Some(CopyPart::Object(rectangle.owner));
        }
        if let Some(focus) = self.cell_focus {
            let (caret, anchor) = (focus.caret.byte, focus.anchor.filter(|anchor| *anchor != focus.caret.byte)?);
            return Some(CopyPart::CellText { paragraph: focus.caret.paragraph, bytes: anchor.min(caret)..anchor.max(caret) });
        }
        let (from, to) = self.section_scope_selection()?;
        Some(CopyPart::Text { from, to })
    }
}
