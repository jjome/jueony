use super::*;

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn text_cut_bold_runs(
        &self, document: &EngineDocument<E>, location: crate::DocumentSourceLocation, bytes: Range<usize>,
    ) -> Result<Vec<Range<usize>>, DocumentError> {
        self.engine.text_cut_bold_runs(&document.document, location, bytes)
    }

    pub(crate) fn paste_inline_body(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, range: TextRange,
        runs: &[(&str, bool)],
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if !range.is_valid_in(self.paragraph(document, range.paragraph)?) {
            return Err(DocumentError::InvalidRange);
        }
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            engine.paste_inline_body(document, range, runs)
        })?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn body_span_fragments(
        &self, document: &EngineDocument<E>, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        self.engine.body_span_fragments(&document.document, page, start, end)
    }

    pub(crate) fn paste_body(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion,
        anchor: TextPosition, caret: TextPosition, clipboard: &str,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        if anchor.paragraph.section != caret.paragraph.section || (anchor == caret && clipboard.is_empty()) {
            return Err(DocumentError::InvalidRange);
        }
        for at in [anchor, caret] {
            if !self.paragraph(document, at.paragraph)?.is_char_boundary(at.byte) {
                return Err(DocumentError::InvalidRange);
            }
        }
        let (start, end) = if (anchor.paragraph.index, anchor.byte) <= (caret.paragraph.index, caret.byte) {
            (anchor, caret)
        } else {
            (caret, anchor)
        };
        if start.paragraph == end.paragraph && !clipboard.chars().any(char::is_control) {
            let range = TextRange { paragraph: start.paragraph, bytes: start.byte..end.byte };
            if self.paragraph(document, range.paragraph)?[range.bytes.clone()] != *clipboard {
                let version = self.replace(document, ReplaceText { version, range, replacement: clipboard })?;
                return Ok(EditReceipt { version, caret: TextPosition { byte: start.byte + clipboard.len(), ..start } });
            }
        }
        let normalized = clipboard.replace("\r\n", "\n").replace('\r', "\n");
        let paragraphs: Vec<_> = normalized.split('\n').collect();
        let before = document.version();
        let removed_breaks_first = start.paragraph != end.paragraph
            && self.paragraph(document, start.paragraph)?.len() == start.byte;
        let (version, caret) = self.record_optional_change(document, |engine, document| {
            engine.paste_body(document, start, end, &paragraphs)
        })?;
        let at = |position: TextPosition| crate::StoryPosition {
            paragraph: crate::DocumentSourceLocation::Body(position.paragraph), byte: position.byte,
        };
        document.describe_edit(before, vec![crate::TextChange {
            start: at(start), removed_end: at(end), inserted_end: at(caret), removed_breaks_first,
            inserted_breaks_first: paragraphs.len() > 1 && paragraphs[0].is_empty(),
        }]);
        Ok(EditReceipt { version, caret })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open;

    fn at(index: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: Paragraph { section: 0, index }, byte }
    }

    #[test]
    fn body_paste_single_paragraph_preserves_reverse_range_and_one_undo() {
        for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let source = editor.paste_body(blank, at(0, 0), at(0, 0), "앞🙂뒤").unwrap().version;
            let bytes = editor.encode_document(source, format).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let anchor = at(0, "앞🙂".len());
            let caret = at(0, "앞".len());
            assert_eq!(editor.paste_body(version, anchor, caret, "\u{7}"), Err(DocumentError::Unsupported));
            assert_eq!(editor.paste_body(version, anchor, caret, "🙂").unwrap().version, version);
            let edited = editor.paste_body(version, anchor, caret, "한A").unwrap();
            assert_eq!(edited.version.revision, version.revision + 1);
            assert_eq!(edited.caret, at(0, "앞한A".len()));
            assert_eq!(editor.paragraph(edited.version, caret.paragraph).unwrap(), "앞한A뒤");
            let undone = editor.undo(edited.version).unwrap();
            assert_eq!(editor.paragraph(undone, caret.paragraph).unwrap(), "앞🙂뒤");
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.paragraph(redone, caret.paragraph).unwrap(), "앞한A뒤");
        }
    }

    #[test]
    fn body_span_plain_text_matches_painted_fragments_in_both_formats() {
        use crate::DocumentFormat;

        let start = at(0, "앞".len());
        let end = at(2, "끝".len());
        let scratch = tempfile::tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let original = editor.paste_body(blank, at(0, 0), at(0, 0), "앞한A🙂\n\n끝뒤다음구역").unwrap().version;
            let single = editor.encode_document(original, format).unwrap();
            let added = editor.insert_section_break(original, at(2, "끝뒤".len())).unwrap();
            let multi = editor.encode_document(added.version, format).unwrap();
            for (case, bytes) in [("single", single), ("multi", multi)] {
                let path = scratch.path().join(format!("body-span-{case}.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                let reopened = editor.open_file(path.clone()).unwrap();
                assert_eq!(editor.body_span_plain_text(reopened, start, end).unwrap(), "한A🙂\r\n\r\n끝", "{case} {ext}");
                let fragments = editor.body_span_fragments(reopened, 0, start, end).unwrap();
                // The emoji contributes two UTF-16 units to the painted selection.
                assert_eq!(fragments.iter().map(|part| part.utf16.end - part.utf16.start).sum::<u32>(), 5, "{case} {ext}");
                let inside_character = at(0, "앞한A".len() + 1);
                assert_eq!(editor.body_span_plain_text(reopened, inside_character, end), Err(DocumentError::InvalidRange));
                assert_eq!(editor.body_span_fragments(reopened, 0, inside_character, end), Err(DocumentError::InvalidRange));
                assert_eq!(editor.body_span_plain_text(reopened, start, added.caret), Err(DocumentError::InvalidRange));
                assert_eq!(editor.body_span_fragments(reopened, 0, start, added.caret), Err(DocumentError::InvalidRange));
                assert_eq!(std::fs::read(path).unwrap(), bytes, "{case} {ext}");
            }
        }
    }

    #[test]
    fn body_paste_replaces_a_reverse_selection_and_round_trips_history() {
        let mut editor = open();
        let empty = editor.create_document().unwrap();
        let original = editor.paste_body(empty, at(0, 0), at(0, 0), "앞📝\n중간\n끝뒤").unwrap().version;
        assert_eq!(editor.paste_body(empty, at(2, 3), at(0, 3), "한"), Err(DocumentError::StaleVersion));
        assert_eq!(editor.paste_body(original, at(2, 3), at(0, 4), "한"), Err(DocumentError::InvalidRange));
        let changed = editor.paste_body(original, at(2, 3), at(0, 3), "한\r\n📝\r").unwrap();
        assert_eq!(changed.caret, at(2, 0));
        assert_eq!(changed.version.revision, original.revision + 1);
        let texts = |editor: &crate::Jueony, version| {
            [0, 1, 2].map(|index| editor.paragraph(version, at(index, 0).paragraph).unwrap().to_owned())
        };
        assert_eq!(texts(&editor, changed.version), ["앞한", "📝", "뒤"]);
        let undone = editor.undo(changed.version).unwrap();
        assert_eq!(texts(&editor, undone), ["앞📝", "중간", "끝뒤"]);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(texts(&editor, redone), ["앞한", "📝", "뒤"]);

        let trailing = editor.paste_body(redone, at(2, 3), at(2, 3), "\n").unwrap();
        assert_eq!(trailing.caret, at(3, 0));
        assert_eq!(editor.paragraph(trailing.version, at(3, 0).paragraph).unwrap(), "");
    }
}
