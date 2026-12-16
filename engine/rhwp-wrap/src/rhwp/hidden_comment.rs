//! 숨은 설명 고치기: the comment's own paragraphs, edited as lines of text.
//!
//! Hangul 2024 opens the comment's editing screen with the caret before its first letter and
//! every keystroke there changes the comment's own paragraphs. Jueony has no such screen: its
//! text window shows a line for each paragraph, and what comes back is written into the same
//! paragraphs as the keystrokes would have been. A line that did not change keeps its paragraph
//! untouched; a changed line keeps its 문단 모양 and loses only the letters that differ, so the
//! 글자 모양 of the rest stays; a line break typed inside a paragraph divides it and one taken
//! away joins two, as Enter and Backspace do. Tables and other objects in the comment are not
//! shown, and no change of the text takes them away: when their paragraph's line goes they move
//! to the paragraph before it.

use ::rhwp::model::paragraph::{CharShapeRef, LineSeg, Paragraph};

use crate::EditDocumentError;

/// A 강제 줄 나눔 inside a paragraph as the text window shows it (a line there is a paragraph).
const LINE_BREAK: char = '↵';
/// Pairs of lines or letters the alignment may weigh; longer ones are compared from their two
/// ends only.
const MAX_ALIGNED: usize = 1_000_000;

fn shown(paragraph: &Paragraph) -> Vec<char> {
    paragraph.text.chars().map(|ch| if ch == '\n' { LINE_BREAK } else { ch }).collect()
}

