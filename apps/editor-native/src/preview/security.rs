//! 보안 on the document in view: its passwords, 배포용 문서 and protected personal details.
use super::*;
use jueony_editor_native::document_security::{
    DistributionLimits, DocumentProtection, DocumentScript, PrivateDetail, PrivateField, PrivatePlace,
};
use jueony_editor_native::story_edits::{StoryAddress, StoryKind};
use jueony_editor_native::{ConversionPlace, ProtectedFileOpen};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

/// A personal detail found in the document, with its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FoundDetail {
    pub(crate) place: PrivatePlace,
    pub(crate) bytes: Range<usize>,
    pub(crate) text: String,
}

/// The same paragraph as the story edits name it.
fn story_address(place: ConversionPlace) -> StoryAddress {
    let (anchor, steps) = match place {
        ConversionPlace::Body(anchor) => (anchor, Vec::new()),
        ConversionPlace::Story { anchor, path } => (anchor, path),
        ConversionPlace::Attached { anchor, control, paragraph } => (anchor, vec![(control, 0, paragraph)]),
    };
    StoryAddress { section: anchor.section, master: None, root: anchor.index, steps }
}

/// The paragraph that holds the object the paragraph at `place` stands in, and that object's number.
fn holder(place: &StoryAddress) -> Option<(StoryAddress, usize)> {
    let mut owner = place.clone();
    let (control, _, _) = owner.steps.pop()?;
    Some((owner, control))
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

    /// The selected characters wherever they can be selected: the body, 칸 단위 블록, cells of any
    /// table (several cells too), a chosen 글상자 and the block a 머리말/꼬리말, 각주/미주 or 글상자 box
    /// left. The tables, boxes and captions inside the selection belong to it. Each detail is one
    /// stretch between objects, fields and tabs.
    pub(crate) fn selected_details(&self) -> Vec<FoundDetail> {
        let areas: Vec<(StoryAddress, Range<usize>)> = if self.column_block_active() {
            self.column_block_ranges().into_iter().map(|range| (super::story_tools::body_story(range.paragraph), range.bytes)).collect()
        } else {
            let Ok(target) = self.format_target() else { return Vec::new() };
            if super::text_format::is_caret(&target) {
                return Vec::new();
            }
            self.editor.format_places(self.version, &target).unwrap_or_default().into_iter()
                .map(|(place, bytes)| (story_address(place), bytes)).collect()
        };
        let count = areas.len();
        // The characters taken of each paragraph, and whether the selection goes on after it.
        let areas: BTreeMap<StoryAddress, (Range<usize>, bool)> = areas.into_iter().enumerate()
            .map(|(index, (place, bytes))| (place, (bytes, index + 1 < count))).collect();
        // The selected objects of the paragraphs passed so far; a paragraph comes before what its
        // objects hold.
        let mut objects: BTreeMap<StoryAddress, Vec<usize>> = BTreeMap::new();
        let mut found = Vec::new();
        for info in self.editor.story_paragraphs(self.version).unwrap_or_default() {
            let held = || {
                let (owner, control) = holder(&info.place)?;
                (matches!(info.kind, StoryKind::Cell | StoryKind::TextBox | StoryKind::Caption)
                    && objects.get(&owner).is_some_and(|controls| controls.contains(&control))).then(|| (0..info.text.len(), true))
            };
            let Some((bytes, goes_on)) = areas.get(&info.place).cloned().or_else(held) else { continue };
            let length = info.text.len();
            let to_end = bytes.end == length && (goes_on || bytes.start == 0);
            let inside = info.controls.iter().filter(|control| {
                !control.is_field && control.byte >= bytes.start && (control.byte < bytes.end || to_end && control.byte == length)
            }).map(|control| control.slot).collect();
            objects.insert(info.place.clone(), inside);
            for part in self.editor.protectable_text(self.version, &info.place, &bytes).unwrap_or_default() {
                if let Some(text) = info.text.get(part.clone()) {
                    found.push(FoundDetail { place: PrivatePlace::Story(info.place.clone()), text: text.to_owned(), bytes: part });
                }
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
        // What could not be put back as it was is not taken.
        if details.iter().any(|detail| detail.text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n')) {
            return Err(DocumentError::Unsupported);
        }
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
        // Chosen cells stay chosen, also in a table inside another.
        if let Some((path, location)) = self.cell_view_location() {
            let at = match location {
                CellViewLocation::Caret { cell, paragraph, .. } => CellViewLocation::Caret { cell, paragraph, byte: 0 },
                block => block,
            };
            let caret = TextPosition { paragraph: path.root().anchor, byte: 0 };
            self.apply_edit(Ok(EditReceipt { version, caret }));
            self.set_cell_view(path, at);
            return;
        }
        let paragraph = self.caret.paragraph;
        let byte = self.editor.paragraph(version, paragraph).ok()
            .filter(|text| text.is_char_boundary(self.caret.byte)).map_or(0, |_| self.caret.byte);
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph, byte } }));
    }
}

