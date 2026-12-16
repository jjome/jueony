//! Replaces characters of body paragraphs in place, for 한글로 바꾸기: a Hanja becomes its reading,
//! or a reading in brackets follows a Hanja word. Every character keeps its shape, the new text
//! takes the shape of what it replaces (or of the character before an insertion), and fields,
//! notes and other controls stay beside the same characters. The whole change is one edit.
//! Paragraphs of cells, text boxes, 머리말/꼬리말 and 각주/미주 change the same way, so a block
//! that reaches them converts in one undo step as in Hangul 2024.

use super::*;
use super::character_conversion::{place_paragraph, place_paragraph_mut, relayout_attached, Place};
use crate::{CharacterReplacement, StoryCharacterReplacement};

/// One paragraph's share of a [`CharacterReplacement`] list and what it must look like after.
struct ParagraphPlan {
    place: Place,
    /// (first character, characters replaced, new text, its shape), last first.
    changes: Vec<(usize, usize, String, u32)>,
    text: String,
    shapes: Vec<u32>,
    /// Control code units before each character: where notes, fields and other controls sit.
    controls: Vec<u32>,
    fields: Vec<(usize, usize)>,
}

/// Control code units (eight per control) before each character of `paragraph`.
fn control_units(paragraph: &Paragraph) -> Option<Vec<u32>> {
    let mut text_units = 0u32;
    let mut units = Vec::with_capacity(paragraph.char_offsets.len());
    for (ch, &offset) in paragraph.text.chars().zip(&paragraph.char_offsets) {
        units.push(offset.checked_sub(text_units)?);
        text_units += ch.len_utf16() as u32;
    }
    (units.len() == paragraph.text.chars().count()).then_some(units)
}

/// Where a field edge at character boundary `edge` goes when characters `at..at + count` become
/// `added` characters. New text belongs with the character before it, so a field that ends
/// right before an insertion takes it in and one that starts there moves after it. None when the
/// edge falls inside the replaced characters.
fn moved_edge(edge: usize, is_end: bool, field_start: usize, at: usize, count: usize, added: usize) -> Option<usize> {
    if count == 0 && edge == at {
        let inside = is_end && field_start < edge;
        return Some(if inside || !is_end { edge + added } else { edge });
    }
    if edge <= at {
        Some(edge)
    } else if edge >= at + count {
        Some(edge + added - count)
    } else {
        None
    }
}

impl ParagraphPlan {
    fn prepare(paragraph: &Paragraph, place: Place, group: &[(Range<usize>, &str)]) -> Result<Self, EditDocumentError> {
        let invalid = EditDocumentError::InvalidRange;
        let old_shapes = preservation::character_shapes(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
        let old_controls = control_units(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
        let original = paragraph.text.as_str();
        let mut fields: Vec<(usize, usize)> =
            paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).collect();
        let (mut text, mut shapes, mut controls) = (String::new(), Vec::new(), Vec::new());
        let (mut byte, mut char_at) = (0, 0);
        let mut changes = Vec::new();
        // Field edges move with each change, applied from the last change back so that the
        // positions of earlier changes still hold.
        let mut moves = Vec::new();
        for &(ref range, new_text) in group {
            if range.start < byte || new_text.chars().any(char::is_control) {
                return Err(invalid);
            }
            let between = original.get(byte..range.start).ok_or(invalid)?;
            let removed = original.get(range.clone()).ok_or(invalid)?;
            let start = char_at + between.chars().count();
            let count = removed.chars().count();
            let added = new_text.chars().count();
            // An insertion follows a character: the one whose shape it takes.
            let shape = match count {
                0 => *old_shapes.get(start.checked_sub(1).ok_or(invalid)?).ok_or(invalid)?,
                _ => old_shapes[start],
            };
            let units = match count {
                0 => old_controls[start - 1],
                _ => old_controls[start],
            };
            // A control between the replaced characters would lose its place.
            if old_controls[start..start + count].iter().skip(1).any(|&before| before != units) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            text.push_str(between);
            shapes.extend_from_slice(&old_shapes[char_at..start]);
            controls.extend_from_slice(&old_controls[char_at..start]);
            text.push_str(new_text);
            shapes.extend(std::iter::repeat_n(shape, added));
            controls.extend(std::iter::repeat_n(units, added));
            changes.push((start, count, new_text.to_owned(), shape));
            moves.push((start, count, added));
            byte = range.end;
            char_at = start + count;
        }
        text.push_str(&original[byte..]);
        shapes.extend_from_slice(&old_shapes[char_at..]);
        controls.extend_from_slice(&old_controls[char_at..]);
        for &(at, count, added) in moves.iter().rev() {
            for field in &mut fields {
                let start = moved_edge(field.0, false, field.0, at, count, added);
                let end = moved_edge(field.1, true, field.0, at, count, added);
                let (Some(start), Some(end)) = (start, end) else { return Err(EditDocumentError::UnsupportedContent) };
                *field = (start, end);
            }
        }
        changes.reverse();
        Ok(Self { place, changes, text, shapes, controls, fields })
    }

    fn matches(&self, paragraph: &Paragraph) -> bool {
        let fields: Vec<(usize, usize)> =
            paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).collect();
        paragraph.text == self.text
            && preservation::character_shapes(paragraph).as_ref() == Some(&self.shapes)
            && control_units(paragraph).as_ref() == Some(&self.controls)
            && fields == self.fields
    }
}

