//! 보안 on the document in view: its passwords, 배포용 문서 and protected personal details.
use super::*;
use jueony_editor_native::document_security::{
    DistributionLimits, DocumentProtection, DocumentScript, PrivateDetail, PrivateField, PrivatePlace,
};
use jueony_editor_native::ProtectedFileOpen;
use zeroize::Zeroizing;

/// A personal detail found in the document, with its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FoundDetail {
    pub(crate) place: PrivatePlace,
    pub(crate) bytes: Range<usize>,
    pub(crate) text: String,
}

impl Preview {
    pub(crate) fn protection(&self) -> DocumentProtection {
        self.editor.document_protection(self.version)
    }

    /// The identity of the bound original of `version`, which its plain recovery drafts name.
    pub(crate) fn recovery_scope_key(&self, version: DocumentVersion) -> Result<jueony_editor_native::RecoveryScopeKey, FileError> {
        if self.version != version {
            return Err(FileError::ExternalChange);
        }
        self.editor.recovery_scope_key(version)
    }

    pub(crate) fn copy_allowed(&self) -> bool {
        self.editor.copy_allowed(self.version)
    }

    pub(crate) fn print_allowed(&self) -> bool {
        self.editor.print_allowed(self.version)
    }

    /// Opens the selected protected file in place of the document shown.
    pub(crate) fn attach_protected_file(&mut self, selected: ProtectedFileOpen, password: &[u8]) -> Result<(), FileError> {
        let path = selected.original_path().to_owned();
        let version = self.editor.attach_protected_file(selected, password)?;
        self.activate_open_file(version, path)
    }

    /// A document of its own for a new tab, opened from a protected file.
    pub(crate) fn new_protected_file(selected: ProtectedFileOpen, password: &[u8]) -> Result<Self, FileError> {
        let mut preview = Self::new_with_defaults(Default::default()).map_err(FileError::Document)?;
        preview.attach_protected_file(selected, password)?;
        Ok(preview)
    }

    /// The document password for the next `restore_untitled` of an encrypted draft.
    pub(crate) fn give_draft_password(&mut self, password: Zeroizing<Vec<u8>>) {
        self.draft_password = Some(password);
    }

    pub(super) fn restore_snapshot(&mut self, snapshot: &DraftSnapshot) -> Result<DocumentVersion, DocumentError> {
        let password = self.draft_password.take();
        if !snapshot.needs_password() {
            return snapshot.restore(&mut self.editor);
        }
        let password = password.ok_or(DocumentError::ProtectedDocument)?;
        snapshot.restore_with_password(&mut self.editor, &password)
    }

    /// Whether `password` is the document's 열기 암호.
    pub(crate) fn check_open_password(&self, password: &[u8]) -> bool {
        self.editor.check_open_password(self.version, password)
    }

    /// Whether `password` is the document's 쓰기 암호.
    pub(crate) fn check_write_password(&self, password: &str) -> bool {
        self.editor.write_password_record(self.version)
            .is_some_and(|record| crate::sealed_text::write_record_matches(&record, password))
    }

    /// With its 쓰기 암호 the document may be changed; false when the password is wrong.
    pub(crate) fn unlock_writing(&mut self, password: &str) -> bool {
        let Some(record) = self.editor.write_password_record(self.version) else { return false };
        crate::sealed_text::write_record_matches(&record, password) && self.editor.unlock_writing(self.version, &record).is_ok()
    }

    /// Changes the passwords the next save applies; None leaves one as it is, Some(None) removes it.
    /// The document then counts as changed, so 저장 writes it.
    pub(crate) fn set_document_passwords(
        &mut self, open: Option<Option<Zeroizing<Vec<u8>>>>, write: Option<Option<&str>>,
    ) -> Result<(), DocumentError> {
        let write = match write {
            Some(Some(password)) => Some(Some(crate::sealed_text::write_record(password).ok_or(DocumentError::EngineFailure)?)),
            Some(None) => Some(None),
            None => None,
        };
        self.editor.set_document_passwords(self.version, open, write)?;
        self.saved_version = None;
        Ok(())
    }