/// What the text window shows: a line for each paragraph.
pub(super) fn comment_text(paragraphs: &[Paragraph]) -> String {
    paragraphs.iter().map(|paragraph| shown(paragraph).into_iter().collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// The tables, objects and other controls the comment's paragraphs hold; the text window does
/// not show them.
pub(super) fn comment_objects(paragraphs: &[Paragraph]) -> usize {
    paragraphs.iter().map(|paragraph| paragraph.controls.len()).sum()
}

/// Letters the window may put in: no control code but a tab. Its ↵ is a 강제 줄 나눔, as it
/// shows one.
fn typed(text: &[char]) -> Result<String, EditDocumentError> {
    if text.iter().any(|ch| ch.is_control() && *ch != '\t') {
        return Err(EditDocumentError::InvalidRange);
    }
    Ok(text.iter().map(|ch| if *ch == LINE_BREAK { '\n' } else { *ch }).collect())
}

/// `other` joined to the end of `paragraph`, with the objects it holds. Where the two meet the
/// 글자 모양 is the joined text's own.
fn join(paragraph: &mut Paragraph, other: &Paragraph) {
    paragraph.merge_from(other);
    let mut shapes: Vec<CharShapeRef> = Vec::with_capacity(paragraph.char_shapes.len());
    for shape in paragraph.char_shapes.drain(..) {
        if shapes.last().is_some_and(|last| last.start_pos == shape.start_pos) {
            shapes.pop();
        }
        shapes.push(shape);
    }
    paragraph.char_shapes = shapes;
    paragraph.invalidate_layout_inputs();
}

fn remove_letters(paragraph: &mut Paragraph, at: usize, count: usize) -> Result<(), EditDocumentError> {
    if paragraph.delete_text_at(at, count) != count {
        return Err(EditDocumentError::UnsupportedContent);
    }
    paragraph.invalidate_layout_inputs();
    Ok(())
}

fn put_letters(paragraph: &mut Paragraph, at: usize, text: &str) {
    if !text.is_empty() {
        paragraph.insert_text_at(at, text);
        paragraph.invalidate_layout_inputs();
    }
}

/// The items of `old` and `new` that stay as they are, as (old, new) pairs in order: the longest
/// such run of pairs, so that what is added or removed moves nothing else. Two that are too long
/// to weigh keep only what they share at their ends.
fn kept<T: PartialEq>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let mut kept: Vec<(usize, usize)> = (0..head).map(|index| (index, index)).collect();
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    if !a.is_empty() && !b.is_empty() && a.len() * b.len() <= MAX_ALIGNED {
        // lengths[i][j]: the most pairs a[i..] and b[j..] can keep.
        let mut lengths = vec![vec![0u32; b.len() + 1]; a.len() + 1];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                lengths[i][j] = if a[i] == b[j] { lengths[i + 1][j + 1] + 1 } else { lengths[i + 1][j].max(lengths[i][j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() && j < b.len() {
            if a[i] == b[j] {
                kept.push((head + i, head + j));
                i += 1;
                j += 1;
            } else if lengths[i + 1][j] >= lengths[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    kept.extend((0..tail).map(|index| (old.len() - tail + index, new.len() - tail + index)));
    kept
}

/// What lies between the kept items, as (first old, old count, first new, new count), from the
/// last change to the first so that applying one moves nothing a later one names.
fn changes<T: PartialEq>(old: &[T], new: &[T]) -> Vec<(usize, usize, usize, usize)> {
    let mut changes = Vec::new();
    let (mut next_old, mut next_new) = (0, 0);
    for (kept_old, kept_new) in kept(old, new).into_iter().chain([(old.len(), new.len())]) {
        if kept_old > next_old || kept_new > next_new {
            changes.push((next_old, kept_old - next_old, next_new, kept_new - next_new));
        }
        next_old = kept_old + 1;
        next_new = kept_new + 1;
    }
    changes.reverse();
    changes
}

/// One paragraph's text becomes `line`; only the letters that differ are typed again.
fn retype(paragraph: &mut Paragraph, line: &[char]) -> Result<(), EditDocumentError> {
    let old = shown(paragraph);
    for (at, removed, first, added) in changes(&old, line) {
        let added = typed(&line[first..first + added])?;
        if removed > 0 {
            remove_letters(paragraph, at, removed)?;
        }
        put_letters(paragraph, at, &added);
    }
    Ok(())
}

/// A new paragraph for `line`: in the look of the paragraph `above` it, as Enter at that one's
/// end would start it, or, at the very top, in the look `below` begins with.
fn new_paragraph(above: Option<&Paragraph>, below: Option<&Paragraph>, line: &[char]) -> Result<Paragraph, EditDocumentError> {
    let like = above.or(below);
    let mut paragraph = like.map_or_else(Paragraph::new_empty, Paragraph::new_empty_like);
    if let (None, Some(first)) = (above, below.and_then(|below| below.char_shapes.first())) {
        paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: first.char_shape_id }];
    }
    if let Some(line_seg) = like.and_then(|like| like.line_segs.first()) {
        paragraph.line_segs = vec![LineSeg { text_start: 0, ..line_seg.clone() }];
    }
    put_letters(&mut paragraph, 0, &typed(line)?);
    Ok(paragraph)
}

/// The paragraph and the letter in it at `offset` of the paragraphs' texts joined by a break.
fn place(lengths: &[usize], mut offset: usize) -> (usize, usize) {
    for (index, length) in lengths.iter().enumerate() {
        if offset <= *length {
            return (index, offset);
        }
        offset -= length + 1;
    }
    (lengths.len().saturating_sub(1), lengths.last().copied().unwrap_or(0))
}

/// Paragraphs `first..first + count`, none holding an object, become `lines` when the two differ
/// in number: the letters and breaks that differ are taken out and typed again, so a break typed
/// inside a paragraph divides it with its 글자 모양 and one taken away joins two.
fn retype_joined(paragraphs: &mut Vec<Paragraph>, first: usize, count: usize, lines: &[Vec<char>]) -> Result<(), EditDocumentError> {
    let texts: Vec<Vec<char>> = paragraphs[first..first + count].iter().map(shown).collect();
    let lengths: Vec<usize> = texts.iter().map(Vec::len).collect();
    let old = texts.join(&'\n');
    let new = lines.join(&'\n');
    for (start, removed, first_added, added) in changes(&old, &new) {
        let (from, from_at) = place(&lengths, start);
        let (to, to_at) = place(&lengths, start + removed);
        let (from, to) = (first + from, first + to);
        if from != to {
            let rest = lengths[from - first] - from_at;
            remove_letters(&mut paragraphs[from], from_at, rest)?;
            remove_letters(&mut paragraphs[to], 0, to_at)?;
            let last = paragraphs.remove(to);
            paragraphs.drain(from + 1..to);
            join(&mut paragraphs[from], &last);
        } else if removed > 0 {
            remove_letters(&mut paragraphs[from], from_at, removed)?;
        }
        let (mut index, mut at) = (from, from_at);
        for (piece, text) in new[first_added..first_added + added].split(|ch| *ch == '\n').enumerate() {
            if piece > 0 {
                let rest = paragraphs[index].split_at(at);
                paragraphs[index].invalidate_layout_inputs();
                index += 1;
                paragraphs.insert(index, rest);
                paragraphs[index].invalidate_layout_inputs();
                at = 0;
            }
            put_letters(&mut paragraphs[index], at, &typed(text)?);
            at += text.len();
        }
    }
    Ok(())
}

/// Paragraphs `first..first + count` become `lines`.
fn rewrite(paragraphs: &mut Vec<Paragraph>, first: usize, count: usize, lines: &[Vec<char>]) -> Result<(), EditDocumentError> {
    let plain = paragraphs[first..first + count].iter().all(|paragraph| paragraph.controls.is_empty() && paragraph.field_ranges.is_empty());
    if count != lines.len() && count > 0 && !lines.is_empty() && plain {
        return retype_joined(paragraphs, first, count, lines);
    }
    let paired = count.min(lines.len());
    for (offset, line) in lines[..paired].iter().enumerate() {
        retype(&mut paragraphs[first + offset], line)?;
    }
    // More lines than before: each starts a paragraph after the one above it.
    for (offset, line) in lines.iter().enumerate().skip(paired) {
        let index = first + offset;
        let above = index.checked_sub(1).and_then(|above| paragraphs.get(above));
        let paragraph = new_paragraph(above, paragraphs.get(index), line)?;
        paragraphs.insert(index, paragraph);
    }
    // Fewer lines: the paragraphs left over go. One that holds objects hands them to the
    // paragraph before it (the one after it when it is the first), as joining the two would.
    for index in (first + paired..first + count).rev() {
        let mut gone = paragraphs.remove(index);
        if gone.controls.is_empty() {
            continue;
        }
        let letters = gone.text.chars().count();
        if letters > 0 {
            remove_letters(&mut gone, 0, letters)?;
        }
        if index > 0 {
            join(&mut paragraphs[index - 1], &gone);
        } else if let Some(next) = paragraphs.first_mut() {
            let (shape, style) = (next.para_shape_id, next.style_id);
            join(&mut gone, next);
            gone.para_shape_id = shape;
            gone.style_id = style;
            *next = gone;
        } else {
            paragraphs.push(gone);
        }
    }
    Ok(())
}

/// The comment's paragraphs changed to read `text` (a line for each paragraph).
pub(super) fn set_comment_text(paragraphs: &mut Vec<Paragraph>, text: &str) -> Result<(), EditDocumentError> {
    let old: Vec<Vec<char>> = paragraphs.iter().map(shown).collect();
    let new: Vec<Vec<char>> = text.split('\n').map(|line| line.chars().collect()).collect();
    // The lines that stay keep their paragraphs; the runs of lines between them are rewritten.
    for (first, count, first_line, lines) in changes(&old, &new) {
        rewrite(paragraphs, first, count, &new[first_line..first_line + lines])?;
    }
    (comment_text(paragraphs) == text).then_some(()).ok_or(EditDocumentError::EditFailed)
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::control::Control;
    use ::rhwp::model::paragraph::Paragraph;

    use super::{comment_text, set_comment_text};
    use crate::{open_document, BodyParagraph, Document, DocumentFormat, ModifyData, ModifyKind, TextPosition};

    /// What Hangul 2024 saved (12-15, a private COM instance): `설명 [숨은 설명] 뒤끝`, whose
    /// comment is `더첫줄` plain and `굵게` bold, then `둘째줄` bold and centred; `셋째`; and
    /// `표설명 [숨은 설명]`, whose comment is `표 앞글` and a paragraph holding a 1×2 table (`칸글`).
    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment.hwpx");

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    /// The documents the changes are tried on: Hangul's HWPX and HWP, and the HWPX saved by
    /// Jueony as HWP. In Hangul's HWP the comment's records are written as stored (12-16).
    fn sources() -> Vec<(&'static str, Vec<u8>)> {
        let saved = open_document(HWPX).unwrap().encode(DocumentFormat::Hwp).expect("Hangul's HWPX saved as HWP");
        vec![("hwpx", HWPX.to_vec()), ("hangul hwp", HWP.to_vec()), ("hwp", saved)]
    }

    /// The control index of the comment in body paragraph `paragraph`, found as 고치기 finds it.
    fn found(document: &Document, paragraph: usize, lead: &str) -> usize {
        let target = document.modify_target(TextPosition { paragraph: body(paragraph), byte: lead.len() }).expect("a 숨은 설명");
        assert_eq!(target.kind, ModifyKind::HiddenComment);
        target.control
    }

    fn paragraphs(document: &Document, paragraph: usize, control: usize) -> &[Paragraph] {
        let Control::HiddenComment(comment) = &document.inner.core.document().sections[0].paragraphs[paragraph].controls[control] else {
            panic!("not a 숨은 설명");
        };
        &comment.paragraphs
    }

    /// A paragraph's letters in runs of one 글자 모양, with whether the run is bold.
    fn runs(document: &Document, paragraph: &Paragraph) -> Vec<(String, bool)> {
        let shapes = &document.inner.core.document().doc_info.char_shapes;
        let mut runs: Vec<(String, u32)> = Vec::new();
        for (index, letter) in paragraph.text.chars().enumerate() {
            let shape = paragraph.char_shape_id_at(index).expect("a 글자 모양");
            if let Some((letters, _)) = runs.last_mut().filter(|(_, last)| *last == shape) {
                letters.push(letter);
            } else {
                runs.push((letter.to_string(), shape));
            }
        }
        runs.into_iter().map(|(letters, shape)| (letters, shapes[shape as usize].bold)).collect()
    }

    fn run(letters: &str, bold: bool) -> (String, bool) {
        (letters.to_owned(), bold)
    }

    fn text(lines: &str, objects: usize) -> ModifyData {
        ModifyData::HiddenComment { text: lines.into(), objects }
    }

    /// Every format the changed document is saved in and opened from again.
    fn reopened(document: &Document, label: &str) -> Vec<(String, Document)> {
        [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter().map(|format| {
            let bytes = document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?}: {error:?}"));
            (format!("{label} → {format:?}"), open_document(&bytes).unwrap())
        }).collect()
    }

    #[test]
    fn a_comment_reads_as_lines_with_its_objects_counted() {
        for (label, bytes) in [("hwp", HWP.to_vec()), ("hwpx", HWPX.to_vec())] {
            let document = open_document(&bytes).unwrap();
            let first = found(&document, 0, "설명  뒤끝");
            assert_eq!(document.modify_data(body(0), first), Some(text("더첫줄굵게\n둘째줄", 0)), "{label}");
            let [one, two] = paragraphs(&document, 0, first) else { panic!("{label}") };
            assert_eq!(runs(&document, one), [run("더첫줄", false), run("굵게", true)], "{label}");
            assert_eq!(runs(&document, two), [run("둘째줄", true)], "{label}");
            assert_ne!(one.para_shape_id, two.para_shape_id, "{label}: the second paragraph is centred");
            // The comment that holds a table opens too: its text alone, the table counted.
            let second = found(&document, 2, "표설명 ");
            assert_eq!(document.modify_data(body(2), second), Some(text("표 앞글\n\n", 1)), "{label}");
        }
    }

    /// Letters typed into both lines: the letters that stay keep their 글자 모양, each line its
    /// 문단 모양, in the document and in both formats.
    #[test]
    fn changed_lines_keep_their_character_and_paragraph_shapes() {
        for (label, bytes) in sources() {
            let mut document = open_document(&bytes).unwrap();
            let comment = found(&document, 0, "설명  뒤끝");
            let shapes: Vec<u16> = paragraphs(&document, 0, comment).iter().map(|paragraph| paragraph.para_shape_id).collect();
            let changed = text("앞더첫 줄굵은게뒤\n둘째 줄!", 0);
            assert!(document.set_modify_data(body(0), comment, &changed).unwrap(), "{label}");
            assert!(!document.set_modify_data(body(0), comment, &changed).unwrap(), "{label}: the same text changes nothing");
            let check = |document: &Document, label: &str| {
                let comment = found(document, 0, "설명  뒤끝");
                assert_eq!(document.modify_data(body(0), comment), Some(changed.clone()), "{label}");
                let [one, two] = paragraphs(document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(document, one), [run("앞더첫 줄", false), run("굵은게뒤", true)], "{label}");
                assert_eq!(runs(document, two), [run("둘째 줄!", true)], "{label}");
                assert_ne!(one.para_shape_id, two.para_shape_id, "{label}");
                assert_eq!(document.paragraph_text(body(0)).unwrap(), "설명  뒤끝", "{label}");
            };
            check(&document, label);
            let now: Vec<u16> = paragraphs(&document, 0, comment).iter().map(|paragraph| paragraph.para_shape_id).collect();
            assert_eq!(now, shapes, "{label}");
            for (label, document) in reopened(&document, label) {
                check(&document, &label);
            }
        }
    }

    /// Enter inside a line divides its paragraph, each half keeping its 글자 모양; taking the
    /// break away joins them again; lines added and removed leave the other paragraphs alone.
    #[test]
    fn line_breaks_divide_and_join_paragraphs_like_enter_and_backspace() {
        for (label, bytes) in sources() {
            let mut document = open_document(&bytes).unwrap();
            let comment = found(&document, 0, "설명  뒤끝");
            let (left, centred) = {
                let [one, two] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                (one.para_shape_id, two.para_shape_id)
            };
            assert!(document.set_modify_data(body(0), comment, &text("더첫줄\n굵게\n둘째줄", 0)).unwrap(), "{label}");
            {
                let [one, two, three] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, one), [run("더첫줄", false)], "{label}");
                assert_eq!(runs(&document, two), [run("굵게", true)], "{label}");
                assert_eq!(runs(&document, three), [run("둘째줄", true)], "{label}");
                assert_eq!([one.para_shape_id, two.para_shape_id, three.para_shape_id], [left, left, centred], "{label}");
            }
            for (label, document) in reopened(&document, label) {
                let comment = found(&document, 0, "설명  뒤끝");
                assert_eq!(document.modify_data(body(0), comment), Some(text("더첫줄\n굵게\n둘째줄", 0)), "{label}");
                let [_, two, three] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, two), [run("굵게", true)], "{label}");
                assert_ne!(two.para_shape_id, three.para_shape_id, "{label}");
            }
            // Joined again, the comment is as Hangul saved it.
            assert!(document.set_modify_data(body(0), comment, &text("더첫줄굵게\n둘째줄", 0)).unwrap(), "{label}");
            {
                let [one, two] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, one), [run("더첫줄", false), run("굵게", true)], "{label}");
                assert_eq!([one.para_shape_id, two.para_shape_id], [left, centred], "{label}");
            }
            // A line above, one between and one below: the two old paragraphs are not touched.
            assert!(document.set_modify_data(body(0), comment, &text("맨 위\n더첫줄굵게\n사이\n둘째줄\n맨 아래", 0)).unwrap(), "{label}");
            {
                let [top, one, between, two, bottom] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, top), [run("맨 위", false)], "{label}: the look the first paragraph begins with");
                assert_eq!(runs(&document, one), [run("더첫줄", false), run("굵게", true)], "{label}");
                assert_eq!(runs(&document, between), [run("사이", true)], "{label}: as Enter at the end of the line above");
                assert_eq!(runs(&document, two), [run("둘째줄", true)], "{label}");
                assert_eq!(runs(&document, bottom), [run("맨 아래", true)], "{label}");
                assert_eq!([top.para_shape_id, one.para_shape_id, between.para_shape_id, two.para_shape_id, bottom.para_shape_id],
                    [left, left, left, centred, centred], "{label}");
            }
            // All but the centred line taken away: its paragraph stays as it was.
            assert!(document.set_modify_data(body(0), comment, &text("둘째줄", 0)).unwrap(), "{label}");
            for (label, document) in reopened(&document, label) {
                let comment = found(&document, 0, "설명  뒤끝");
                let [only] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, only), [run("둘째줄", true)], "{label}");
            }
            assert_eq!(paragraphs(&document, 0, comment)[0].para_shape_id, centred, "{label}");
        }
    }

    fn table_cell_text(paragraphs: &[Paragraph]) -> Vec<String> {
        paragraphs.iter().flat_map(|paragraph| &paragraph.controls).filter_map(|control| match control {
            Control::Table(table) => Some(table.cells.iter().flat_map(|cell| &cell.paragraphs).map(|paragraph| paragraph.text.clone()).collect::<Vec<_>>().join("|")),
            _ => None,
        }).collect()
    }

    /// The comment that holds a table: its text changes, lines come and go, and the table stays
    /// with its own text, in the document and in both formats.
    #[test]
    fn a_comment_with_a_table_changes_its_text_and_keeps_the_table() {
        for (label, bytes) in sources() {
            for lines in ["표 앞 글!\n\n", "표 앞글\n\n뒤에 한 줄\n또 한 줄", "고친 글", "", "새 첫 줄\n표 앞글\n\n"] {
                let mut document = open_document(&bytes).unwrap();
                let comment = found(&document, 2, "표설명 ");
                assert_eq!(table_cell_text(paragraphs(&document, 2, comment)), ["칸글|"], "{label}");
                let changed = text(lines, 1);
                assert!(document.set_modify_data(body(2), comment, &changed).unwrap(), "{label} {lines:?}");
                assert_eq!(document.modify_data(body(2), comment), Some(changed.clone()), "{label} {lines:?}");
                assert_eq!(table_cell_text(paragraphs(&document, 2, comment)), ["칸글|"], "{label} {lines:?}");
                assert_eq!(document.paragraph_text(body(2)).unwrap(), "표설명 ", "{label} {lines:?}");
                for (label, document) in reopened(&document, label) {
                    let comment = found(&document, 2, "표설명 ");
                    assert_eq!(document.modify_data(body(2), comment), Some(changed.clone()), "{label} {lines:?}");
                    assert_eq!(table_cell_text(paragraphs(&document, 2, comment)), ["칸글|"], "{label} {lines:?}");
                    // The other comment is as it was.
                    let other = found(&document, 0, "설명  뒤끝");
                    assert_eq!(document.modify_data(body(0), other), Some(text("더첫줄굵게\n둘째줄", 0)), "{label} {lines:?}");
                }
            }
        }
    }

    #[test]
    fn a_comment_refuses_control_codes_and_stays_as_it_was() {
        let mut document = open_document(HWPX).unwrap();
        let comment = found(&document, 0, "설명  뒤끝");
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        assert!(document.set_modify_data(body(0), comment, &text("더첫줄\u{1}굵게\n둘째줄", 0)).is_err());
        assert!(document.set_modify_data(body(0), comment, &text(&"가".repeat(4097), 0)).is_err());
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
        // Hangul's own HWP refuses the same and its file stays byte for byte.
        let mut hangul = open_document(HWP).unwrap();
        let saved = hangul.encode(DocumentFormat::Hwp).unwrap();
        let comment = found(&hangul, 0, "설명  뒤끝");
        assert!(hangul.set_modify_data(body(0), comment, &text("더첫줄\u{1}굵게\n둘째줄", 0)).is_err());
        assert_eq!(hangul.modify_data(body(0), comment), Some(text("더첫줄굵게\n둘째줄", 0)));
        assert!(hangul.encode(DocumentFormat::Hwp).unwrap() == saved);
        let comment = found(&document, 0, "설명  뒤끝");
        // The count of objects is the document's own, whatever the caller held.
        assert!(!document.set_modify_data(body(0), comment, &text("더첫줄굵게\n둘째줄", 7)).unwrap());
    }

    /// A 강제 줄 나눔 inside a paragraph shows as ↵ and stays one; a ↵ typed is one too.
    #[test]
    fn a_forced_line_break_shows_as_a_mark_and_stays_inside_its_paragraph() {
        let mut first = Paragraph::new_empty();
        first.insert_text_at(0, "가\n나");
        let mut paragraphs = vec![first, Paragraph::new_empty()];
        assert_eq!(comment_text(&paragraphs), "가↵나\n");
        set_comment_text(&mut paragraphs, "가↵나다\n라↵마").unwrap();
        let texts: Vec<&str> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        assert_eq!(texts, ["가\n나다", "라\n마"]);
        // An empty comment takes its first paragraph.
        let mut none = Vec::new();
        set_comment_text(&mut none, "새 글\n둘").unwrap();
        assert_eq!(comment_text(&none), "새 글\n둘");
    }
}
