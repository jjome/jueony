//! 제목 차례 표시 (Ctrl+K,T) and 차례 숨기기 (Ctrl+K,S). Hangul 2024 puts a hidden mark at the
//! start of the caret's paragraph: HWP inline control 0x08 and HWPX `<hp:titleMark>`, whose
//! `ignore` attribute is 1 for 제목 차례 표시 and 0 for 차례 숨기기 (read from files Hangul saved
//! after its MarkTitle and HideTitle actions). The engine keeps these marks as `title_marks`, with
//! `ignore` true for 제목 차례 표시.
//!
//! As in Hangul, each kind goes in once per paragraph, a new mark goes before the marks already
//! there, and the paragraph's text does not change.
use ::rhwp::model::paragraph::TitleMark;

use super::{EngineDocument, body_paragraph};
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, TextPosition};

/// The marks a body paragraph carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContentsMarks {
    /// 제목 차례 표시: 차례 코드로 모으기 lists the paragraph.
    pub title: bool,
    /// 차례 숨기기: 차례 만들기 leaves the paragraph out.
    pub hidden: bool,
}

/// Each mark takes one eight-unit control slot in the paragraph's HWP text.
const MARK_UNITS: u32 = 8;

fn marks_of(marks: &[TitleMark]) -> ContentsMarks {
    ContentsMarks { title: marks.iter().any(|mark| mark.ignore), hidden: marks.iter().any(|mark| !mark.ignore) }
}