/// One change of a paragraph, its characters before it already settled.
fn apply_change(
    core: &mut DocumentCore, target: BodyParagraph, start: usize, count: usize, text: &str, shape: u32,
) -> Result<(), EditDocumentError> {
    let failed = |_| EditDocumentError::EditFailed;
    let (section, index) = (target.section, target.paragraph);
    let paragraph = core.document_mut().sections.get_mut(section)
        .and_then(|section| section.paragraphs.get_mut(index)).ok_or(EditDocumentError::EditFailed)?;
    let old: Vec<char> = paragraph.text.chars().skip(start).take(count).collect();
    let new: Vec<char> = text.chars().collect();
    if old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| a.len_utf16() == b.len_utf16()) {
        // The same code units: the text changes where it stands, offsets and controls untouched.
        let from = paragraph.text.char_indices().nth(start).map_or(paragraph.text.len(), |(byte, _)| byte);
        let to = from + old.iter().map(|ch| ch.len_utf8()).sum::<usize>();
        paragraph.text.replace_range(from..to, text);
        if count > 1 {
            core.set_char_shape_id_native(section, index, start, start + count, shape).map_err(failed)?;
        }
        return Ok(());
    }
    let at = start + count;
    let ends_here = paragraph.field_ranges.iter().any(|field| field.start_char_idx < at && field.end_char_idx == at);
    if ends_here {
        // The core keeps text typed on a field's end outside it; this text belongs to the
        // character before, so it goes in before that character, which is then put back after it.
        let previous = paragraph.text.chars().nth(at - 1).ok_or(EditDocumentError::EditFailed)?;
        if paragraph.field_ranges.iter().any(|field| field.start_char_idx == at - 1) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let previous_shape = preservation::character_shapes(paragraph)
            .and_then(|shapes| shapes.get(at - 1).copied()).ok_or(EditDocumentError::EditFailed)?;
        let mut moved = previous.to_string();
        moved.push_str(text);
        core.insert_text_native(section, index, at - 1, &moved).map_err(failed)?;
        let added = moved.chars().count();
        core.delete_text_native(section, index, at - 1 + added, 1).map_err(failed)?;
        core.set_char_shape_id_native(section, index, at - 1, at, previous_shape).map_err(failed)?;
    } else {
        core.insert_text_native(section, index, at, text).map_err(failed)?;
    }
    if count > 0 {
        core.delete_text_native(section, index, start, count).map_err(failed)?;
    }
    let added = new.len();
    if added > 0 {
        core.set_char_shape_id_native(section, index, start, start + added, shape).map_err(failed)?;
    }
    Ok(())
}

