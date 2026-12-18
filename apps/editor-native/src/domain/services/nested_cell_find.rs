use super::*;
use crate::CellReplacementReceipt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellPathStep {
    pub control: usize,
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedCellAddress {
    pub anchor: Paragraph,
    pub path: Vec<CellPathStep>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedCellTextMatch {
    pub(crate) version: DocumentVersion,
    address: NestedCellAddress,
    bytes: Range<usize>,
}

impl NestedCellTextMatch {
    pub fn version(&self) -> DocumentVersion { self.version }
    pub fn address(&self) -> &NestedCellAddress { &self.address }
    pub fn bytes(&self) -> Range<usize> { self.bytes.clone() }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedCellTextMatches {
    pub version: DocumentVersion,
    pub matches: Vec<NestedCellTextMatch>,
    pub has_more: bool,
}

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn nested_text_cut_bold_runs(
        &self, doc: &EngineDocument<E>, address: &NestedCellAddress, bytes: Range<usize>,
    ) -> Result<Vec<Range<usize>>, DocumentError> {
        self.engine.nested_text_cut_bold_runs(&doc.document, address, bytes)
    }

    pub(crate) fn nested_cell_text<'a>(
        &self, doc: &'a EngineDocument<E>, address: &NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        self.engine.nested_cell_text(&doc.document, address)
    }

    pub(crate) fn read_nested_table_caption<'a>(
        &self, doc: &'a EngineDocument<E>, page: u32, address: &NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        self.engine.read_nested_table_caption(&doc.document, page, address)
    }

    pub(crate) fn read_nested_top_caption_for_end_edit<'a>(
        &self, doc: &'a EngineDocument<E>, page: u32, address: &NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        self.engine.read_nested_top_caption_for_end_edit(&doc.document, page, address)
    }

    pub(crate) fn change_nested_top_caption_end(
        &self, doc: &mut EngineDocument<E>, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let (version, ()) = self.record_optional_change(doc, |engine, doc| {
            let changed = engine.change_nested_top_caption_end(doc, page, address, source, replacement)?;
            Ok(((), changed))
        })?;
        Ok(version)
    }

    pub(crate) fn change_nested_bottom_caption_end(
        &self, doc: &mut EngineDocument<E>, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let (version, ()) = self.record_optional_change(doc, |engine, doc| {
            let changed = engine.change_nested_bottom_caption_end(doc, page, address, source, replacement)?;
            Ok(((), changed))
        })?;
        Ok(version)
    }

    pub(crate) fn change_nested_top_caption_hangul_end(
        &self, doc: &mut EngineDocument<E>, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let (version, ()) = self.record_optional_change(doc, |engine, doc| {
            let changed = engine.change_nested_top_caption_hangul_end(doc, page, address, source, replacement)?;
            Ok(((), changed))
        })?;
        Ok(version)
    }

    pub(crate) fn nested_bottom_caption_evidence(
        &self, doc: &EngineDocument<E>, page: u32, address: &NestedCellAddress,
    ) -> Result<(crate::DocumentFormat, String, [u8; 32]), DocumentError> {
        self.engine.nested_bottom_caption_evidence(&doc.document, page, address)
    }

    pub(crate) fn nested_top_caption_evidence(
        &self, doc: &EngineDocument<E>, page: u32, address: &NestedCellAddress, hangul: bool,
    ) -> Result<(crate::DocumentFormat, String, [u8; 32]), DocumentError> {
        if hangul {
            self.engine.nested_top_caption_evidence_for_mode(&doc.document, page, address, true)
        } else {
            self.engine.nested_top_caption_evidence(&doc.document, page, address)
        }
    }

    pub(crate) fn read_positioned_nested_caption<'a>(
        &self, doc: &'a EngineDocument<E>, page: u32, address: &NestedCellAddress, direction: crate::NestedCaptionDirection,
    ) -> Result<&'a str, DocumentError> {
        self.engine.read_positioned_nested_caption(&doc.document, page, address, direction)
    }

    pub(crate) fn replace_positioned_nested_caption(
        &self, doc: &mut EngineDocument<E>, page: u32, address: &NestedCellAddress,
        source: &str, replacement: &str, direction: crate::NestedCaptionDirection,
    ) -> Result<DocumentVersion, DocumentError> {
        let (version, ()) = self.record_optional_change(doc, |engine, doc| {
            let changed = engine.replace_positioned_nested_caption(doc, page, address, source, replacement, direction)?;
            Ok(((), changed))
        })?;
        Ok(version)
    }

    pub(crate) fn inspect_nested_vertical_caption_creation(
        &self, doc: &EngineDocument<E>, page: u32, address: &NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<(), DocumentError> {
        self.engine.inspect_nested_vertical_caption_creation(&doc.document, page, address, direction)
    }

    pub(crate) fn create_nested_vertical_caption(
        &self, doc: &mut EngineDocument<E>, page: u32, address: &NestedCellAddress, direction: crate::NestedVerticalCaption, text: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let (version, ()) = self.record_optional_change(doc, |engine, doc| {
            engine.create_nested_vertical_caption(doc, page, address, direction, text)?;
            Ok(((), true))
        })?;
        Ok(version)
    }

    pub(crate) fn inspect_nested_vertical_caption_removal(
        &self, doc: &EngineDocument<E>, page: u32, address: &NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<String, DocumentError> {
        self.engine.inspect_nested_vertical_caption_removal(&doc.document, page, address, direction)
    }

    pub(crate) fn remove_nested_vertical_caption(
        &self, doc: &mut EngineDocument<E>, page: u32, address: &NestedCellAddress, direction: crate::NestedVerticalCaption, source: &str,
    ) -> Result<DocumentVersion, DocumentError> {
        let (version, ()) = self.record_optional_change(doc, |engine, doc| {
            engine.remove_nested_vertical_caption(doc, page, address, direction, source)?;
            Ok(((), true))
        })?;
        Ok(version)
    }

    pub(crate) fn find_nested_cell_text(
        &self, doc: &EngineDocument<E>, needle: &str,
    ) -> Result<NestedCellTextMatches, DocumentError> {
        if needle.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let version = doc.version();
        let matches = self.engine.nested_cell_sources(&doc.document).flat_map(|(address, text)| {
            crate::search::search_matches(text, needle).into_iter().map(move |bytes| NestedCellTextMatch {
                version, address: address.clone(), bytes,
            })
        });
        let mut matches: Vec<_> = matches.take(MAX_BODY_MATCHES + 1).collect();
        let has_more = matches.len() > MAX_BODY_MATCHES;
        matches.truncate(MAX_BODY_MATCHES);
        Ok(NestedCellTextMatches { version, matches, has_more })
    }

    pub(crate) fn delete_cell_word(
        &self, doc: &mut EngineDocument<E>, address: &NestedCellAddress,
        bytes: Option<Range<usize>>, join_next: bool,
    ) -> Result<Option<(DocumentVersion, usize)>, DocumentError> {
        let (version, byte) = self.record_optional_change(doc, |engine, doc| {
            let result = engine.delete_cell_word(doc, address, bytes, join_next)?;
            Ok((result, result.is_some()))
        })?;
        Ok(byte.map(|byte| (version, byte)))
    }

    pub(crate) fn type_nested_cell_text(
        &self, doc: &mut EngineDocument<E>, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.record_optional_change(doc, |engine, doc| engine.type_nested_cell_text(doc, address, bytes, replacement))
    }

    /// [`Self::type_nested_cell_text`] keeping a 각주/미주 mark at the start of `bytes`.
    pub(crate) fn type_nested_cell_text_after_marks(
        &self, doc: &mut EngineDocument<E>, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.record_optional_change(doc, |engine, doc| engine.type_nested_cell_text_after_marks(doc, address, bytes, replacement))
    }

    pub(crate) fn replace_nested_cell_match(
        &self, doc: &mut EngineDocument<E>, found: NestedCellTextMatch, needle: &str, replacement: &str,
    ) -> Result<CellReplacementReceipt, DocumentError> {
        if doc.version() != found.version {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.nested_cell_text(doc, &found.address)?;
        if needle.is_empty() || !current.get(found.bytes()).is_some_and(|found| crate::search::matches_search(found, needle)) {
            return Err(DocumentError::InvalidRange);
        }
        self.replace_nested_matches(doc, &[found], needle, replacement)
    }

    pub(crate) fn replace_all_nested_cell_text(
        &self, doc: &mut EngineDocument<E>, version: DocumentVersion, needle: &str, replacement: &str,
    ) -> Result<CellReplacementReceipt, DocumentError> {
        if doc.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let found = self.find_nested_cell_text(doc, needle)?;
        if found.has_more {
            return Err(DocumentError::TooManyMatches);
        }
        self.replace_nested_matches(doc, &found.matches, needle, replacement)
    }

    fn replace_nested_matches(
        &self, doc: &mut EngineDocument<E>, matches: &[NestedCellTextMatch], needle: &str, replacement: &str,
    ) -> Result<CellReplacementReceipt, DocumentError> {
        if matches.is_empty() || needle == replacement {
            return Ok(CellReplacementReceipt { version: doc.version(), replaced: 0 });
        }
        let (version, replaced) = self.record_optional_change(doc, |engine, doc| {
            let count = engine.replace_nested_cell_matches(doc, matches, replacement)?;
            Ok((count, count != 0))
        })?;
        Ok(CellReplacementReceipt { version, replaced })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open;

    #[test]
    fn nested_cell_public_api_validates_revision_literal_and_location() {
        let mut editor = open();
        let bytes = include_bytes!("../../../tests/fixtures/nested-cell-search.hwpx");
        let version = editor.open_document(bytes).unwrap();
        let listed = editor.find_nested_cell_text(version, "한").unwrap();
        assert_eq!(listed.version, version);
        assert!(!listed.has_more);
        assert_eq!(listed.matches.iter().map(NestedCellTextMatch::bytes).collect::<Vec<_>>(), [0..3, 7..10, 0..3]);
        let first = listed.matches[0].clone();
        let left = first.address().clone();
        let right = listed.matches[2].address().clone();
        assert_eq!(first.version(), version);
        assert_ne!(left, right);
        assert_eq!(editor.nested_cell_text(version, &left), Ok("한📝한"));
        let mut invalid = first.clone();
        invalid.bytes = 4..7;
        assert_eq!(editor.replace_nested_cell_match(invalid, "한", "가"), Err(DocumentError::InvalidRange));
        assert_eq!(editor.replace_nested_cell_match(first.clone(), "가", "나"), Err(DocumentError::InvalidRange));
        let single = editor.replace_nested_cell_match(first.clone(), "한", "가").unwrap();
        assert_eq!(single.replaced, 1);
        assert_eq!(editor.nested_cell_text(single.version, &left), Ok("가📝한"));
        assert_eq!(editor.nested_cell_text(single.version, &right), Ok("한📝"));
        assert_eq!(editor.replace_nested_cell_match(first, "한", "나"), Err(DocumentError::StaleVersion));
        let all = editor.replace_all_nested_cell_text(single.version, "한", "나라").unwrap();
        assert_eq!((all.version.revision, all.replaced), (single.version.revision + 1, 2));
        assert_eq!(editor.nested_cell_text(all.version, &left), Ok("가📝나라"));
        assert_eq!(editor.nested_cell_text(all.version, &right), Ok("나라📝"));
        let undone = editor.undo(all.version).unwrap();
        assert_eq!(editor.nested_cell_text(undone, &left), Ok("가📝한"));
        assert_eq!(editor.nested_cell_text(undone, &right), Ok("한📝"));
    }

    /// G109: nested-cell find lists literal matches in source order, a single replacement and a
    /// replace-all are each one undoable and redoable edit, stale revisions and other literals
    /// are refused without a change, protected cells are not searched, and the result reopens
    /// from the same format.
    #[test]
    fn g109_nested_cell_find_replace_undo_redo_and_reopen_in_both_formats() {
        use crate::DocumentFormat;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = open();
            let seed = editor.open_document(include_bytes!("../../../tests/fixtures/nested-cell-search.hwpx")).unwrap();
            let source = editor.encode_document(seed, format).unwrap();
            let version = editor.open_document(&source).unwrap();
            let listed = editor.find_nested_cell_text(version, "한").unwrap();
            assert_eq!(listed.matches.iter().map(NestedCellTextMatch::bytes).collect::<Vec<_>>(), [0..3, 7..10, 0..3],
                "{format:?}: matches in source order, nested depth two first");
            assert!(editor.find_nested_cell_text(version, "보호").unwrap().matches.is_empty(),
                "{format:?}: protected cells are not searched");
            assert!(matches!(editor.find_nested_cell_text(version, ""), Err(DocumentError::InvalidRange)), "{format:?}");
            let left = listed.matches[0].address().clone();
            let right = listed.matches[2].address().clone();

            // A literal that is not at the match and a stale revision change nothing.
            assert_eq!(editor.replace_nested_cell_match(listed.matches[0].clone(), "가", "나"), Err(DocumentError::InvalidRange));
            let single = editor.replace_nested_cell_match(listed.matches[0].clone(), "한", "가").unwrap();
            assert_eq!((single.replaced, single.version.revision), (1, version.revision + 1), "{format:?}");
            assert_eq!(editor.replace_all_nested_cell_text(version, "한", "나"), Err(DocumentError::StaleVersion), "{format:?}");
            let all = editor.replace_all_nested_cell_text(single.version, "한", "나").unwrap();
            assert_eq!((all.replaced, all.version.revision), (2, single.version.revision + 1), "{format:?}: one edit");
            assert_eq!(editor.nested_cell_text(all.version, &left), Ok("가📝나"), "{format:?}");
            assert_eq!(editor.nested_cell_text(all.version, &right), Ok("나📝"), "{format:?}");

            let undone = editor.undo(all.version).unwrap();
            assert_eq!(editor.nested_cell_text(undone, &left), Ok("가📝한"), "{format:?}: one undo per replace-all");
            assert_eq!(editor.nested_cell_text(undone, &right), Ok("한📝"), "{format:?}");
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.nested_cell_text(redone, &left), Ok("가📝나"), "{format:?}");
            assert_eq!(editor.nested_cell_text(redone, &right), Ok("나📝"), "{format:?}");

            // The same format reopens with the replacements and the same nested matches.
            let saved = editor.encode_document(redone, format).unwrap();
            let reopened = editor.open_document(&saved).unwrap();
            assert_eq!(editor.nested_cell_text(reopened, &left), Ok("가📝나"), "{format:?}");
            assert_eq!(editor.nested_cell_text(reopened, &right), Ok("나📝"), "{format:?}");
            assert!(editor.find_nested_cell_text(reopened, "한").unwrap().matches.iter()
                .all(|found| found.address() != &left && found.address() != &right), "{format:?}");
        }
    }
}