    pub(crate) fn write_distribution_copy(
        &self, target: PathBuf, password: &str, limits: DistributionLimits,
    ) -> Result<(), FileError> {
        self.editor.export_distribution_copy(self.version, target, password, limits).map(|_| ())
    }

    pub(crate) fn change_distribution_password(
        &mut self, current: &str, new: &str, limits: DistributionLimits,
    ) -> Result<(), FileError> {
        self.editor.change_distribution_password(self.version, current, new, limits).map(|_| ())
    }

    /// 배포용 문서 편집 and 암호 해제: the same file as an ordinary, changed document. Saving it
    /// replaces the 배포용 문서.
    pub(crate) fn release_distribution(&mut self, password: &str) -> Result<(), FileError> {
        let version = self.editor.release_distribution(self.version, password)?;
        // The engine already closed the 배포용 문서, so the released document is shown even if its
        // first page could not be laid out.
        match first_page(&self.editor, version) {
            Ok(page) => self.show_document(version, page),
            Err(_) => {
                self.version = version;
                self.page = None;
            }
        }
        self.saved_version = None;
        Ok(())
    }

    pub(crate) fn document_scripts(&self) -> Vec<DocumentScript> {
        self.editor.document_scripts(self.version).unwrap_or_default()
    }

    /// 개인 정보 찾아서 보호: every match anywhere in the document, in order.
    pub(crate) fn privacy_details(&self, kinds: &[crate::privacy::Kind], other: Option<&str>) -> Vec<FoundDetail> {
        use jueony_editor_native::story_edits::StoryKind;
        let Ok(infos) = self.editor.story_paragraphs(self.version) else { return Vec::new() };
        let mut found = Vec::new();
        for info in infos {
            let root = Paragraph { section: info.place.section, index: info.place.root };
            let place = match (info.kind, info.cell) {
                (StoryKind::Body, _) => PrivatePlace::Body(root),
                (_, Some((_, control, row, column))) => PrivatePlace::Cell(jueony_editor_native::CellParagraph {
                    table: jueony_editor_native::TableAddress { anchor: root, control }, row, column,
                    paragraph: info.place.steps.last().map_or(0, |step| step.2),
                }),
                _ => PrivatePlace::Story(info.place.clone()),
            };
            found.extend(crate::privacy::find(&info.text, kinds, other).into_iter()
                .map(|bytes| FoundDetail { place: place.clone(), text: info.text[bytes.clone()].to_owned(), bytes }));
        }
        found
    }

    /// The selected characters, one detail for each paragraph they reach.
    pub(crate) fn selected_details(&self) -> Vec<FoundDetail> {
        if let Some(focus) = self.cell_focus {
            let Ok(Some(bytes)) = self.active_selection() else { return Vec::new() };
            let cell = focus.caret.paragraph;
            let text = self.editor.cell_paragraph(self.version, cell).ok().and_then(|text| text.get(bytes.clone()));
            return text.filter(|text| !text.is_empty()).map(|text| FoundDetail {
                place: PrivatePlace::Cell(cell), bytes, text: text.to_owned(),
            }).into_iter().collect();
        }
        if self.cell_view_active() || self.has_read_only_body_span() {
            return Vec::new();
        }
        if !self.has_body_span() {
            return self.selected_body_range().map(|(range, text)| FoundDetail {
                place: PrivatePlace::Body(range.paragraph), bytes: range.bytes, text,
            }).into_iter().collect();
        }
        let Ok(Some(span)) = self.selection.span(self.caret) else { return Vec::new() };
        let mut found = Vec::new();
        if span.start.paragraph.section != span.end.paragraph.section {
            return found;
        }
        for index in span.start.paragraph.index..=span.end.paragraph.index {
            let paragraph = Paragraph { section: span.start.paragraph.section, index };
            let Ok(text) = self.editor.paragraph(self.version, paragraph) else { continue };
            let from = if paragraph == span.start.paragraph { span.start.byte } else { 0 };
            let to = if paragraph == span.end.paragraph { span.end.byte } else { text.len() };
            if let Some(selected) = text.get(from..to).filter(|selected| !selected.is_empty()) {
                found.push(FoundDetail { place: PrivatePlace::Body(paragraph), bytes: from..to, text: selected.to_owned() });
            }
        }
        found
    }