/// One change of a cell, text box, 머리말/꼬리말 or 각주/미주 paragraph, made on the paragraph
/// itself (its layout follows in [`relayout`]).
fn apply_story_change(
    core: &mut DocumentCore, place: &Place, start: usize, count: usize, text: &str, shape: u32,
) -> Result<(), EditDocumentError> {
    let paragraph = place_paragraph_mut(core, place).ok_or(EditDocumentError::EditFailed)?;
    let old: Vec<char> = paragraph.text.chars().skip(start).take(count).collect();
    let new: Vec<char> = text.chars().collect();
    if old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| a.len_utf16() == b.len_utf16()) {
        let from = paragraph.text.char_indices().nth(start).map_or(paragraph.text.len(), |(byte, _)| byte);
        let to = from + old.iter().map(|ch| ch.len_utf8()).sum::<usize>();
        paragraph.text.replace_range(from..to, text);
        if count > 1 {
            paragraph.apply_char_shape_range(start, start + count, shape);
        }
        return Ok(());
    }
    paragraph.insert_text_at(start + count, text);
    if count > 0 {
        paragraph.delete_text_at(start, count);
    }
    if !new.is_empty() {
        paragraph.apply_char_shape_range(start, start + new.len(), shape);
    }
    Ok(())
}

/// Lays a changed paragraph out again: setting the shape of character `at` once more reflows a
/// body or cell paragraph, and an empty insertion a 머리말/꼬리말 or 각주/미주 one.
fn relayout(core: &mut DocumentCore, place: &Place, at: usize, shape: u32) -> Result<(), EditDocumentError> {
    match place {
        Place::Body(target) => core.set_char_shape_id_native(target.section, target.paragraph, at, at + 1, shape),
        Place::Story { anchor, path } => core.set_char_shape_id_in_cell_by_path(anchor.section, anchor.paragraph, path, at, at + 1, shape),
        Place::Attached { anchor, control, paragraph } => relayout_attached(core, *anchor, *control, *paragraph, at),
    }.map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
}

impl EngineDocument {
    /// [`DocumentEdit::ReplaceCharacters`]: every paragraph's replacements, as one edit.
    pub(super) fn replace_characters(&mut self, replacements: &[CharacterReplacement]) -> Result<AppliedEdit, EditDocumentError> {
        let story: Vec<StoryCharacterReplacement> = replacements.iter().map(|replacement| StoryCharacterReplacement {
            place: Place::Body(replacement.range.paragraph), bytes: replacement.range.bytes.clone(), text: replacement.text.clone(),
        }).collect();
        self.replace_story_characters(&story)
    }