impl EngineDocument {
    /// Every body paragraph that carries a mark, in document order.
    pub(crate) fn body_contents_marks(&self) -> Vec<(BodyParagraph, ContentsMarks)> {
        let mut found = Vec::new();
        for (section, body) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in body.paragraphs.iter().enumerate() {
                if !owner.title_marks.is_empty() {
                    found.push((BodyParagraph { section, paragraph }, marks_of(&owner.title_marks)));
                }
            }
        }
        found
    }

    /// The marks of body paragraph `at`.
    #[cfg(test)]
    pub(crate) fn contents_marks(&self, at: BodyParagraph) -> Result<ContentsMarks, EditDocumentError> {
        body_paragraph(&self.core, at).map(|owner| marks_of(&owner.title_marks)).ok_or(EditDocumentError::ParagraphNotFound)
    }

    /// 제목 차례 표시 (`hide` false) or 차례 숨기기 (true) for body paragraph `at`. Returns false
    /// when the paragraph already has that mark. The marks must survive HWP and HWPX saves with
    /// the text unchanged, or nothing changes.
    pub(crate) fn mark_contents(&mut self, at: BodyParagraph, hide: bool) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        let title = !hide;
        let owner = body_paragraph(&self.core, at).ok_or(ParagraphNotFound)?;
        if owner.title_marks.iter().any(|mark| mark.ignore == title) {
            return Ok(false);
        }
        // The mark's slot comes right before the first character, after the slots of the objects,
        // notes and fields that open the paragraph.
        if owner.char_offsets.len() != owner.text.chars().count() {
            return Err(UnsupportedContent);
        }
        let slot = owner.char_offsets.first().copied().unwrap_or_else(|| owner.char_count.saturating_sub(1));
        let text = owner.text.clone();
        let mut expected = owner.title_marks.iter().map(|mark| (mark.char_idx, mark.ignore)).collect::<Vec<_>>();
        expected.insert(0, (0, title));

        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<(), EditDocumentError> {
            let mut staged = self.core.document().clone();
            let body = staged.sections.get_mut(at.section).ok_or(ParagraphNotFound)?;
            let paragraph = body.paragraphs.get_mut(at.paragraph).ok_or(ParagraphNotFound)?;
            paragraph.title_marks.insert(0, TitleMark { char_idx: 0, ignore: title });
            for offset in &mut paragraph.char_offsets {
                *offset = offset.checked_add(MARK_UNITS).ok_or(UnsupportedContent)?;
            }
            for line in paragraph.line_segs.iter_mut().filter(|line| line.text_start > slot) {
                line.text_start = line.text_start.checked_add(MARK_UNITS).ok_or(UnsupportedContent)?;
            }
            // Character shapes, highlights and tags stay on the text they were put on.
            for run in paragraph.char_shapes.iter_mut().filter(|run| run.start_pos > slot) {
                run.start_pos = run.start_pos.checked_add(MARK_UNITS).ok_or(UnsupportedContent)?;
            }
            for tag in &mut paragraph.range_tags {
                tag.start = if tag.start > slot { tag.start + MARK_UNITS } else { tag.start };
                tag.end = if tag.end > slot { tag.end + MARK_UNITS } else { tag.end };
            }
            for mark in &mut paragraph.markpen_marks {
                mark.utf16_pos = mark.utf16_pos.map(|at| if at > slot { at + MARK_UNITS } else { at });
            }
            paragraph.char_count = paragraph.char_count.checked_add(MARK_UNITS).ok_or(UnsupportedContent)?;
            paragraph.has_para_text = true;
            body.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let owner = body_paragraph(&candidate.core, at).ok_or(EditFailed)?;
                let marks = owner.title_marks.iter().map(|mark| (mark.char_idx, mark.ignore)).collect::<Vec<_>>();
                (owner.text == text && marks == expected)
                    .then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in self.saved_formats() {
                check(&EngineDocument::open(&self.encode(*format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| true)
    }

    /// The formats an edit is checked in: the opened file's own, both for a new document. The
    /// other format may have no place for objects the document already holds.
    pub(super) fn saved_formats(&self) -> &'static [DocumentFormat] {
        match self.opened_format {
            Some(DocumentFormat::Hwp) => &[DocumentFormat::Hwp],
            Some(DocumentFormat::Hwpx) => &[DocumentFormat::Hwpx],
            _ => &[DocumentFormat::Hwp, DocumentFormat::Hwpx],
        }
    }

    /// The mark right after the caret `at` inside its paragraph's text. At the paragraph start
    /// the caret sits after the marks, as in Hangul, so none is found there.
    pub(crate) fn contents_mark_at(&self, at: TextPosition) -> Option<bool> {
        let owner = body_paragraph(&self.core, at.paragraph)?;
        let scalar = owner.text.get(..at.byte)?.chars().count();
        if scalar == 0 || scalar >= owner.char_offsets.len() {
            return None;
        }
        owner.title_marks.iter().find(|mark| mark.char_idx == scalar).map(|mark| mark.ignore)
    }

    /// Hangul 2024 (12-14, a private COM instance): Delete right before a 제목 차례 표시 that a
    /// join left inside a paragraph asks "[제목 차례] 를 지울까요?" (지움/취소); 지움 takes the mark
    /// away and leaves the text. The mark must be gone after HWP and HWPX saves with the text
    /// unchanged, or nothing changes. Returns false when no mark sits right after the caret.
    pub(crate) fn remove_contents_mark(&mut self, at: TextPosition) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        let target = at.paragraph;
        let Some(title) = self.contents_mark_at(at) else { return Ok(false) };
        let owner = body_paragraph(&self.core, target).ok_or(ParagraphNotFound)?;
        let scalar = owner.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let index = owner.title_marks.iter().position(|mark| mark.char_idx == scalar && mark.ignore == title).ok_or(EditFailed)?;
        let text = owner.text.clone();
        let mut expected = owner.title_marks.iter().map(|mark| (mark.char_idx, mark.ignore)).collect::<Vec<_>>();
        expected.remove(index);
        // The mark's hidden slot is the eight units right before character `scalar`.
        let slot = owner.char_offsets.get(scalar).copied().ok_or(EditFailed)?.checked_sub(MARK_UNITS).ok_or(UnsupportedContent)?;

        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<(), EditDocumentError> {
            let mut staged = self.core.document().clone();
            let body = staged.sections.get_mut(target.section).ok_or(ParagraphNotFound)?;
            let paragraph = body.paragraphs.get_mut(target.paragraph).ok_or(ParagraphNotFound)?;
            paragraph.title_marks.remove(index);
            for offset in paragraph.char_offsets.iter_mut().skip(scalar) {
                *offset = offset.checked_sub(MARK_UNITS).ok_or(UnsupportedContent)?;
            }
            for line in paragraph.line_segs.iter_mut().filter(|line| line.text_start > slot) {
                line.text_start = line.text_start.checked_sub(MARK_UNITS).ok_or(UnsupportedContent)?;
            }
            for run in paragraph.char_shapes.iter_mut().filter(|run| run.start_pos > slot) {
                run.start_pos = run.start_pos.checked_sub(MARK_UNITS).ok_or(UnsupportedContent)?;
            }
            for tag in &mut paragraph.range_tags {
                tag.start = if tag.start > slot { tag.start - MARK_UNITS } else { tag.start };
                tag.end = if tag.end > slot { tag.end - MARK_UNITS } else { tag.end };
            }
            for mark in &mut paragraph.markpen_marks {
                mark.utf16_pos = mark.utf16_pos.map(|at| if at > slot { at - MARK_UNITS } else { at });
            }
            paragraph.char_count = paragraph.char_count.checked_sub(MARK_UNITS).ok_or(UnsupportedContent)?;
            body.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let owner = body_paragraph(&candidate.core, target).ok_or(EditFailed)?;
                let marks = owner.title_marks.iter().map(|mark| (mark.char_idx, mark.ignore)).collect::<Vec<_>>();
                (owner.text == text && marks == expected).then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in self.saved_formats() {
                check(&EngineDocument::open(&self.encode(*format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewDocument, TextPosition, new_document};

    fn document_with(lines: &[&str]) -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                let end = document.paragraph_text(first(index - 1)).unwrap().len();
                let at = TextPosition { paragraph: first(index - 1), byte: end };
                document.apply(crate::DocumentEdit::SplitParagraph { at }).unwrap();
            }
            if !line.is_empty() {
                let range = crate::TextRange { paragraph: first(index), bytes: 0..0 };
                document.apply(crate::DocumentEdit::ReplaceText { range, replacement: line }).unwrap();
            }
        }
        document
    }

    fn first(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    #[test]
    fn marks_go_in_once_each_and_survive_both_formats() {
        let mut document = document_with(&["가. 제목", "본문 문단"]);
        assert_eq!(document.inner.mark_contents(first(1), false), Ok(true));
        assert_eq!(document.inner.mark_contents(first(1), false), Ok(false), "a second 제목 차례 표시 changes nothing");
        assert_eq!(document.inner.mark_contents(first(0), true), Ok(true));
        assert_eq!(document.inner.mark_contents(first(1), true), Ok(true));
        let both = ContentsMarks { title: true, hidden: true };
        assert_eq!(document.inner.contents_marks(first(1)), Ok(both));
        assert_eq!(
            document.inner.body_contents_marks(),
            vec![(first(0), ContentsMarks { title: false, hidden: true }), (first(1), both)],
        );
        // As in Hangul, the later mark goes first.
        let marks = |document: &crate::Document| -> Vec<bool> {
            body_paragraph(&document.inner.core, first(1)).unwrap().title_marks.iter().map(|mark| mark.ignore).collect()
        };
        assert_eq!(marks(&document), vec![false, true]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.body_contents_marks(), document.inner.body_contents_marks(), "{format:?}");
            assert_eq!(marks(&reopened), vec![false, true], "{format:?}");
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "가. 제목");
            assert_eq!(reopened.paragraph_text(first(1)).unwrap(), "본문 문단");
        }
    }

    #[test]
    fn an_empty_paragraph_takes_a_mark_and_text_typed_after_it_keeps_it() {
        let mut document = document_with(&["", "끝"]);
        assert_eq!(document.inner.mark_contents(first(0), false), Ok(true));
        let replace = |range, replacement| crate::DocumentEdit::ReplaceText { range, replacement };
        document.apply(replace(crate::TextRange { paragraph: first(0), bytes: 0..0 }, "제목")).unwrap();
        document.apply(replace(crate::TextRange { paragraph: first(0), bytes: "제목".len().."제목".len() }, " 하나")).unwrap();
        document.apply(replace(crate::TextRange { paragraph: first(0), bytes: "제목".len().."제목 하나".len() }, "")).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "제목");
        assert!(document.caret_rect(TextPosition { paragraph: first(0), byte: "제".len() }).is_ok(), "the caret shows in a marked line");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.contents_marks(first(0)), Ok(ContentsMarks { title: true, hidden: false }), "{format:?}");
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "제목", "{format:?}");
        }
    }

    #[test]
    fn enter_in_a_marked_line_keeps_the_mark_on_the_upper_line() {
        let mut document = document_with(&["제목 문단"]);
        assert_eq!(document.inner.mark_contents(first(0), false), Ok(true));
        let unmarked = document_with(&["제목 문단"]);
        let place = TextPosition { paragraph: first(0), byte: "제목".len() };
        assert_eq!(document.caret_rect(place).ok(), unmarked.caret_rect(place).ok(), "the mark takes no room");
        document.apply(crate::DocumentEdit::SplitParagraph { at: place }).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "제목");
        assert_eq!(document.paragraph_text(first(1)).unwrap(), " 문단");
        assert_eq!(document.inner.body_contents_marks(), vec![(first(0), ContentsMarks { title: true, hidden: false })]);
        document.apply(crate::DocumentEdit::JoinParagraphs { first: first(0) }).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "제목 문단");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.body_contents_marks(), vec![(first(0), ContentsMarks { title: true, hidden: false })], "{format:?}");
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "제목 문단", "{format:?}");
        }
    }

    /// Each mark of body paragraph `at` as (character index, 제목 차례 표시).
    fn placed(document: &crate::Document, at: usize) -> Vec<(usize, bool)> {
        body_paragraph(&document.inner.core, first(at)).unwrap().title_marks.iter().map(|mark| (mark.char_idx, mark.ignore)).collect()
    }

    fn replace(document: &mut crate::Document, at: usize, bytes: std::ops::Range<usize>, text: &str) {
        let range = crate::TextRange { paragraph: first(at), bytes };
        document.apply(crate::DocumentEdit::ReplaceText { range, replacement: text }).unwrap();
    }

    fn reopened_in_both_formats(document: &crate::Document) -> Vec<crate::Document> {
        [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter()
            .map(|format| crate::open_document(&document.encode(format).unwrap()).unwrap())
            .collect()
    }

    #[test]
    fn a_joined_mark_stays_in_the_middle_and_the_paragraph_stays_editable() {
        // Hangul 2024 keeps the mark of the joined paragraph where that paragraph began, and the
        // caret at the join sits before it: typing and BackSpace there act before the mark.
        let mut document = document_with(&["Q1 left", "Q2 right"]);
        assert_eq!(document.inner.mark_contents(first(1), false), Ok(true));
        document.apply(crate::DocumentEdit::JoinParagraphs { first: first(0) }).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "Q1 leftQ2 right");
        assert_eq!(placed(&document, 0), vec![(7, true)]);
        let join = TextPosition { paragraph: first(0), byte: "Q1 left".len() };
        assert!(document.caret_rect(join).is_ok(), "the caret shows in the joined line");

        replace(&mut document, 0, join.byte..join.byte, "X");
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "Q1 leftXQ2 right");
        assert_eq!(placed(&document, 0), vec![(8, true)], "text typed at the join goes before the mark");
        replace(&mut document, 0, 6..7, "");
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "Q1 lefXQ2 right");
        assert_eq!(placed(&document, 0), vec![(7, true)]);
        replace(&mut document, 0, 0..0, "앞 ");
        replace(&mut document, 0, "앞 Q1 lefXQ2 right".len().."앞 Q1 lefXQ2 right".len(), " 끝");
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "앞 Q1 lefXQ2 right 끝");
        assert_eq!(placed(&document, 0), vec![(9, true)]);
        // Deleting the text after the mark leaves it in place.
        replace(&mut document, 0, "앞 Q1 lefX".len().."앞 Q1 lefXQ2".len(), "");
        assert_eq!(placed(&document, 0), vec![(9, true)]);
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "앞 Q1 lefX right 끝");

        // A second 제목 차례 표시 adds nothing; 차례 숨기기 goes to the start, as in Hangul.
        assert_eq!(document.inner.mark_contents(first(0), false), Ok(false));
        assert_eq!(document.inner.mark_contents(first(0), true), Ok(true));
        assert_eq!(placed(&document, 0), vec![(0, false), (9, true)]);
        for reopened in reopened_in_both_formats(&document) {
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "앞 Q1 lefX right 끝");
            assert_eq!(placed(&reopened, 0), vec![(0, false), (9, true)]);
        }
    }

    #[test]
    fn enter_at_a_joined_mark_takes_it_to_the_lower_paragraph() {
        let mut document = document_with(&["R1 left", "R2 right"]);
        assert_eq!(document.inner.mark_contents(first(1), false), Ok(true));
        document.apply(crate::DocumentEdit::JoinParagraphs { first: first(0) }).unwrap();
        let at = TextPosition { paragraph: first(0), byte: "R1 left".len() };
        document.apply(crate::DocumentEdit::SplitParagraph { at }).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "R1 left");
        assert_eq!(document.paragraph_text(first(1)).unwrap(), "R2 right");
        assert_eq!(document.inner.body_contents_marks(), vec![(first(1), ContentsMarks { title: true, hidden: false })]);
        assert_eq!(placed(&document, 1), vec![(0, true)]);
        for reopened in reopened_in_both_formats(&document) {
            assert_eq!(reopened.inner.body_contents_marks(), document.inner.body_contents_marks());
            assert_eq!(reopened.paragraph_text(first(1)).unwrap(), "R2 right");
        }
    }

    #[test]
    fn enter_at_the_start_of_a_marked_paragraph_leaves_the_mark_above() {
        // Hangul: the caret at the start is after the mark, so Enter moves only the text down.
        let mut document = document_with(&["P0 text"]);
        assert_eq!(document.inner.mark_contents(first(0), false), Ok(true));
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first(0), byte: 0 } }).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "");
        assert_eq!(document.paragraph_text(first(1)).unwrap(), "P0 text");
        assert_eq!(document.inner.body_contents_marks(), vec![(first(0), ContentsMarks { title: true, hidden: false })]);
        for reopened in reopened_in_both_formats(&document) {
            assert_eq!(reopened.inner.body_contents_marks(), document.inner.body_contents_marks());
            assert_eq!(reopened.paragraph_text(first(1)).unwrap(), "P0 text");
        }
        document.apply(crate::DocumentEdit::JoinParagraphs { first: first(0) }).unwrap();
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "P0 text");
        assert_eq!(placed(&document, 0), vec![(0, true)]);
        for reopened in reopened_in_both_formats(&document) {
            assert_eq!(placed(&reopened, 0), vec![(0, true)]);
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "P0 text");
        }
    }

    #[test]
    fn delete_before_a_joined_mark_takes_only_the_mark_away() {
        // Hangul 2024: Delete right before the mark a join left asks "[제목 차례] 를 지울까요?"
        // and 지움 removes the mark while the text stays.
        let mut document = document_with(&["Q1 left", "Q2 right"]);
        assert_eq!(document.inner.mark_contents(first(1), false), Ok(true));
        document.apply(crate::DocumentEdit::JoinParagraphs { first: first(0) }).unwrap();
        let join = TextPosition { paragraph: first(0), byte: "Q1 left".len() };
        assert_eq!(document.inner.contents_mark_at(join), Some(true));
        assert_eq!(document.inner.contents_mark_at(TextPosition { byte: 0, ..join }), None);
        assert_eq!(document.inner.contents_mark_at(TextPosition { byte: 2, ..join }), None);
        assert_eq!(document.inner.remove_contents_mark(TextPosition { byte: 2, ..join }), Ok(false));
        assert_eq!(document.inner.remove_contents_mark(join), Ok(true));
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "Q1 leftQ2 right");
        assert!(document.inner.body_contents_marks().is_empty());
        assert!(document.caret_rect(join).is_ok());
        // The paragraph is still typable where the mark was.
        replace(&mut document, 0, join.byte..join.byte, "X");
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "Q1 leftXQ2 right");
        for reopened in reopened_in_both_formats(&document) {
            assert!(reopened.inner.body_contents_marks().is_empty());
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "Q1 leftXQ2 right");
        }
    }

    #[test]
    fn delete_before_a_joined_hide_mark_takes_only_the_mark_away() {
        // Hangul 2024 (12-15): the same for 차례 숨기기. Delete right before the mark a join left
        // asks "[차례 숨김] 을 지울까요?"; 취소 keeps it (`titleMark ignore="0"` still saved) and
        // 지움 removes the mark while the text stays.
        let mut document = document_with(&["Q1 left", "Q2 right"]);
        assert_eq!(document.inner.mark_contents(first(1), true), Ok(true));
        document.apply(crate::DocumentEdit::JoinParagraphs { first: first(0) }).unwrap();
        let join = TextPosition { paragraph: first(0), byte: "Q1 left".len() };
        assert_eq!(document.inner.contents_mark_at(join), Some(false));
        assert_eq!(document.inner.remove_contents_mark(join), Ok(true));
        assert_eq!(document.paragraph_text(first(0)).unwrap(), "Q1 leftQ2 right");
        assert!(document.inner.body_contents_marks().is_empty());
        for reopened in reopened_in_both_formats(&document) {
            assert!(reopened.inner.body_contents_marks().is_empty());
            assert_eq!(reopened.paragraph_text(first(0)).unwrap(), "Q1 leftQ2 right");
        }
    }

    #[test]
    fn a_missing_paragraph_is_refused() {
        let mut document = document_with(&["하나"]);
        assert_eq!(document.inner.mark_contents(first(5), false), Err(EditDocumentError::ParagraphNotFound));
        assert!(document.inner.body_contents_marks().is_empty());
    }
}
