//! What 번역 takes from the document and where its result goes back. A block or paragraph is taken
//! as a clipboard piece, so its shapes, tables, pictures and notes come back with the translation
//! as one undo step; nothing touches the clipboard.

use super::*;
use crate::translation::Unit;

/// What was taken to be translated, at the version it was taken from.
pub(crate) struct TranslationSource {
    pub(crate) bytes: Vec<u8>,
    version: DocumentVersion,
    /// None for the whole document.
    place: Option<(ClipPlace, ClipSpot)>,
    /// The 열기 암호 a new document with the translation takes over.
    password: Option<jueony_editor_native::CopyPassword>,
}

impl Preview {
    /// Whether 번역 has a block to take: text or cells, not objects alone.
    pub(crate) fn translates_block(&self) -> bool {
        matches!(self.clip_source(), Some(ClipSource::Text { .. } | ClipSource::Cells { .. }))
    }

    pub(crate) fn translation_place_editable(&self) -> bool {
        !self.content_read_only() && self.editor.check_document_edit_policy(self.version).is_ok()
    }

    /// Byte length of the paragraph `spot` is in.
    fn paragraph_length(&self, spot: &ClipSpot) -> Option<usize> {
        if let Some(at) = spot.body() {
            return self.editor.paragraph(self.version, at.paragraph).ok().map(str::len);
        }
        if let Some(at) = spot.cell() {
            if let Ok(text) = self.editor.cell_paragraph(self.version, at.paragraph) {
                return Some(text.len());
            }
        }
        let address = jueony_editor_native::NestedCellAddress { anchor: spot.anchor, path: spot.path.clone() };
        self.editor.nested_cell_text(self.version, &address).ok().map(str::len)
    }

    pub(crate) fn translation_source(&self, unit: Unit) -> Result<TranslationSource, &'static str> {
        const NO_PLACE: &str = "이 자리의 문단은 번역할 수 없습니다. 본문이나 표 안에 커서를 놓으세요.";
        let password = self.editor.password_for_copy(self.version);
        let source = match unit {
            Unit::Document => {
                let bytes = self.editor.encode_document(self.version, self.preferred_format()).ok()
                    .or_else(|| self.editor.conversion_hwpx(self.version)).ok_or("번역할 문서를 준비하지 못했습니다.")?;
                return Ok(TranslationSource { bytes, version: self.version, place: None, password });
            }
            Unit::Block => self.clip_source().filter(|source| matches!(source, ClipSource::Text { .. } | ClipSource::Cells { .. }))
                .ok_or("번역할 글이나 셀을 블록으로 고르세요.")?,
            Unit::Paragraph => {
                let Some(ClipPlace::Text { start: mut spot, .. }) = self.clip_place(false) else { return Err(NO_PLACE) };
                let length = self.paragraph_length(&spot).ok_or(NO_PLACE)?;
                spot.byte = 0;
                ClipSource::Text { end: ClipSpot { byte: length, ..spot.clone() }, start: spot }
            }
        };
        let (place, mut end) = match &source {
            ClipSource::Text { start, end } => (ClipPlace::Text { start: start.clone(), end: end.clone() }, end.clone()),
            ClipSource::Cells { table, rows, columns } => (
                ClipPlace::Cells { table: table.clone(), row: rows.0, column: columns.0, content_only: true },
                ClipSpot { anchor: table.anchor, path: table.path.clone(), byte: 0 },
            ),
            _ => return Err(NO_PLACE),
        };
        end.byte = self.paragraph_length(&end).ok_or(NO_PLACE)?;
        let piece = self.editor.clip_read(self.version, ClipRead::Piece(&source)).map_err(|_| "고른 내용을 번역할 수 없습니다.")?;
        Ok(TranslationSource { bytes: piece.document, version: self.version, place: Some((place, end)), password })
    }

    /// Whether the document is as it was when `source` was taken.
    pub(crate) fn holds_translation_source(&self, source: &TranslationSource) -> bool {
        self.version == source.version
    }

    /// Puts the translated `piece` over what was taken, or after its paragraph, as one undo step.
    pub(crate) fn put_translation(&mut self, source: &TranslationSource, piece: &[u8], after: bool) -> Result<(), DocumentError> {
        if !self.holds_translation_source(source) {
            return Err(DocumentError::StaleVersion);
        }
        let (place, end) = source.place.as_ref().ok_or(DocumentError::InvalidRange)?;
        let below = ClipPlace::Text { start: end.clone(), end: end.clone() };
        self.clip_edit(ClipEdit::Paste { content: ClipContent::Piece(piece), place: if after { &below } else { place } })
    }

    /// The translation as a new untitled document, under the 열기 암호 of the document it was made from.
    pub(crate) fn new_translated_document(source: &TranslationSource, translated: &[u8]) -> Result<Self, DocumentError> {
        let format = jueony_editor_native::DocumentFormat::Hwpx;
        // A piece's first paragraph only holds its section's settings.
        let whole = if source.place.is_some() {
            jueony_editor_native::document_copy(translated, &jueony_editor_native::CopyPart::Piece, format).ok_or(DocumentError::EngineFailure)?
        } else {
            translated.to_vec()
        };
        let mut preview = Self::new_reviewed_document_copy(&whole, format)?;
        if let Some(password) = &source.password {
            preview.editor.protect_copy(preview.version, password)?;
        }
        Ok(preview)
    }
}