    /// [`DocumentEdit::ReplaceStoryCharacters`]: every paragraph's replacements, as one edit.
    pub(super) fn replace_story_characters(&mut self, replacements: &[StoryCharacterReplacement]) -> Result<AppliedEdit, EditDocumentError> {
        // The replacements grouped by paragraph, in the order the paragraphs first come.
        let mut groups: Vec<(&Place, Vec<(Range<usize>, &str)>)> = Vec::new();
        for replacement in replacements.iter().filter(|replacement| !(replacement.bytes.is_empty() && replacement.text.is_empty())) {
            let change = (replacement.bytes.clone(), replacement.text.as_str());
            match groups.iter_mut().find(|(place, _)| **place == replacement.place) {
                Some((_, group)) => group.push(change),
                None => groups.push((&replacement.place, vec![change])),
            }
        }
        let mut plans = Vec::new();
        for (place, mut group) in groups {
            group.sort_by_key(|(bytes, _)| (bytes.start, bytes.end));
            let paragraph = place_paragraph(&self.core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
            // Two insertions at one place, or overlapping ranges, have no single meaning.
            if group.windows(2).any(|pair| pair[1].0.start < pair[0].0.end
                || (pair[0].0.is_empty() && pair[0].0.start == pair[1].0.start))
            {
                return Err(EditDocumentError::InvalidRange);
            }
            let plan = ParagraphPlan::prepare(paragraph, place.clone(), &group)?;
            if plan.text != paragraph.text {
                plans.push(plan);
            }
        }
        let Some(first) = plans.iter().map(|plan| plan.place.anchor()).min_by_key(|anchor| (anchor.section, anchor.paragraph)) else {
            let from = replacements.first().map_or(BodyParagraph { section: 0, paragraph: 0 }, |first| first.place.anchor());
            return Ok(AppliedEdit { changed: false, affected_from: from, insertion_end: None });
        };
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for plan in &plans {
                    for (start, count, text, shape) in &plan.changes {
                        match &plan.place {
                            Place::Body(target) => apply_change(core, *target, *start, *count, text, *shape)?,
                            place => apply_story_change(core, place, *start, *count, text, *shape)?,
                        }
                    }
                    // Lay the paragraph out with its new text (text changed in place included).
                    let (start, ..) = plan.changes.last().ok_or(EditDocumentError::EditFailed)?;
                    let at = (*start).min(plan.shapes.len().saturating_sub(1));
                    let shape = plan.shapes.get(at).copied().ok_or(EditDocumentError::EditFailed)?;
                    relayout(core, &plan.place, at, shape)?;
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end.map(|_| ()))?;
            for plan in &plans {
                let actual = place_paragraph(core, &plan.place).ok_or(EditDocumentError::EditFailed)?;
                if !plan.matches(actual) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open_document, DocumentEdit, DocumentFormat, TextRange};

    const SOURCE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/hanja-hangul-source.hwpx");
    const HANGUL_HWPX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/hanja-hangul-hangul.hwpx");
    const HANGUL_HWP: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/hanja-hangul-hangul.hwp");

    /// The readings Hangul 2024 gave the fixture's Hanja (12-14); 李 was 취소 in its 한글 선택하여
    /// 바꾸기 dialog, so it stays and adds nothing to a bracket.
    fn reading(ch: char) -> Option<Option<char>> {
        let pairs = "大대韓한民민國국首수都도漢한字자萬만歲세氏씨學학生생金금";
        let chars: Vec<char> = pairs.chars().collect();
        if ch == '李' {
            return Some(None);
        }
        chars.chunks(2).find(|pair| pair[0] == ch).map(|pair| Some(pair[1]))
    }

    /// 한글로 바꾸기 over a whole paragraph: each Hanja becomes its reading (`bracket` false), or
    /// each run of Hanja not broken by a control gets its readings in brackets after it.
    fn replacements(paragraph: &Paragraph, target: BodyParagraph, bracket: bool) -> Vec<CharacterReplacement> {
        let units = control_units(paragraph).unwrap();
        let chars: Vec<(usize, char)> = paragraph.text.char_indices().collect();
        let mut out = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            let Some(_) = reading(chars[index].1) else { index += 1; continue };
            let mut end = index + 1;
            while end < chars.len() && reading(chars[end].1).is_some() && units[end] == units[end - 1] {
                end += 1;
            }
            let readings: String = chars[index..end].iter().filter_map(|(_, ch)| reading(*ch).flatten()).collect();
            if bracket {
                let at = chars.get(end).map_or(paragraph.text.len(), |(byte, _)| *byte);
                out.push(CharacterReplacement { range: TextRange { paragraph: target, bytes: at..at }, text: format!("({readings})") });
            } else {
                for &(byte, ch) in &chars[index..end] {
                    if let Some(Some(hangul)) = reading(ch) {
                        out.push(CharacterReplacement {
                            range: TextRange { paragraph: target, bytes: byte..byte + ch.len_utf8() }, text: hangul.to_string(),
                        });
                    }
                }
            }
            index = end;
        }
        out
    }

    /// Text, shapes, control places and field ranges of paragraphs 1..=9.
    fn state(document: &crate::Document) -> Vec<(String, Vec<u32>, Vec<u32>, Vec<(usize, usize)>)> {
        (1..=9).map(|index| {
            let paragraph = body_paragraph(&document.inner.core, BodyParagraph { section: 0, paragraph: index }).unwrap();
            let fields = paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).collect();
            (paragraph.text.clone(), preservation::character_shapes(paragraph).unwrap(), control_units(paragraph).unwrap(), fields)
        }).collect()
    }