#[cfg(all(test, windows))]
mod selection_tests {
    use super::*;
    use crate::sealed_text::{Opener, SealKey};
    use jueony_editor_native::note_editing::BodyNoteKind;
    use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, ReplaceCellText};

    fn texts(preview: &Preview) -> Vec<String> {
        preview.selected_details().into_iter().map(|detail| detail.text).collect()
    }

    /// Protects the selection, saves and opens the document in both formats, and takes the
    /// protection off again there with the password.
    fn protects_and_releases(preview: &mut Preview, expected: &[&str]) {
        let all = |preview: &Preview| preview.editor.story_paragraphs(preview.version).unwrap().into_iter().map(|info| info.text).collect::<Vec<_>>();
        let formats = [jueony_editor_native::DocumentFormat::Hwp, jueony_editor_native::DocumentFormat::Hwpx];
        let reopen = |preview: &Preview, format| {
            let bytes = preview.editor.encode_document(preview.version, format).unwrap();
            Preview::new_reviewed_document_copy(&bytes, format).unwrap()
        };
        let before = all(preview);
        let saved = formats.map(|format| all(&reopen(preview, format)));
        let details = preview.selected_details();
        assert_eq!(details.iter().map(|detail| detail.text.as_str()).collect::<Vec<_>>(), expected);
        let key = SealKey::new("password").unwrap();
        assert_eq!(preview.protect_details(&details, '*', &key), Ok(expected.len()));
        assert!(expected.iter().all(|text| !all(preview).concat().contains(text)));
        for (format, saved) in formats.into_iter().zip(saved) {
            let mut reopened = reopen(preview, format);
            let fields = reopened.private_fields();
            assert_eq!(fields.len(), expected.len(), "{format:?}");
            let originals = |password: &str| {
                let mut opener = Opener::new(password);
                fields.iter().map(|field| opener.open(field.sealed.as_deref()?).map(|text| text.to_string())).collect::<Vec<_>>()
            };
            assert!(originals("another").iter().all(Option::is_none), "{format:?}");
            reopened.release_details(&originals("password")).unwrap();
            assert!(reopened.private_fields().is_empty(), "{format:?}");
            assert_eq!(all(&reopened), saved, "{format:?}");
        }
        preview.restore_history(false);
        assert_eq!(all(preview), before);
    }

    fn table_with_text() -> (Preview, jueony_editor_native::TableAddress) {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        for ((row, column), replacement) in [((0, 0), "가나 하나"), ((0, 1), "다라"), ((1, 0), "마바"), ((1, 1), "사아")] {
            let range = CellTextRange { paragraph: CellParagraph { table, row, column, paragraph: 0 }, bytes: 0..0 };
            preview.version = preview.editor.replace_cell_text(ReplaceCellText { version: preview.version, range, replacement }).unwrap().version;
        }
        preview.apply_edit(Ok(EditReceipt { version: preview.version, caret: TextPosition { paragraph: table.anchor, byte: 0 } }));
        (preview, table)
    }

    #[test]
    fn a_block_over_cells_is_protected_and_released() {
        let (mut preview, table) = table_with_text();
        assert!(texts(&preview).is_empty(), "a caret selects nothing");
        let path = CellTablePath::new(table, &[]).unwrap();
        let cell = |row, column| CellCoordinate { row, column };
        preview.set_cell_view(path, CellViewLocation::Block { anchor: cell(0, 0), focus: cell(1, 0) }).unwrap();
        protects_and_releases(&mut preview, &["가나 하나", "마바"]);
    }

    #[test]
    fn a_block_in_a_table_inside_a_table_is_protected_and_released() {
        let mut preview = Preview::new().unwrap();
        let insertion = preview.body_insertion().unwrap();
        preview.insert_table(insertion, TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        preview.insert_table_in_cell(2, 2).unwrap();
        assert_eq!(preview.type_in_nested_cell("nest one"), Some(true));
        for _ in 0..3 {
            preview.extend_cell_view(-1, 0);
        }
        protects_and_releases(&mut preview, &["one"]);
    }

    #[test]
    fn a_block_left_in_a_header_or_a_note_is_protected_and_released() {
        let mut preview = Preview::new().unwrap();
        let target = preview.header_footer_target();
        preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
        let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
        assert_eq!(preview.apply_header_footer_text(version, address, &original, "head abc end"), Ok(true));
        preview.remember_story_block(StoryBlockOwner::HeaderFooter(address), "head abc end", (5, 8));
        protects_and_releases(&mut preview, &["abc"]);

        let mut preview = Preview::new().unwrap();
        for unit in "본문".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let (version, address, prefix) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
        let typed = format!("{prefix}note 1234");
        assert_eq!(preview.apply_body_note_text(version, address, &prefix, &typed), Ok(true));
        let start = prefix.encode_utf16().count() + 5;
        preview.remember_story_block(StoryBlockOwner::Note(address), &typed, (start, start + 4));
        protects_and_releases(&mut preview, &["1234"]);
    }

    #[test]
    fn places_name_the_same_paragraph_for_both_edits() {
        let anchor = Paragraph { section: 1, index: 2 };
        let nested = story_address(ConversionPlace::Story { anchor, path: vec![(0, 3, 1), (2, 0, 4)] });
        assert_eq!((nested.section, nested.root, nested.master), (1, 2, None));
        let (owner, control) = holder(&nested).unwrap();
        assert_eq!((owner.steps.clone(), control), (vec![(0, 3, 1)], 2));
        let (body, control) = holder(&owner).unwrap();
        assert_eq!((body.clone(), control), (story_address(ConversionPlace::Body(anchor)), 0));
        assert!(holder(&body).is_none());
        assert_eq!(story_address(ConversionPlace::Attached { anchor, control: 5, paragraph: 6 }).steps, [(5, 0, 6)]);
    }
}