    /// The found detail after the caret, wrapping to the first one.
    pub(crate) fn next_detail(&self, found: &[FoundDetail]) -> Option<FoundDetail> {
        let caret = (self.caret.paragraph.section, self.caret.paragraph.index, self.caret.byte);
        found.iter().find(|detail| match &detail.place {
            PrivatePlace::Body(paragraph) => (paragraph.section, paragraph.index, detail.bytes.start) >= caret,
            PrivatePlace::Cell(cell) => (cell.table.anchor.section, cell.table.anchor.index) > (caret.0, caret.1),
            PrivatePlace::Story(place) => (place.section, place.root) > (caret.0, caret.1),
        }).or_else(|| found.first()).cloned()
    }

    /// Shows a found detail: selected in the body, the caret before it in its cell, or marked on
    /// the page anywhere else.
    pub(crate) fn show_detail(&mut self, detail: &FoundDetail) {
        match &detail.place {
            PrivatePlace::Body(paragraph) => {
                self.select_found_range(&TextRange { paragraph: *paragraph, bytes: detail.bytes.clone() });
            }
            PrivatePlace::Cell(paragraph) =>
                self.publish_cell_caret(self.version, CellTextPosition { paragraph: *paragraph, byte: detail.bytes.start }),
            PrivatePlace::Story(place) => {
                let info = self.editor.story_paragraphs(self.version).ok()
                    .and_then(|infos| infos.into_iter().find(|info| info.place == *place));
                if let Some(info) = info {
                    let fragments = self.show_story_place(&info, &detail.bytes, true).map_or_else(Vec::new, |(_, fragments)| fragments);
                    self.mark_found(place, detail.bytes.clone(), fragments);
                }
            }
        }
    }

    /// The protected details of the document, as encrypted texts.
    pub(crate) fn private_fields(&self) -> Vec<PrivateField> {
        self.editor.private_fields(self.version).unwrap_or_default()
    }

    /// Puts `details` behind `mask` as one undoable edit, their originals encrypted with `key`.
    pub(crate) fn protect_details(
        &mut self, details: &[FoundDetail], mask: char, key: &crate::sealed_text::SealKey,
    ) -> Result<usize, DocumentError> {
        let sealed = details.iter().map(|detail| Some(PrivateDetail {
            place: detail.place.clone(), bytes: detail.bytes.clone(), sealed: key.seal(&detail.text)?,
            // Hangul masks every character of a protected detail.
            shown: detail.text.chars().map(|_| mask).collect(),
        })).collect::<Option<Vec<_>>>().ok_or(DocumentError::EngineFailure)?;
        let version = self.editor.protect_private(self.version, &sealed)?;
        self.publish_private_change(version);
        Ok(sealed.len())
    }

    /// Puts the originals back, None keeping a detail protected.
    pub(crate) fn release_details(&mut self, originals: &[Option<String>]) -> Result<(), DocumentError> {
        let version = self.editor.release_private(self.version, originals)?;
        self.publish_private_change(version);
        Ok(())
    }

    pub(crate) fn reseal_details(&mut self, sealed: &[Option<String>]) -> Result<(), DocumentError> {
        let version = self.editor.reseal_private(self.version, sealed)?;
        self.publish_private_change(version);
        Ok(())
    }

    /// The caret stays in its paragraph; it moves to the start when its place is no longer there.
    fn publish_private_change(&mut self, version: DocumentVersion) {
        self.cancel_pending_input();
        if let Some(focus) = self.cell_focus {
            let at = CellTextPosition { byte: 0, ..focus.caret };
            return self.publish_cell_caret(version, at);
        }
        let paragraph = self.caret.paragraph;
        let byte = self.editor.paragraph(version, paragraph).ok()
            .filter(|text| text.is_char_boundary(self.caret.byte)).map_or(0, |_| self.caret.byte);
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph, byte } }));
    }
}