    /// Hangul 2024 converted paragraph n of the fixture with 표시 방식 한글 (0) or 漢字(한글) (1):
    /// a bold word, a footnote inside a Hanja word, a 누름틀 holding Hanja and a cancelled 李.
    /// Jueony's replacements give the same text, shapes, note and field places, in both formats.
    #[test]
    fn hanja_to_hangul_matches_what_hangul_saved() {
        let forms = [false, true, true, false, true, false, true, false, true];
        let mut document = open_document(SOURCE).unwrap();
        for (index, &bracket) in forms.iter().enumerate() {
            let target = BodyParagraph { section: 0, paragraph: index + 1 };
            let list = replacements(body_paragraph(&document.inner.core, target).unwrap(), target, bracket);
            let applied = document.apply(DocumentEdit::ReplaceCharacters { replacements: &list }).unwrap();
            assert!(applied.changed, "paragraph {}", index + 1);
        }
        let ours = state(&document);
        for (name, bytes) in [("HWPX", HANGUL_HWPX), ("HWP", HANGUL_HWP)] {
            let hangul = state(&open_document(bytes).unwrap());
            for (index, (mine, theirs)) in ours.iter().zip(&hangul).enumerate() {
                assert_eq!(mine, theirs, "{name} paragraph {}", index + 1);
            }
        }
        let reopened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(state(&reopened), ours);
        // The fixture's 누름틀 carries HWPX-only parameters, so neither copy saves as HWP; the
        // conversion does not change that.
        let refused = Err(crate::EncodeDocumentError::ContentLoss);
        assert_eq!(open_document(SOURCE).unwrap().encode(DocumentFormat::Hwp), refused);
        assert_eq!(document.encode(DocumentFormat::Hwp), refused);
    }

    /// Both forms in a new document saved as HWP and as HWPX: the text and shapes come back.
    #[test]
    fn hanja_to_hangul_survives_saving_in_both_formats() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "우리 大韓民國 萬歲" }).unwrap();
        let paragraph = body_paragraph(&document.inner.core, first).unwrap();
        let mut list = replacements(paragraph, first, true);
        list.retain(|replacement| replacement.range.bytes.start < 20);
        list.extend(replacements(paragraph, first, false).into_iter().filter(|replacement| replacement.range.bytes.start >= 20));
        document.apply(DocumentEdit::ReplaceCharacters { replacements: &list }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "우리 大韓民國(대한민국) 만세");
        let shapes = |document: &crate::Document| {
            let paragraph = body_paragraph(&document.inner.core, first).unwrap();
            (paragraph.text.clone(), preservation::character_shapes(paragraph).unwrap())
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(shapes(&open_document(&document.encode(format).unwrap()).unwrap()), shapes(&document), "{format:?}");
        }
    }

    #[test]
    fn replacements_are_one_edit_and_refuse_overlaps() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "a漢字b" }).unwrap();
        let at = |bytes: std::ops::Range<usize>, text: &str| CharacterReplacement { range: TextRange { paragraph: first, bytes }, text: text.to_owned() };
        // Overlapping ranges and two insertions at one place have no single meaning.
        for list in [vec![at(1..4, "한"), at(3..7, "자")], vec![at(7..7, "("), at(7..7, ")")], vec![at(0..0, "x")]] {
            assert!(document.apply(DocumentEdit::ReplaceCharacters { replacements: &list }).is_err());
            assert_eq!(document.paragraph_text(first).unwrap(), "a漢字b");
        }
        // Given in any order; a reading replaces each Hanja and a bracket follows them.
        let list = [at(7..7, "(한자)"), at(4..7, "자"), at(1..4, "한")];
        assert!(document.apply(DocumentEdit::ReplaceCharacters { replacements: &list }).unwrap().changed);
        assert_eq!(document.paragraph_text(first).unwrap(), "a한자(한자)b");
        let unchanged = document.apply(DocumentEdit::ReplaceCharacters { replacements: &[at(1..4, "한")] }).unwrap();
        assert!(!unchanged.changed);
    }
}
