//! 글자 바꾸기 (대문자/소문자, 전각/반각, 일어): changes the selected characters one for one,
//! keeping every character's shape. The tables follow what Hangul 2024 does, measured through its
//! `ConvertCase`, `ConvertFullHalfWidth` and `ConvertHiraGata` actions (see the fixture test).

use super::*;
use crate::CharacterConversion;
use ::rhwp::model::shape::ShapeObject;

/// 전각/반각 바꾸기's 바꿀 대상 bits, in Hangul's parameter order.
pub const WIDTH_NUMBERS: u8 = 1;
/// 영문자: Hangul's set also takes the ASCII symbols and the space with the letters.
pub const WIDTH_LETTERS: u8 = 2;
pub const WIDTH_SYMBOLS: u8 = 4;
pub const WIDTH_KATAKANA: u8 = 8;
pub const WIDTH_JAMO: u8 = 16;

/// Code points whose case Hangul changes (its table is Unicode 5.1's simple case pairs in these
/// blocks; Latin-1 letters, circled letters and later additions stay as they are).
fn case_source(code: u32) -> bool {
    matches!(code,
        0x41..=0x5A | 0x61..=0x7A | 0x100..=0x23E | 0x241..=0x24F | 0x250..=0x2AF | 0x370..=0x37E | 0x384..=0x3F2
        | 0x3F4..=0x3FF | 0x400..=0x523 | 0x531..=0x556 | 0x561..=0x586 | 0x10A0..=0x10C5 | 0x1D79 | 0x1D7D
        | 0x1E00..=0x1FFF | 0x2132 | 0x214E | 0x2160..=0x217F | 0x2183 | 0x2184 | 0x2C00..=0x2C2E | 0x2C30..=0x2C5E
        | 0x2C60..=0x2C6F | 0x2C72..=0x2C76 | 0x2C80..=0x2CE3 | 0x2D00..=0x2D25 | 0xA640..=0xA65F | 0xA662..=0xA66D
        | 0xA680..=0xA697 | 0xA722..=0xA72F | 0xA732..=0xA76F | 0xA779..=0xA787 | 0xA78B | 0xA78C
        | 0xFF21..=0xFF3A | 0xFF41..=0xFF5A)
        // Letters whose other case came after Unicode 5.1.
        && !matches!(code, 0x19B | 0x252 | 0x25C | 0x264 | 0x26C | 0x261 | 0x265 | 0x266 | 0x26A | 0x282 | 0x287 | 0x29D | 0x29E)
}

fn single(mut chars: impl Iterator<Item = char>) -> Option<char> {
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

fn simple_upper(ch: char) -> Option<char> {
    // Greek with ypogegrammeni: the simple mapping is the titlecase letter.
    let code = ch as u32;
    let titled = match code {
        0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => Some(code + 8),
        0x1FB3 | 0x1FC3 | 0x1FF3 => Some(code + 9),
        _ => None,
    };
    titled.and_then(char::from_u32).or_else(|| single(ch.to_uppercase()))
}

fn simple_lower(ch: char) -> Option<char> {
    single(ch.to_lowercase())
}

/// 모두 대문자로 for one character; only pairs that map back (so not ı, ſ, ς or Dž).
pub(crate) fn upper(ch: char) -> char {
    if !case_source(ch as u32) {
        return ch;
    }
    simple_upper(ch).filter(|&up| up != ch && simple_lower(up) == Some(ch)).unwrap_or(ch)
}

/// 모두 소문자로 for one character.
pub(crate) fn lower(ch: char) -> char {
    if !case_source(ch as u32) {
        return ch;
    }
    simple_lower(ch).filter(|&low| low != ch && simple_upper(low) == Some(ch)).unwrap_or(ch)
}

const SENTENCE_ENDS: [char; 3] = ['.', '!', '?'];

/// 대문자/소문자 바꾸기 over the selected part of one paragraph. Hangul treats the start of the
/// selection like the start of a word and of a sentence; a word starts after any non-letter
/// (digits and punctuation included), a sentence after `.`, `!` or `?` and a space or tab.
pub(crate) fn convert_case(chars: &[char], kind: u8) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    let mut sentence = true;
    for (index, &ch) in chars.iter().enumerate() {
        let previous = index.checked_sub(1).map(|at| chars[at]);
        let word = previous.is_none_or(|prev| !prev.is_alphabetic());
        if previous.is_some_and(|prev| SENTENCE_ENDS.contains(&prev)) && ch.is_whitespace() {
            sentence = true;
        }
        let sentence_start = sentence && !ch.is_whitespace();
        if sentence_start {
            sentence = false;
        }
        out.push(match kind {
            0 => upper(ch),
            1 => lower(ch),
            2 if upper(ch) != ch => upper(ch),
            // Hangul swaps small roman numerals up but leaves the capitals.
            2 if (0x2160..=0x216F).contains(&(ch as u32)) => ch,
            2 => lower(ch),
            3 if word => upper(ch),
            3 => lower(ch),
            4 if sentence_start => upper(ch),
            5 if sentence_start => upper(ch),
            5 => lower(ch),
            _ => ch,
        });
    }
    out
}

/// One character by 전각/반각 바꾸기's 바꿀 대상, with Hangul's one-way pairs (ｰ and ･ only
/// widen; ← only narrows from its half form).
fn width_pair(ch: char, to_full: bool, targets: u8) -> Option<char> {
    let code = ch as u32;
    let mapped = if to_full {
        match code {
            0x30..=0x39 if targets & WIDTH_NUMBERS != 0 => code + 0xFEE0,
            0x20 if targets & WIDTH_LETTERS != 0 => 0x3000,
            0x21..=0x7E if targets & WIDTH_LETTERS != 0 && !(0x30..=0x39).contains(&code) => code + 0xFEE0,
            0xFF65..=0xFF9F if targets & WIDTH_KATAKANA != 0 => u32::from(HALF_KATAKANA[(code - 0xFF65) as usize]),
            0xFFA0..=0xFFDC if targets & WIDTH_JAMO != 0 => half_jamo_compat(code)?,
            _ if targets & WIDTH_SYMBOLS != 0 => match code {
                0xA2 => 0xFFE0, 0xA3 => 0xFFE1, 0xA5 => 0xFFE5, 0xA6 => 0xFFE4, 0xAC => 0xFFE2, 0xAF => 0xFFE3,
                0x20A9 => 0xFFE6, 0xFF61 => 0x3002, 0xFF62 => 0x300C, 0xFF63 => 0x300D, 0xFF64 => 0x3001,
                0xFFE8 => 0x2502, 0xFFE9..=0xFFEC => code - 0xFFE9 + 0x2190, 0xFFED => 0x25A0, 0xFFEE => 0x25CB,
                // Hangul's own pairs: ‘’“” widen to U+A850..A853 (Phags-pa letters) and U+A854/A855
                // to 『』, and back (measured 12-16).
                0x2018 | 0x2019 => code - 0x2018 + 0xA850, 0x201C | 0x201D => code - 0x201C + 0xA852,
                0xA854 | 0xA855 => code - 0xA854 + 0x300E,
                _ => return None,
            },
            _ => return None,
        }
    } else {
        match code {
            0xFF10..=0xFF19 if targets & WIDTH_NUMBERS != 0 => code - 0xFEE0,
            0x3000 if targets & WIDTH_LETTERS != 0 => 0x20,
            0xFF01..=0xFF5E if targets & WIDTH_LETTERS != 0 && !(0xFF10..=0xFF19).contains(&code) => code - 0xFEE0,
            0x30A1..=0x30F3 if targets & WIDTH_KATAKANA != 0 => {
                // Voiced kana stay: Hangul only narrows the plain letters (・ and ー are outside).
                let at = HALF_KATAKANA.iter().position(|&full| u32::from(full) == code)?;
                0xFF65 + at as u32
            }
            0x3131..=0x3164 if targets & WIDTH_JAMO != 0 => (0xFFA0..=0xFFDC).find(|&half| half_jamo_compat(half) == Some(code))?,
            _ if targets & WIDTH_SYMBOLS != 0 => match code {
                0x2191..=0x2193 => code - 0x2190 + 0xFFE9, 0x2502 => 0xFFE8, 0x25A0 => 0xFFED, 0x25CB => 0xFFEE,
                0x3001 => 0xFF64, 0x3002 => 0xFF61, 0x300C => 0xFF62, 0x300D => 0xFF63, 0xFFE6 => 0x20A9,
                0xA850 | 0xA851 => code - 0xA850 + 0x2018, 0xA852 | 0xA853 => code - 0xA852 + 0x201C,
                0x300E | 0x300F => code - 0x300E + 0xA854,
                _ => return None,
            },
            _ => return None,
        }
    };
    char::from_u32(mapped).filter(|&out| out != ch)
}

/// U+FF65..U+FF9F as full-width characters (・ ヲ small kana ー アイウエオ … ン and the two marks).
const HALF_KATAKANA: [u16; 59] = [
    0x30FB, 0x30F2, 0x30A1, 0x30A3, 0x30A5, 0x30A7, 0x30A9, 0x30E3, 0x30E5, 0x30E7, 0x30C3, 0x30FC, 0x30A2, 0x30A4,
    0x30A6, 0x30A8, 0x30AA, 0x30AB, 0x30AD, 0x30AF, 0x30B1, 0x30B3, 0x30B5, 0x30B7, 0x30B9, 0x30BB, 0x30BD, 0x30BF,
    0x30C1, 0x30C4, 0x30C6, 0x30C8, 0x30CA, 0x30CB, 0x30CC, 0x30CD, 0x30CE, 0x30CF, 0x30D2, 0x30D5, 0x30D8, 0x30DB,
    0x30DE, 0x30DF, 0x30E0, 0x30E1, 0x30E2, 0x30E4, 0x30E6, 0x30E8, 0x30E9, 0x30EA, 0x30EB, 0x30EC, 0x30ED, 0x30EF,
    0x30F3, 0x3099, 0x309A,
];

/// The compatibility jamo (U+3131..U+3164) for a half-width one (U+FFA0..U+FFDC): ㄱ..ㅎ are U+3131..U+314E, the vowels skip the unused half-width slots.
fn half_jamo_compat(half: u32) -> Option<u32> {
    let compat = match half {
        0xFFA0 => 0x3164,
        0xFFA1..=0xFFBE => half - 0xFFA1 + 0x3131,
        0xFFC2..=0xFFC7 => half - 0xFFC2 + 0x314F,
        0xFFCA..=0xFFCF => half - 0xFFCA + 0x3155,
        0xFFD2..=0xFFD7 => half - 0xFFD2 + 0x315B,
        0xFFDA..=0xFFDC => half - 0xFFDA + 0x3161,
        _ => return None,
    };
    Some(compat)
}

/// 전각/반각 바꾸기 for one character.
pub(crate) fn convert_width(ch: char, to_full: bool, targets: u8) -> char {
    width_pair(ch, to_full, targets).unwrap_or(ch)
}

/// 일어 바꾸기 for one character: hiragana to katakana or back (ゔ ゝ ゞ included; ヵ ヶ stay).
/// Hangul also shifts ゠ to the unassigned U+3040 and back (measured 12-16).
pub(crate) fn convert_kana(ch: char, to_katakana: bool) -> char {
    let code = ch as u32;
    let mapped = match (to_katakana, code) {
        (true, 0x3040..=0x3094 | 0x309D | 0x309E) => code + 0x60,
        (false, 0x30A0..=0x30F4 | 0x30FD | 0x30FE) => code - 0x60,
        _ => return ch,
    };
    char::from_u32(mapped).unwrap_or(ch)
}

/// The selected characters of one paragraph after `conversion`; the same count, one for one.
pub fn convert_characters(chars: &[char], conversion: CharacterConversion) -> Vec<char> {
    match conversion {
        CharacterConversion::Case(kind) => convert_case(chars, kind),
        CharacterConversion::Width { full, targets } => chars.iter().map(|&ch| convert_width(ch, full, targets)).collect(),
        CharacterConversion::Kana { katakana } => chars.iter().map(|&ch| convert_kana(ch, katakana)).collect(),
    }
}

/// A paragraph 글자 바꾸기 changes (see [`crate::ConversionPlace`]).
pub(super) type Place = crate::ConversionPlace;

impl crate::ConversionPlace {
    pub(super) fn anchor(&self) -> BodyParagraph {
        match self {
            Place::Body(target) => *target,
            Place::Story { anchor, .. } | Place::Attached { anchor, .. } => *anchor,
        }
    }

    pub(super) fn child(&self, step: (usize, usize, usize)) -> Place {
        let (anchor, mut path) = match self {
            Place::Body(target) => (*target, Vec::new()),
            Place::Story { anchor, path } => (*anchor, path.clone()),
            Place::Attached { .. } => unreachable!("a header, footer or note holds no story Jueony converts"),
        };
        path.push(step);
        Place::Story { anchor, path }
    }
}

/// The paragraphs of a table cell or of a text box (cell 0) under `control`.
fn story_paragraphs(control: &Control, cell: usize) -> Option<&Vec<Paragraph>> {
    match control {
        Control::Table(table) => Some(&table.cells.get(cell)?.paragraphs),
        Control::Shape(shape) if cell == 0 && !matches!(shape.as_ref(), ShapeObject::Chart(_) | ShapeObject::Ole(_)) => {
            Some(&shape.drawing()?.text_box.as_ref()?.paragraphs)
        }
        _ => None,
    }
}

fn story_paragraphs_mut(control: &mut Control, cell: usize) -> Option<&mut Vec<Paragraph>> {
    match control {
        Control::Table(table) => Some(&mut table.cells.get_mut(cell)?.paragraphs),
        Control::Shape(shape) if cell == 0 && !matches!(shape.as_ref(), ShapeObject::Chart(_) | ShapeObject::Ole(_)) => {
            Some(&mut shape.drawing_mut()?.text_box.as_mut()?.paragraphs)
        }
        _ => None,
    }
}

/// The paragraphs of a 머리말/꼬리말 or 각주/미주 control.
fn attached_paragraphs(control: &Control) -> Option<&Vec<Paragraph>> {
    match control {
        Control::Header(story) => Some(&story.paragraphs),
        Control::Footer(story) => Some(&story.paragraphs),
        Control::Footnote(note) => Some(&note.paragraphs),
        Control::Endnote(note) => Some(&note.paragraphs),
        _ => None,
    }
}

fn attached_paragraphs_mut(control: &mut Control) -> Option<&mut Vec<Paragraph>> {
    match control {
        Control::Header(story) => Some(&mut story.paragraphs),
        Control::Footer(story) => Some(&mut story.paragraphs),
        Control::Footnote(note) => Some(&mut note.paragraphs),
        Control::Endnote(note) => Some(&mut note.paragraphs),
        _ => None,
    }
}

pub(super) fn place_paragraph<'a>(core: &'a DocumentCore, place: &Place) -> Option<&'a Paragraph> {
    let mut paragraph = body_paragraph(core, place.anchor())?;
    match place {
        Place::Body(_) => {}
        Place::Story { path, .. } => {
            for &(control, cell, index) in path {
                paragraph = story_paragraphs(paragraph.controls.get(control)?, cell)?.get(index)?;
            }
        }
        Place::Attached { control, paragraph: index, .. } => {
            paragraph = attached_paragraphs(paragraph.controls.get(*control)?)?.get(*index)?;
        }
    }
    Some(paragraph)
}

pub(super) fn place_paragraph_mut<'a>(core: &'a mut DocumentCore, place: &Place) -> Option<&'a mut Paragraph> {
    let anchor = place.anchor();
    let mut paragraph = core.document_mut().sections.get_mut(anchor.section)?.paragraphs.get_mut(anchor.paragraph)?;
    match place {
        Place::Body(_) => {}
        Place::Story { path, .. } => {
            for &(control, cell, index) in path {
                paragraph = story_paragraphs_mut(paragraph.controls.get_mut(control)?, cell)?.get_mut(index)?;
            }
        }
        Place::Attached { control, paragraph: index, .. } => {
            paragraph = attached_paragraphs_mut(paragraph.controls.get_mut(*control)?)?.get_mut(*index)?;
        }
    }
    Some(paragraph)
}

/// A paragraph's new text, the first changed character and every character's shape.
struct Planned {
    place: Place,
    text: String,
    first: usize,
    shapes: Vec<u32>,
}

/// Lists `bytes` of the paragraph at `place` (all of it when None), then every paragraph of the
/// tables, text boxes, 머리말/꼬리말 and 각주/미주 the block holds, as Hangul converts them with the
/// block (12-15) and asks for their Hanja (12-16). A control sits before the character at its
/// position; `past_end` says the block goes on past the paragraph, so a control at its end is
/// inside the block too. With `inline`, the paragraph is listed in pieces cut at those controls
/// and each control's paragraphs come where it stands, the order Hangul asks in (12-16: 李[각주
/// 老國]樂 asks 李, 老, 樂); a piece may be empty. `block_start` says the block starts in this
/// paragraph.
fn walk_story(
    core: &DocumentCore, place: Place, bytes: Option<Range<usize>>, past_end: bool, block_start: bool, inline: bool,
    out: &mut Vec<(Place, Range<usize>)>,
) -> Result<(), EditDocumentError> {
    let paragraph = place_paragraph(core, &place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let past_end = past_end || bytes.is_none();
    let bytes = bytes.unwrap_or(0..paragraph.text.len());
    let (Some(before), Some(selected)) = (paragraph.text.get(..bytes.start), paragraph.text.get(bytes.clone())) else {
        return Err(EditDocumentError::InvalidRange);
    };
    let offset = before.chars().count();
    let (first, last) = (offset, offset + selected.chars().count());
    // A block that takes the paragraph's text to its end holds the controls there too (a file can
    // keep every control of a paragraph after its text).
    let to_end = first < last && bytes.end == paragraph.text.len();
    // Each control's byte offset and the story paragraphs it holds.
    let mut inner: Vec<(usize, Vec<Place>)> = Vec::new();
    let offsets = control_bytes(paragraph);
    for (control, ((owner, at), byte)) in paragraph.controls.iter().zip(paragraph.control_text_positions()).zip(offsets).enumerate() {
        if at < first || (at >= last && !past_end && !(to_end && at == last)) || matches!(place, Place::Attached { .. }) {
            continue;
        }
        // A 머리말/꼬리말 where the block starts stays outside it: Hangul's block from the start of
        // the document left one there, and took one at the start of a later paragraph (12-16).
        if block_start && at == first && matches!(owner, Control::Header(_) | Control::Footer(_)) {
            continue;
        }
        let mut stories = Vec::new();
        if let (Place::Body(anchor), Some(paragraphs)) = (&place, attached_paragraphs(owner)) {
            let anchor = *anchor;
            stories.extend((0..paragraphs.len()).map(|paragraph| Place::Attached { anchor, control, paragraph }));
        } else {
            let cells = match owner {
                Control::Table(table) => table.cells.len(),
                _ => usize::from(story_paragraphs(owner, 0).is_some()),
            };
            for cell in 0..cells {
                let count = story_paragraphs(owner, cell).map_or(0, Vec::len);
                stories.extend((0..count).map(|index| place.child((control, cell, index))));
            }
        }
        if !stories.is_empty() {
            inner.push((byte, stories));
        }
    }
    let mut from = bytes.start;
    if !inline {
        out.push((place.clone(), bytes.clone()));
        from = bytes.end;
    }
    for (byte, stories) in inner {
        let cut = byte.clamp(from, bytes.end);
        if cut > from {
            out.push((place.clone(), from..cut));
            from = cut;
        }
        for story in stories {
            walk_story(core, story, None, true, false, inline, out)?;
        }
    }
    if inline {
        out.push((place, from..bytes.end));
    }
    Ok(())
}

/// Plans `bytes` of the one paragraph at `place`.
fn plan_paragraph(
    core: &DocumentCore, place: Place, bytes: Range<usize>, conversion: CharacterConversion, planned: &mut Vec<Planned>,
) -> Result<(), EditDocumentError> {
    let paragraph = place_paragraph(core, &place).ok_or(EditDocumentError::ParagraphNotFound)?;
    let (Some(before), Some(selected)) = (paragraph.text.get(..bytes.start), paragraph.text.get(bytes.clone())) else {
        return Err(EditDocumentError::InvalidRange);
    };
    let offset = before.chars().count();
    let old: Vec<char> = selected.chars().collect();
    let new = convert_characters(&old, conversion);
    if new != old {
        if new.iter().zip(&old).any(|(a, b)| a.len_utf16() != b.len_utf16()) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let shapes = preservation::character_shapes(paragraph).ok_or(EditDocumentError::UnsupportedContent)?;
        let mut text = before.to_owned();
        text.extend(new.iter());
        text.push_str(&paragraph.text[bytes.end..]);
        // The text keeps its UTF-16 length, so every shape run keeps its start. Setting the first
        // changed character's own shape again lays the paragraph out with the new text.
        let first = offset + new.iter().zip(&old).position(|(a, b)| a != b).unwrap_or(0);
        planned.push(Planned { place, text, first, shapes });
    }
    Ok(())
}

/// Every paragraph of `cells` (indices) of the table `control` under the paragraph at `holder`.
fn walk_cells(
    core: &DocumentCore, holder: &Place, control: usize, cells: impl Iterator<Item = usize>, inline: bool, out: &mut Vec<(Place, Range<usize>)>,
) -> Result<(), EditDocumentError> {
    let host = place_paragraph(core, holder).ok_or(EditDocumentError::ParagraphNotFound)?;
    let Some(Control::Table(table)) = host.controls.get(control) else { return Err(EditDocumentError::ParagraphNotFound) };
    for cell in cells {
        let count = table.cells.get(cell).ok_or(EditDocumentError::ParagraphNotFound)?.paragraphs.len();
        for paragraph in 0..count {
            walk_story(core, holder.child((control, cell, paragraph)), None, true, false, inline, out)?;
        }
    }
    Ok(())
}

/// The byte offsets of a paragraph's controls.
fn control_bytes(paragraph: &Paragraph) -> Vec<usize> {
    paragraph.control_text_positions().into_iter().map(|position| {
        paragraph.text.char_indices().map(|(byte, _)| byte).chain(std::iter::once(paragraph.text.len()))
            .nth(position).unwrap_or(paragraph.text.len())
    }).collect()
}

/// Where a run of Hanja ends for 漢字(한글): before each control and at each field's end. Hangul
/// 2024 (12-18) gave 大韓[民國]人 with the 누름틀 as 大韓(대한)[民國(민국)]人(인): the 누름틀's end
/// cuts the word as its start does.
fn conversion_breaks(paragraph: &Paragraph) -> Vec<usize> {
    let mut breaks = control_bytes(paragraph);
    let starts: Vec<usize> = paragraph.text.char_indices().map(|(byte, _)| byte).chain(std::iter::once(paragraph.text.len())).collect();
    for range in &paragraph.field_ranges {
        breaks.push(starts.get(range.end_char_idx).copied().unwrap_or(paragraph.text.len()));
    }
    breaks
}

/// The cells of `table` an F5 block between two (row, column) corners touches, merged ones
/// included.
pub(super) fn block_cells(table: &Table, first: (u16, u16), last: (u16, u16)) -> Result<Vec<usize>, EditDocumentError> {
    let rows = first.0.min(last.0)..=first.0.max(last.0);
    let columns = first.1.min(last.1)..=first.1.max(last.1);
    if *rows.end() >= table.row_count || *columns.end() >= table.col_count {
        return Err(EditDocumentError::InvalidRange);
    }
    let overlaps = |start: u16, span: u16, range: &std::ops::RangeInclusive<u16>| {
        start <= *range.end() && start + span.max(1) > *range.start()
    };
    Ok(table.cells.iter().enumerate()
        .filter(|(_, cell)| overlaps(cell.row, cell.row_span, &rows) && overlaps(cell.col, cell.col_span, &columns))
        .map(|(index, _)| index).collect())
}

/// The paragraph a nested cell address names, as a place, with no limits on what the cells hold
/// (글자 바꾸기 changes characters in place).
pub(super) fn nested_place(core: &DocumentCore, address: &crate::NestedCellAddress) -> Result<Place, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let mut place = Place::Body(address.anchor);
    for step in &address.path {
        let host = place_paragraph(core, &place).ok_or(missing)?;
        let Some(Control::Table(table)) = host.controls.get(step.control) else { return Err(missing) };
        cell_origin(table, step.row, step.column).ok_or(missing)?;
        let cell = table.cell_index_at(step.row, step.column).ok_or(missing)?;
        table.cells[cell].paragraphs.get(step.paragraph).ok_or(missing)?;
        place = place.child((step.control, cell, step.paragraph));
    }
    Ok(place)
}

/// Lays a 머리말/꼬리말 or 각주/미주 paragraph out again after its text changed in place: an
/// empty insertion at `at` makes the engine reflow it.
pub(super) fn relayout_attached(
    core: &mut DocumentCore, anchor: BodyParagraph, control: usize, paragraph: usize, at: usize,
) -> Result<String, ::rhwp::error::HwpError> {
    let story = body_paragraph(core, anchor).and_then(|host| host.controls.get(control)).map(|owner| match owner {
        Control::Header(story) => Some((true, story.apply_to)),
        Control::Footer(story) => Some((false, story.apply_to)),
        _ => None,
    });
    match story {
        Some(Some((header, apply_to))) => {
            let marker = match apply_to {
                ::rhwp::model::header_footer::HeaderFooterApply::Both => 0,
                ::rhwp::model::header_footer::HeaderFooterApply::Even => 1,
                ::rhwp::model::header_footer::HeaderFooterApply::Odd => 2,
            };
            core.replace_range_in_header_footer_native(anchor.section, header, marker, paragraph, at, paragraph, at, "")
        }
        _ => core.insert_text_in_footnote_native(anchor.section, anchor.paragraph, control, paragraph, at, ""),
    }
}

impl EngineDocument {
    /// 글자 바꾸기 between `start` and `end` in the body (Hangul 2024 converts a block across
    /// sections too, 12-16). Each character keeps its shape; controls and fields stay where they
    /// are since the text keeps its length. As in Hangul, the tables (nested ones too) and text
    /// boxes inside the block are converted whole.
    pub(super) fn convert_characters(
        &mut self, start: TextPosition, end: TextPosition, conversion: CharacterConversion,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (anchor, places) = self.scope_places(&crate::ConversionScope::Body { start, end }, false)?;
        let mut planned = Vec::new();
        for (place, bytes) in places {
            plan_paragraph(&self.core, place, bytes, conversion, &mut planned)?;
        }
        self.apply_conversion(anchor, planned)
    }

    /// The paragraphs a block reaches in text order, with the body paragraph an unchanged edit
    /// reports.
    fn scope_places(&self, scope: &crate::ConversionScope, inline: bool) -> Result<(BodyParagraph, Vec<(Place, Range<usize>)>), EditDocumentError> {
        let mut out = Vec::new();
        let anchor = match scope {
            crate::ConversionScope::Body { start, end } => {
                let (start, end) = (*start, *end);
                if (start.paragraph.section, start.paragraph.paragraph, start.byte) >= (end.paragraph.section, end.paragraph.paragraph, end.byte) {
                    return Err(EditDocumentError::InvalidRange);
                }
                let sections = &self.core.document().sections;
                for section in start.paragraph.section..=end.paragraph.section {
                    let count = sections.get(section).ok_or(EditDocumentError::ParagraphNotFound)?.paragraphs.len();
                    let first = if section == start.paragraph.section { start.paragraph.paragraph } else { 0 };
                    let last = if section == end.paragraph.section { end.paragraph.paragraph } else { count.saturating_sub(1) };
                    for index in first..=last {
                        let target = BodyParagraph { section, paragraph: index };
                        let paragraph = body_paragraph(&self.core, target).ok_or(EditDocumentError::ParagraphNotFound)?;
                        let from = if target == start.paragraph { start.byte } else { 0 };
                        let to = if target == end.paragraph { end.byte } else { paragraph.text.len() };
                        walk_story(&self.core, Place::Body(target), Some(from..to), target != end.paragraph, target == start.paragraph, inline, &mut out)?;
                    }
                }
                start.paragraph
            }
            crate::ConversionScope::Cell(span) => self.cell_places(span.clone(), inline, &mut out)?,
        };
        Ok((anchor, out))
    }

    /// [`crate::Document::conversion_paragraphs`].
    pub(crate) fn conversion_paragraphs(&self, scope: &crate::ConversionScope) -> Result<Vec<crate::ConversionParagraph>, EditDocumentError> {
        let (_, places) = self.scope_places(scope, true)?;
        places.into_iter().map(|(place, bytes)| {
            let paragraph = place_paragraph(&self.core, &place).ok_or(EditDocumentError::ParagraphNotFound)?;
            Ok(crate::ConversionParagraph { text: paragraph.text.clone(), breaks: conversion_breaks(paragraph), place, bytes })
        }).collect()
    }

    /// 글자 바꾸기 in a table: a block in one cell paragraph, or an F5 cell block, whose cells
    /// change in all their paragraphs, in a body table or one nested in a cell, as Hangul does.
    pub(super) fn convert_cell_characters(
        &mut self, span: crate::CellConversionSpan, conversion: CharacterConversion,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (anchor, places) = self.scope_places(&crate::ConversionScope::Cell(span), false)?;
        let mut planned = Vec::new();
        for (place, bytes) in places {
            plan_paragraph(&self.core, place, bytes, conversion, &mut planned)?;
        }
        self.apply_conversion(anchor, planned)
    }

    /// The paragraphs a block in a table reaches, in text order; returns the table's anchor.
    fn cell_places(&self, span: crate::CellConversionSpan, inline: bool, out: &mut Vec<(Place, Range<usize>)>) -> Result<BodyParagraph, EditDocumentError> {
        let missing = EditDocumentError::ParagraphNotFound;
        let anchor = match span {
            crate::CellConversionSpan::Text(range) => {
                if range.bytes.is_empty() {
                    return Err(EditDocumentError::InvalidRange);
                }
                let target = range.paragraph;
                let source = body_table(&self.core, target.table).ok_or(missing)?;
                cell_origin(source, target.row, target.column).ok_or(missing)?;
                let cell = source.cell_index_at(target.row, target.column).ok_or(missing)?;
                let place = Place::Body(target.table.anchor).child((target.table.control, cell, target.paragraph));
                walk_story(&self.core, place, Some(range.bytes), false, false, inline, out)?;
                target.table.anchor
            }
            crate::CellConversionSpan::Paragraphs { start, end } => {
                let (first, last) = (start.paragraph, end.paragraph);
                if (first.table, first.row, first.column) != (last.table, last.row, last.column)
                    || (first.paragraph, start.byte) >= (last.paragraph, end.byte)
                {
                    return Err(EditDocumentError::InvalidRange);
                }
                let source = body_table(&self.core, first.table).ok_or(missing)?;
                cell_origin(source, first.row, first.column).ok_or(missing)?;
                let cell = source.cell_index_at(first.row, first.column).ok_or(missing)?;
                for index in first.paragraph..=last.paragraph {
                    let place = Place::Body(first.table.anchor).child((first.table.control, cell, index));
                    let length = place_paragraph(&self.core, &place).ok_or(missing)?.text.len();
                    let from = if index == first.paragraph { start.byte } else { 0 };
                    let to = if index == last.paragraph { end.byte } else { length };
                    walk_story(&self.core, place, Some(from..to), index != last.paragraph, false, inline, out)?;
                }
                first.table.anchor
            }
            crate::CellConversionSpan::Block { table, first, last } => {
                let source = body_table(&self.core, table).ok_or(missing)?;
                let cells = block_cells(source, first, last)?;
                walk_cells(&self.core, &Place::Body(table.anchor), table.control, cells.into_iter(), inline, out)?;
                table.anchor
            }
            crate::CellConversionSpan::NestedText(range) => {
                if range.bytes.is_empty() {
                    return Err(EditDocumentError::InvalidRange);
                }
                let place = nested_place(&self.core, &range.address)?;
                walk_story(&self.core, place, Some(range.bytes), false, false, inline, out)?;
                range.address.anchor
            }
            crate::CellConversionSpan::NestedBlock { cell, last } => {
                let (step, owners) = cell.path.split_last().ok_or(EditDocumentError::InvalidRange)?;
                if owners.is_empty() {
                    return Err(EditDocumentError::InvalidRange);
                }
                let holder = nested_place(&self.core, &crate::NestedCellAddress { anchor: cell.anchor, path: owners.to_vec() })?;
                let host = place_paragraph(&self.core, &holder).ok_or(missing)?;
                let Some(Control::Table(source)) = host.controls.get(step.control) else { return Err(missing) };
                let cells = block_cells(source, (step.row, step.column), last)?;
                walk_cells(&self.core, &holder, step.control, cells.into_iter(), inline, out)?;
                cell.anchor
            }
        };
        Ok(anchor)
    }

    /// Writes every planned paragraph (in document order) as one edit and checks the texts and
    /// shapes; `unchanged` is the paragraph reported when nothing changes.
    fn apply_conversion(&mut self, unchanged: BodyParagraph, planned: Vec<Planned>) -> Result<AppliedEdit, EditDocumentError> {
        let Some(first) = planned.first().map(|plan| plan.place.anchor()) else {
            return Ok(AppliedEdit { changed: false, affected_from: unchanged, insertion_end: None });
        };
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for plan in &planned {
                    let paragraph = place_paragraph_mut(core, &plan.place).ok_or(EditDocumentError::EditFailed)?;
                    paragraph.text.clone_from(&plan.text);
                    let (at, shape) = (plan.first, plan.shapes[plan.first]);
                    match &plan.place {
                        Place::Body(target) => core.set_char_shape_id_native(target.section, target.paragraph, at, at + 1, shape),
                        Place::Story { anchor, path } => core.set_char_shape_id_in_cell_by_path(
                            anchor.section, anchor.paragraph, path, at, at + 1, shape),
                        Place::Attached { anchor, control, paragraph } => relayout_attached(core, *anchor, *control, *paragraph, at),
                    }.map_err(|_| EditDocumentError::EditFailed)?;
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end.map(|_| ()))?;
            for plan in &planned {
                let actual = place_paragraph(core, &plan.place).ok_or(EditDocumentError::EditFailed)?;
                if actual.text != plan.text || preservation::character_shapes(actual).as_ref() != Some(&plan.shapes) {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }

    /// 글자 바꾸기 while editing a 머리말/꼬리말: `text` replaces the story's one paragraph
    /// character for character (the same count, each of the same UTF-16 length), and every
    /// character keeps its shape. Hangul converts a block in a header as one undo step (12-14).
    pub(crate) fn replace_header_footer_characters(
        &mut self, address: crate::HeaderFooterAddress, text: &str,
    ) -> Result<bool, crate::HeaderFooterError> {
        use crate::HeaderFooterError as Error;
        let paragraph = super::header_footer::plain_paragraph(&self.core, address)?;
        let (old, new): (Vec<char>, Vec<char>) = (paragraph.text.chars().collect(), text.chars().collect());
        if old.len() != new.len() || new.iter().zip(&old).any(|(a, b)| a.len_utf16() != b.len_utf16()) {
            return Err(Error::InvalidRange);
        }
        let Some(first) = new.iter().zip(&old).position(|(a, b)| a != b) else { return Ok(false) };
        let shapes = preservation::character_shapes(paragraph).ok_or(Error::UnsupportedContent)?;
        let place = Place::Attached { anchor: address.anchor, control: address.control, paragraph: 0 };
        let planned = vec![Planned { place, text: text.to_owned(), first, shapes }];
        self.apply_conversion(address.anchor, planned).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => Error::RecoveryFailed,
            _ => Error::UpdateFailed,
        })?;
        Ok(true)
    }

    /// 글자 바꾸기 while editing a 각주/미주 paragraph: `text` replaces its text character for
    /// character, and every character keeps its shape, as one undo step. Hangul converts a block
    /// in a note being edited like one in the body (12-16).
    pub(crate) fn replace_body_note_characters(
        &mut self, address: crate::BodyNoteAddress, text: &str,
    ) -> Result<bool, crate::BodyNoteError> {
        use crate::BodyNoteError as Error;
        let owner = body_paragraph(&self.core, address.anchor).ok_or(Error::BodyNotFound)?;
        let paragraphs = match (owner.controls.get(address.control), address.kind) {
            (Some(Control::Footnote(note)), crate::BodyNoteKind::Footnote) => &note.paragraphs,
            (Some(Control::Endnote(note)), crate::BodyNoteKind::Endnote) => &note.paragraphs,
            _ => return Err(Error::NoteNotFound),
        };
        let paragraph = paragraphs.get(address.paragraph).ok_or(Error::NoteNotFound)?;
        let (old, new): (Vec<char>, Vec<char>) = (paragraph.text.chars().collect(), text.chars().collect());
        if old.len() != new.len() || new.iter().zip(&old).any(|(a, b)| a.len_utf16() != b.len_utf16()) {
            return Err(Error::InvalidRange);
        }
        let Some(first) = new.iter().zip(&old).position(|(a, b)| a != b) else { return Ok(false) };
        let shapes = preservation::character_shapes(paragraph).ok_or(Error::UnsupportedContent)?;
        let place = Place::Attached { anchor: address.anchor, control: address.control, paragraph: address.paragraph };
        let planned = vec![Planned { place, text: text.to_owned(), first, shapes }];
        self.apply_conversion(address.anchor, planned).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => Error::RecoveryFailed,
            _ => Error::UpdateFailed,
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open_document, DocumentEdit, DocumentFormat};

    const SOURCE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-source.hwpx");
    const HANGUL_HWPX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-hangul.hwpx");
    const HANGUL_HWP: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-hangul.hwp");

    /// What Hangul 2024 did to paragraphs 1..=25 of the fixture (each the whole paragraph).
    fn plan() -> Vec<CharacterConversion> {
        use CharacterConversion::{Case, Kana, Width};
        let mut plan: Vec<CharacterConversion> = (0..6).map(Case).collect();
        plan.extend([Case(0), Case(1), Case(2)]);
        for full in [false, true] {
            plan.extend([1, 2, 4, 8, 16, 31, 7].map(|targets| Width { full, targets }));
        }
        plan.extend([Kana { katakana: true }, Kana { katakana: false }]);
        plan
    }

    fn texts_and_shapes(document: &crate::Document, count: usize) -> Vec<(String, Vec<u32>)> {
        (1..=count).map(|index| {
            let paragraph = body_paragraph(&document.inner.core, BodyParagraph { section: 0, paragraph: index }).unwrap();
            (paragraph.text.clone(), preservation::character_shapes(paragraph).unwrap())
        }).collect()
    }

    #[test]
    fn each_conversion_matches_what_hangul_saved() {
        let plan = plan();
        let mut document = open_document(SOURCE).unwrap();
        for (index, &conversion) in plan.iter().enumerate() {
            let paragraph = BodyParagraph { section: 0, paragraph: index + 1 };
            let end = document.paragraph_text(paragraph).unwrap().len();
            let applied = document.apply(DocumentEdit::ConvertCharacters {
                start: TextPosition { paragraph, byte: 0 }, end: TextPosition { paragraph, byte: end }, conversion,
            }).unwrap();
            assert!(applied.changed, "paragraph {} {conversion:?}", index + 1);
        }
        let ours = texts_and_shapes(&document, plan.len());
        let sources = texts_and_shapes(&open_document(SOURCE).unwrap(), plan.len());
        let mut failures = Vec::new();
        for (name, bytes) in [("HWPX", HANGUL_HWPX), ("HWP", HANGUL_HWP)] {
            let hangul = texts_and_shapes(&open_document(bytes).unwrap(), plan.len());
            for (index, (((text, shapes), (want_text, want_shapes)), (source, _))) in ours.iter().zip(&hangul).zip(&sources).enumerate() {
                let differences: Vec<String> = text.chars().zip(want_text.chars()).zip(source.chars())
                    .filter(|((a, b), _)| a != b)
                    .map(|((a, b), from)| format!("{:04X}>{:04X} (Hangul {:04X})", from as u32, a as u32, b as u32))
                    .take(40).collect();
                if !differences.is_empty() || text.chars().count() != want_text.chars().count() {
                    failures.push(format!("{name} paragraph {} {:?}: {}", index + 1, plan[index], differences.join(" ")));
                }
                if shapes != want_shapes {
                    failures.push(format!("{name} paragraph {} shapes", index + 1));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        // The converted document saves and opens with the same text in both formats.
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(texts_and_shapes(&reopened, plan.len()), ours, "{format:?}");
        }
    }

    #[test]
    fn a_selection_starts_a_word_and_a_sentence() {
        // Measured in Hangul on "hello wORLD. next one": (start, length, kind) -> result.
        let line: Vec<char> = "hello wORLD. next one".chars().collect();
        for (from, len, kind, want) in [
            (6, 9, 0, "hello WORLD. NExt one"), (6, 9, 2, "hello World. NExt one"), (6, 9, 3, "hello World. Next one"),
            (6, 9, 4, "hello WORLD. Next one"), (6, 9, 5, "hello World. Next one"),
            (2, 7, 3, "heLlo WorLD. next one"), (2, 7, 4, "heLlo wORLD. next one"), (2, 7, 5, "heLlo worLD. next one"),
            (14, 7, 3, "hello wORLD. nExt One"), (14, 7, 4, "hello wORLD. nExt one"),
            (8, 3, 2, "hello wOrld. next one"), (8, 3, 3, "hello wORld. next one"), (8, 3, 4, "hello wORLD. next one"),
        ] {
            let mut out = line.clone();
            out.splice(from..from + len, convert_case(&line[from..from + len], kind));
            assert_eq!(out.iter().collect::<String>(), want, "{from} {len} {kind}");
        }
    }

    #[test]
    fn a_partial_selection_keeps_shapes_and_converts_only_its_characters() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "hello wORLD. next one" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: 21 } }).unwrap();
        let second = BodyParagraph { section: 0, paragraph: 1 };
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: second, bytes: 0..0 }, replacement: "more words here" }).unwrap();
        // Hangul: from "xt one" to "more " with 단어 첫 글자만 대문자로 gives "neXt One | More words here".
        document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: first, byte: 15 }, end: TextPosition { paragraph: second, byte: 5 },
            conversion: CharacterConversion::Case(3),
        }).unwrap();
        assert_eq!(document.paragraph_text(first).unwrap(), "hello wORLD. neXt One");
        assert_eq!(document.paragraph_text(second).unwrap(), "More words here");
        let unchanged = document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: first, byte: 0 }, end: TextPosition { paragraph: first, byte: 5 },
            conversion: CharacterConversion::Kana { katakana: true },
        }).unwrap();
        assert!(!unchanged.changed);
        assert!(document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: second, byte: 3 }, end: TextPosition { paragraph: first, byte: 0 },
            conversion: CharacterConversion::Case(0),
        }).is_err());
    }

    /// "front abc", a 2×2 table (A1 "abc one" | "def two", B1 "ghi", A2 "jkl", B2 "mno") and
    /// "back abc", as the document Hangul was measured on (12-14).
    fn table_document() -> (crate::Document, crate::TableAddress, usize) {
        let at = |paragraph, byte| TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte };
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: at(0, 0).paragraph, bytes: 0..0 }, replacement: "front abc" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: at(0, 9) }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: at(1, 0) }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: at(2, 0).paragraph, bytes: 0..0 }, replacement: "back abc" }).unwrap();
        document.apply(DocumentEdit::InsertTable { at: at(1, 0), rows: 2, columns: 2 }).unwrap();
        let count = (0..).take_while(|&index| document.paragraph_text(at(index, 0).paragraph).is_ok()).count();
        let table = (0..count).flat_map(|index| document.tables_in_paragraph(at(index, 0).paragraph).unwrap()).next().unwrap();
        let cell = |row, column| crate::CellParagraph { table, row, column, paragraph: 0 };
        for (row, column, text) in [(0, 0, "abc onedef two"), (0, 1, "ghi"), (1, 0, "jkl"), (1, 1, "mno")] {
            document.replace_cell_text(crate::CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, text).unwrap();
        }
        let anchor = table.anchor;
        document.inner.core.split_paragraph_in_cell_native(anchor.section, anchor.paragraph, table.control, 0, 0, 7, None).unwrap();
        (document, table, count - 1)
    }

    fn table_texts(document: &crate::Document, table: crate::TableAddress) -> Vec<String> {
        let cell = |row, column, paragraph| crate::CellParagraph { table, row, column, paragraph };
        [cell(0, 0, 0), cell(0, 0, 1), cell(0, 1, 0), cell(1, 0, 0), cell(1, 1, 0)].into_iter()
            .map(|target| document.cell_paragraph_text(target).unwrap().to_owned()).collect()
    }

    #[test]
    fn hangul_converts_cell_blocks_and_tables_inside_a_body_block() {
        let upper = CharacterConversion::Case(0);
        let (source, table, last) = table_document();
        let body = |document: &crate::Document, index| document.paragraph_text(BodyParagraph { section: 0, paragraph: index }).unwrap().to_owned();
        assert_eq!(table_texts(&source, table), ["abc one", "def two", "ghi", "jkl", "mno"]);
        // Measured in Hangul 2024 (12-14): a block of "abc" in A1 changes only that.
        let mut document = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let a1 = crate::CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let applied = document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::Text(crate::CellTextRange { paragraph: a1, bytes: 0..3 }), conversion: upper,
        }).unwrap();
        assert!(applied.changed);
        assert_eq!(table_texts(&document, table), ["ABC one", "def two", "ghi", "jkl", "mno"]);
        // An F5 block over A1 and B1 changes every paragraph of both cells.
        let mut document = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::Block { table, first: (0, 1), last: (0, 0) }, conversion: upper,
        }).unwrap();
        assert_eq!(table_texts(&document, table), ["ABC ONE", "DEF TWO", "GHI", "jkl", "mno"]);
        // A body block over the table changes the text of all its cells.
        let mut document = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let end = body(&document, last).len();
        document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 },
            end: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: last }, byte: end }, conversion: upper,
        }).unwrap();
        assert_eq!(body(&document, 0), "FRONT ABC");
        assert_eq!(body(&document, last), "BACK ABC");
        assert_eq!(table_texts(&document, table), ["ABC ONE", "DEF TWO", "GHI", "JKL", "MNO"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(table_texts(&reopened, table), table_texts(&document, table), "{format:?}");
        }
        // A block that ends before the table leaves it.
        let mut document = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 },
            end: TextPosition { paragraph: table.anchor, byte: 0 }, conversion: upper,
        }).unwrap();
        assert_eq!(body(&document, 0), "FRONT ABC");
        assert_eq!(table_texts(&document, table), ["abc one", "def two", "ghi", "jkl", "mno"]);
        // Nothing to change, an empty range and a block outside the table.
        let unchanged = document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::Text(crate::CellTextRange { paragraph: a1, bytes: 0..3 }),
            conversion: CharacterConversion::Kana { katakana: true },
        }).unwrap();
        assert!(!unchanged.changed);
        assert!(document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::Text(crate::CellTextRange { paragraph: a1, bytes: 2..2 }), conversion: upper,
        }).is_err());
        assert!(document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::Block { table, first: (0, 0), last: (2, 0) }, conversion: upper,
        }).is_err());
    }

    #[test]
    fn hangul_own_pairs_for_quotes_corner_brackets_and_the_double_hyphen() {
        // Measured in Hangul 2024 (12-16): with 기호, ‘ ’ “ ” widen to U+A850..A853 (Phags-pa
        // letters) and those narrow back; 『 』 narrow to U+A854/A855 and those widen back.
        let quotes = ['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'];
        let phags = ['\u{A850}', '\u{A851}', '\u{A852}', '\u{A853}'];
        for (&quote, &letter) in quotes.iter().zip(&phags) {
            for targets in [WIDTH_SYMBOLS, 31] {
                assert_eq!(convert_width(quote, true, targets), letter);
                assert_eq!(convert_width(letter, false, targets), quote);
                assert_eq!(convert_width(quote, false, targets), quote);
                assert_eq!(convert_width(letter, true, targets), letter);
            }
            assert_eq!(convert_width(quote, true, WIDTH_LETTERS), quote);
        }
        for (corner, letter) in [('\u{300E}', '\u{A854}'), ('\u{300F}', '\u{A855}')] {
            assert_eq!(convert_width(corner, false, WIDTH_SYMBOLS), letter);
            assert_eq!(convert_width(letter, true, WIDTH_SYMBOLS), corner);
            assert_eq!(convert_width(corner, true, 31), corner);
            assert_eq!(convert_width(corner, false, WIDTH_LETTERS | WIDTH_KATAKANA), corner);
        }
        // ‚ ‛ „ ‟ and A856 stay; ゠ and the unassigned U+3040 change places in 일어 바꾸기.
        for ch in ['\u{201A}', '\u{201B}', '\u{201E}', '\u{201F}', '\u{A856}', '\u{A84F}'] {
            assert_eq!(convert_width(ch, true, 31), ch);
            assert_eq!(convert_width(ch, false, 31), ch);
        }
        assert_eq!(convert_kana('\u{30A0}', false), '\u{3040}');
        assert_eq!(convert_kana('\u{3040}', true), '\u{30A0}');
        assert_eq!(convert_kana('\u{30A0}', true), '\u{30A0}');
        assert_eq!(convert_kana('\u{309F}', true), '\u{309F}');
        assert_eq!(convert_kana('\u{30FF}', false), '\u{30FF}');
        let line: Vec<char> = "‘a’ 『b』 ゠".chars().collect();
        let wide: String = convert_characters(&line, CharacterConversion::Width { full: true, targets: 31 }).into_iter().collect();
        assert_eq!(wide, "\u{A850}ａ\u{A851}　『ｂ』　゠");
    }

    // A header "head **ab**c", "front abc", a 2×2 table whose A1 ("abc one") holds a 2×2 table
    // ("nest **one**", "nest two", "nest three", "nest four"), and "box [in **box** abc] back abc"
    // with a text box as a character, made in Hangul 2024 (12-15). Hangul then made all of it
    // upper case from one body block (stories), or "abc" of the header while editing it (header).
    const STORIES_SOURCE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-stories-source.hwpx");
    const STORIES_HWPX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-stories-hangul.hwpx");
    const STORIES_HWP: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-stories-hangul.hwp");
    const HEADER_HWPX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-header-hangul.hwpx");
    const HEADER_HWP: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/char-convert-header-hangul.hwp");

    /// Every paragraph's text and shapes, the body's and those of its tables, text boxes, headers,
    /// footers and notes, in document order.
    fn stories(document: &crate::Document) -> Vec<(String, Vec<u32>)> {
        fn collect(core: &DocumentCore, place: Place, out: &mut Vec<(String, Vec<u32>)>) {
            let paragraph = place_paragraph(core, &place).unwrap();
            out.push((paragraph.text.clone(), preservation::character_shapes(paragraph).unwrap_or_default()));
            if matches!(place, Place::Attached { .. }) {
                return;
            }
            for (control, owner) in paragraph.controls.iter().enumerate() {
                if let (Place::Body(anchor), Some(paragraphs)) = (&place, attached_paragraphs(owner)) {
                    for index in 0..paragraphs.len() {
                        collect(core, Place::Attached { anchor: *anchor, control, paragraph: index }, out);
                    }
                    continue;
                }
                let cells = match owner {
                    Control::Table(table) => table.cells.len(),
                    _ => usize::from(story_paragraphs(owner, 0).is_some()),
                };
                for cell in 0..cells {
                    for index in 0..story_paragraphs(owner, cell).map_or(0, Vec::len) {
                        collect(core, place.child((control, cell, index)), out);
                    }
                }
            }
        }
        let core = &document.inner.core;
        let mut out = Vec::new();
        for (section, source) in core.document().sections.iter().enumerate() {
            for paragraph in 0..source.paragraphs.len() {
                collect(core, Place::Body(BodyParagraph { section, paragraph }), &mut out);
            }
        }
        out
    }

    fn texts(stories: &[(String, Vec<u32>)]) -> Vec<&str> {
        stories.iter().map(|(text, _)| text.as_str()).filter(|text| !text.is_empty()).collect()
    }

    /// The outer table's anchor and control, and the address of the nested table's A1.
    fn nested_a1(document: &crate::Document) -> (crate::TableAddress, crate::NestedCellAddress) {
        let core = &document.inner.core;
        let (paragraph, control) = core.document().sections[0].paragraphs.iter().enumerate()
            .find_map(|(index, host)| host.controls.iter().position(|owner| matches!(owner, Control::Table(_))).map(|control| (index, control)))
            .unwrap();
        let anchor = BodyParagraph { section: 0, paragraph };
        let Control::Table(outer) = &body_paragraph(core, anchor).unwrap().controls[control] else { unreachable!() };
        let (holder, inner) = outer.cells[0].paragraphs.iter().enumerate()
            .find_map(|(index, host)| host.controls.iter().position(|owner| matches!(owner, Control::Table(_))).map(|inner| (index, inner)))
            .unwrap();
        let step = |control, paragraph| crate::CellPathStep { control, row: 0, column: 0, paragraph };
        (crate::TableAddress { anchor, control }, crate::NestedCellAddress { anchor, path: vec![step(control, holder), step(inner, 0)] })
    }

    fn compare_with_hangul(ours: &[(String, Vec<u32>)], files: [&[u8]; 2]) {
        for (bytes, name) in files.into_iter().zip(["HWPX", "HWP"]) {
            let hangul = stories(&open_document(bytes).unwrap());
            assert_eq!(texts(ours), texts(&hangul), "{name} texts");
            assert_eq!(ours, hangul.as_slice(), "{name} texts and shapes");
        }
    }

    #[test]
    fn a_body_block_converts_nested_tables_text_boxes_and_headers_like_hangul() {
        let source = open_document(STORIES_SOURCE).unwrap();
        let before = stories(&source);
        assert_eq!(texts(&before), [
            "front abc", "abc one", "nest one", "nest two", "nest three", "nest four", "ghi", "jkl", "mno",
            "box  back abc", "in box abc", "head abc",
        ]);
        let mut document = open_document(STORIES_SOURCE).unwrap();
        let count = document.inner.core.document().sections[0].paragraphs.len();
        let last = BodyParagraph { section: 0, paragraph: count - 1 };
        let end = document.paragraph_text(last).unwrap().len();
        let applied = document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 },
            end: TextPosition { paragraph: last, byte: end }, conversion: CharacterConversion::Case(0),
        }).unwrap();
        assert!(applied.changed);
        let ours = stories(&document);
        // Measured in Hangul 2024 (12-15): the header anchored in the block, the nested table and
        // the text box change with it, and every character keeps its shape (bold "ab", "one", "box").
        compare_with_hangul(&ours, [STORIES_HWPX, STORIES_HWP]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(stories(&reopened), ours, "{format:?}");
        }
        // A block that does not hold the header's control (in the last paragraph) leaves it.
        let mut document = open_document(STORIES_SOURCE).unwrap();
        document.apply(DocumentEdit::ConvertCharacters {
            start: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 },
            end: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 9 }, conversion: CharacterConversion::Case(0),
        }).unwrap();
        let after = stories(&document);
        assert_eq!((texts(&after)[0], texts(&after)[1], *texts(&after).last().unwrap()), ("FRONT ABC", "abc one", "head abc"));
    }

    #[test]
    fn blocks_in_nested_tables_convert_like_hangul() {
        let upper = CharacterConversion::Case(0);
        let (outer, a1) = nested_a1(&open_document(STORIES_SOURCE).unwrap());
        let nested = |document: &crate::Document| -> Vec<String> {
            ["abc one", "nest one", "nest two", "nest three", "nest four", "ghi"].iter()
                .map(|want| {
                    let all = stories(document);
                    let found = texts(&all).into_iter().find(|text| text.eq_ignore_ascii_case(want)).unwrap().to_owned();
                    found
                })
                .collect()
        };
        // Measured in Hangul 2024 (12-15): "nes" of the nested A1 gives "NESt one".
        let mut document = open_document(STORIES_SOURCE).unwrap();
        let range = crate::NestedCellRange { address: a1.clone(), bytes: 0..3 };
        assert!(document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::NestedText(range), conversion: upper,
        }).unwrap().changed);
        assert_eq!(nested(&document), ["abc one", "NESt one", "nest two", "nest three", "nest four", "ghi"]);
        // An F5 block over the nested A1 and B1 changes both cells.
        let mut document = open_document(STORIES_SOURCE).unwrap();
        document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::NestedBlock { cell: a1.clone(), last: (0, 1) }, conversion: upper,
        }).unwrap();
        assert_eq!(nested(&document), ["abc one", "NEST ONE", "NEST TWO", "nest three", "nest four", "ghi"]);
        let ours = stories(&document);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(stories(&open_document(&document.encode(format).unwrap()).unwrap()), ours, "{format:?}");
        }
        // An F5 block on the outer A1 changes the table in it too.
        let mut document = open_document(STORIES_SOURCE).unwrap();
        document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::Block { table: outer, first: (0, 0), last: (0, 0) }, conversion: upper,
        }).unwrap();
        assert_eq!(nested(&document), ["ABC ONE", "NEST ONE", "NEST TWO", "NEST THREE", "NEST FOUR", "ghi"]);
        // Bad spans: an empty block, a corner outside the nested table, a top-level address.
        assert!(document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::NestedText(crate::NestedCellRange { address: a1.clone(), bytes: 2..2 }), conversion: upper,
        }).is_err());
        assert!(document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::NestedBlock { cell: a1.clone(), last: (2, 0) }, conversion: upper,
        }).is_err());
        let top = crate::NestedCellAddress { anchor: a1.anchor, path: a1.path[..1].to_vec() };
        assert!(document.apply(DocumentEdit::ConvertCellCharacters {
            span: crate::CellConversionSpan::NestedBlock { cell: top, last: (0, 0) }, conversion: upper,
        }).is_err());
    }

    #[test]
    fn a_header_block_converts_like_hangul() {
        let mut document = open_document(STORIES_SOURCE).unwrap();
        let before = stories(&document);
        let [address] = document.section_header_footers(0).unwrap()[..] else { panic!("one header") };
        assert_eq!(document.header_footer_text(address).unwrap(), "head abc");
        // Measured in Hangul 2024 (12-15): "abc" of "head **ab**c" while editing the header.
        assert!(document.convert_header_footer_characters(address, 5..8, CharacterConversion::Case(0)).unwrap());
        let ours = stories(&document);
        compare_with_hangul(&ours, [HEADER_HWPX, HEADER_HWP]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(stories(&open_document(&document.encode(format).unwrap()).unwrap()), ours, "{format:?}");
        }
        let mut document = open_document(STORIES_SOURCE).unwrap();
        // Nothing to change, a text of another length and one with a wider character.
        assert!(!document.convert_header_footer_characters(address, 0..4, CharacterConversion::Kana { katakana: true }).unwrap());
        assert!(!document.replace_header_footer_characters(address, "head abc").unwrap());
        assert!(document.replace_header_footer_characters(address, "head ab").is_err());
        assert!(document.replace_header_footer_characters(address, "head ab\u{1F600}").is_err());
        assert!(document.convert_header_footer_characters(address, 5..9, CharacterConversion::Case(0)).is_err());
        // Typing over characters one for one keeps each one's shape too.
        assert!(document.replace_header_footer_characters(address, "HEAD xyz").unwrap());
        let after = stories(&document);
        let header = |all: &[(String, Vec<u32>)]| all.iter().find(|(text, _)| text.eq_ignore_ascii_case("head abc") || text == "HEAD xyz").cloned().unwrap();
        assert_eq!(header(&after).1, header(&before).1);
    }

    /// Hangul 2024 converts a block in a 각주 being edited (12-16); Jueony's note box gives the
    /// converted text back, which replaces the note's characters one for one.
    #[test]
    fn a_note_block_converts_one_for_one_and_keeps_shapes() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: body, bytes: 0..0 }, replacement: "body" }).unwrap();
        // A note is edited in a document that was read (its section can be written again).
        let mut document = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let address = document.add_body_note(TextPosition { paragraph: body, byte: 4 }, crate::BodyNoteKind::Footnote).unwrap();
        // Text goes after the note's number (the new note's own text stays before it).
        let prefix = document.body_note_text(address).unwrap().to_owned();
        let end = prefix.len();
        document.replace_body_note_text(address, end..end, "note abc \u{2018}q\u{2019}").unwrap();
        let shapes = |document: &crate::Document| {
            let place = Place::Attached { anchor: address.anchor, control: address.control, paragraph: address.paragraph };
            preservation::character_shapes(place_paragraph(&document.inner.core, &place).unwrap()).unwrap()
        };
        let before = shapes(&document);
        let block: String = convert_characters(&"note abc \u{2018}q\u{2019}".chars().collect::<Vec<_>>(),
            CharacterConversion::Width { full: true, targets: 31 }).into_iter().collect();
        assert_eq!(block, "ｎｏｔｅ　ａｂｃ　\u{A850}ｑ\u{A851}");
        let converted = format!("{prefix}{block}");
        assert!(document.replace_body_note_characters(address, &converted).unwrap());
        assert_eq!(document.body_note_text(address).unwrap(), converted);
        assert_eq!(shapes(&document), before);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_note_text(address).unwrap(), converted, "{format:?}");
        }
        // Nothing to change, another length, a wider character and a missing note.
        assert!(!document.replace_body_note_characters(address, &converted).unwrap());
        assert!(document.replace_body_note_characters(address, "short").is_err());
        let wide = format!("{}\u{1F600}", converted.chars().skip(1).collect::<String>());
        assert!(document.replace_body_note_characters(address, &wide).is_err());
        let endnote = crate::BodyNoteAddress { kind: crate::BodyNoteKind::Endnote, ..address };
        assert_eq!(document.replace_body_note_characters(endnote, &converted), Err(crate::BodyNoteError::NoteNotFound));
    }

    /// 한글로 바꾸기 (measured in Hangul 2024 on 12-16) asks for the Hanja of a whole-document
    /// block in text order — the body's text, then the cells (nested tables too), text boxes and
    /// 머리말 its paragraphs hold — and changes all of them, readings in brackets included, in one
    /// undo step. The listed paragraphs come in that order, and one edit changes them all.
    #[test]
    fn a_block_lists_its_stories_in_text_order_and_changes_them_in_one_edit() {
        let source = open_document(STORIES_SOURCE).unwrap();
        let count = source.inner.core.document().sections[0].paragraphs.len();
        let last = BodyParagraph { section: 0, paragraph: count - 1 };
        let whole = crate::ConversionScope::Body {
            start: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 },
            end: TextPosition { paragraph: last, byte: source.paragraph_text(last).unwrap().len() },
        };
        let listed = source.conversion_paragraphs(&whole).unwrap();
        // Each paragraph comes in pieces cut at its controls; in the order they first come, the
        // paragraphs are the document's.
        let mut seen: Vec<&crate::ConversionPlace> = Vec::new();
        for paragraph in &listed {
            if !seen.contains(&&paragraph.place) {
                seen.push(&paragraph.place);
            }
        }
        let text_of = |place: &crate::ConversionPlace| listed.iter().find(|paragraph| &paragraph.place == place).unwrap().text.as_str();
        let listed_texts: Vec<&str> = seen.iter().map(|place| text_of(place)).filter(|text| !text.is_empty()).collect();
        assert_eq!(listed_texts, texts(&stories(&source)));
        let pieces: Vec<&str> = listed.iter().map(|paragraph| &paragraph.text[paragraph.bytes.clone()]).filter(|text| !text.is_empty()).collect();
        let at = |piece: &str| pieces.iter().position(|text| *text == piece).unwrap_or_else(|| panic!("{piece:?} in {pieces:?}"));
        assert!(at("box  back abc") < at("in box abc") && at("in box abc") < at("head abc"), "{pieces:?}");
        assert!(at("front abc") < at("abc one") && at("abc one") < at("nest one"), "{pieces:?}");
        // Hangul keeps the text box and header after the last paragraph's text: both offsets are breaks there.
        let box_line = listed.iter().find(|paragraph| paragraph.text == "box  back abc").unwrap();
        assert_eq!(box_line.breaks, [13, 13]);
        // Every "abc" gets a reading in brackets after it and "nest" becomes "NEST", everywhere.
        let mut replacements = Vec::new();
        for paragraph in &listed {
            let inside = |at: usize, len: usize| paragraph.bytes.start <= at && at + len <= paragraph.bytes.end;
            for (at, _) in paragraph.text.match_indices("abc").filter(|(at, _)| inside(*at, 3)) {
                replacements.push(crate::StoryCharacterReplacement { place: paragraph.place.clone(), bytes: at + 3..at + 3, text: "(에이)".into() });
            }
            for (at, _) in paragraph.text.match_indices("nest").filter(|(at, _)| inside(*at, 4)) {
                replacements.push(crate::StoryCharacterReplacement { place: paragraph.place.clone(), bytes: at..at + 4, text: "NEST".into() });
            }
        }
        let mut document = open_document(STORIES_SOURCE).unwrap();
        let before = stories(&document);
        assert!(document.apply(DocumentEdit::ReplaceStoryCharacters { replacements: &replacements }).unwrap().changed);
        let after = stories(&document);
        let want: Vec<String> = texts(&before).iter().map(|text| text.replace("abc", "abc(에이)").replace("nest", "NEST")).collect();
        assert_eq!(texts(&after), want);
        // The brackets take the shape of the character before them; the others keep theirs.
        for ((old_text, old_shapes), (new_text, new_shapes)) in before.iter().zip(&after) {
            let mut expected = Vec::new();
            for (index, ch) in old_text.chars().enumerate() {
                expected.push(old_shapes[index]);
                let end = old_text.char_indices().nth(index).map(|(byte, _)| byte + ch.len_utf8()).unwrap();
                if old_text[..end].ends_with("abc") {
                    expected.extend(std::iter::repeat_n(old_shapes[index], 4));
                }
            }
            assert_eq!(new_shapes, &expected, "{old_text} -> {new_text}");
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(stories(&open_document(&document.encode(format).unwrap()).unwrap()), after, "{format:?}");
        }
        // An F5 block on the outer A1 lists the cell and the table nested in it.
        let (outer, _) = nested_a1(&source);
        let block = crate::ConversionScope::Cell(crate::CellConversionSpan::Block { table: outer, first: (0, 0), last: (0, 0) });
        let cell_texts: Vec<String> = source.conversion_paragraphs(&block).unwrap().into_iter()
            .map(|paragraph| paragraph.text[paragraph.bytes].to_owned()).filter(|text| !text.is_empty()).collect();
        assert_eq!(cell_texts, ["abc one", "nest one", "nest two", "nest three", "nest four"]);
        // Overlapping changes in one paragraph have no single meaning.
        let first = listed.iter().find(|paragraph| paragraph.text == "nest one").unwrap();
        let overlapping = [
            crate::StoryCharacterReplacement { place: first.place.clone(), bytes: 0..4, text: "NEST".into() },
            crate::StoryCharacterReplacement { place: first.place.clone(), bytes: 2..6, text: "x".into() },
        ];
        assert!(document.apply(DocumentEdit::ReplaceStoryCharacters { replacements: &overlapping }).is_err());
    }

    /// Hangul 2024 converts a block that crosses a section break (12-16: 李韓 | 老國 in two
    /// sections became 리한 | 노국 in one undo step); Jueony lists and converts both sections.
    #[test]
    fn a_block_across_sections_converts_both() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: first, bytes: 0..0 }, replacement: "李韓 ab老國 cd" }).unwrap();
        document.insert_section_break(TextPosition { paragraph: first, byte: "李韓 ab".len() }).unwrap();
        let second = BodyParagraph { section: 1, paragraph: 0 };
        assert_eq!(document.paragraph_text(second).unwrap(), "老國 cd");
        let scope = crate::ConversionScope::Body {
            start: TextPosition { paragraph: first, byte: 0 }, end: TextPosition { paragraph: second, byte: "老國 cd".len() },
        };
        let listed = document.conversion_paragraphs(&scope).unwrap();
        let places: Vec<(crate::ConversionPlace, &str)> = listed.iter().map(|paragraph| (paragraph.place.clone(), paragraph.text.as_str())).collect();
        assert_eq!(places, [(crate::ConversionPlace::Body(first), "李韓 ab"), (crate::ConversionPlace::Body(second), "老國 cd")]);
        let replacements: Vec<crate::StoryCharacterReplacement> = listed.iter().flat_map(|paragraph| {
            paragraph.text.char_indices().filter_map(|(at, ch)| {
                let reading = match ch { '李' => "리", '韓' => "한", '老' => "노", '國' => "국", _ => return None };
                Some(crate::StoryCharacterReplacement { place: paragraph.place.clone(), bytes: at..at + ch.len_utf8(), text: reading.into() })
            }).collect::<Vec<_>>()
        }).collect();
        assert!(document.apply(DocumentEdit::ReplaceStoryCharacters { replacements: &replacements }).unwrap().changed);
        assert_eq!((document.paragraph_text(first).unwrap(), document.paragraph_text(second).unwrap()), ("리한 ab", "노국 cd"));
        // 글자 바꾸기 crosses the break the same way.
        document.apply(DocumentEdit::ConvertCharacters { start: TextPosition { paragraph: first, byte: 0 }, end: scope_end(&scope), conversion: CharacterConversion::Case(0) }).unwrap();
        assert_eq!((document.paragraph_text(first).unwrap(), document.paragraph_text(second).unwrap()), ("리한 AB", "노국 CD"));
    }

    /// Hangul 2024 (12-18) gave 앞 大韓[民國]人 뒤, with 民國 in a 누름틀, as
    /// 앞 大韓(대한)[民國(민국)]人(인) 뒤 in 漢字(한글): the 누름틀's end cuts the Hanja word as its
    /// start does. The listed paragraph breaks at both ends, and brackets put there land where
    /// Hangul's did, the middle one inside the 누름틀.
    #[test]
    fn a_field_end_breaks_a_hanja_word_like_hangul() {
        const FIELD_SOURCE: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/hanja-hangul-field-end-source.hwpx");
        const FIELD_HANGUL: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/hanja-hangul-field-end-hangul.hwpx");
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let state = |document: &crate::Document| {
            let paragraph = body_paragraph(&document.inner.core, first).unwrap();
            let fields: Vec<(usize, usize)> = paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).collect();
            (paragraph.text.clone(), fields)
        };
        let mut document = open_document(FIELD_SOURCE).unwrap();
        let text = document.paragraph_text(first).unwrap();
        assert_eq!(text, "앞 大韓民國人 뒤");
        let scope = crate::ConversionScope::Body {
            start: TextPosition { paragraph: first, byte: 0 }, end: TextPosition { paragraph: first, byte: text.len() },
        };
        let listed = document.conversion_paragraphs(&scope).unwrap();
        let (start, end) = (text.find('民').unwrap(), text.find('人').unwrap());
        assert!(listed.iter().all(|paragraph| paragraph.breaks.contains(&start) && paragraph.breaks.contains(&end)), "{listed:?}");
        let place = crate::ConversionPlace::Body(first);
        let bracket = |at: usize, text: &str| crate::StoryCharacterReplacement { place: place.clone(), bytes: at..at, text: text.into() };
        let replacements = [bracket(start, "(대한)"), bracket(end, "(민국)"), bracket(text.find(" 뒤").unwrap(), "(인)")];
        assert!(document.apply(DocumentEdit::ReplaceStoryCharacters { replacements: &replacements }).unwrap().changed);
        assert_eq!(state(&document), state(&open_document(FIELD_HANGUL).unwrap()));
        assert_eq!(document.paragraph_text(first).unwrap(), "앞 大韓(대한)民國(민국)人(인) 뒤");
    }

    /// Hangul 2024 converts a block across the paragraphs of one cell (12-14) in one undo step
    /// (12-17: 韓國 | 大學 across A1's two paragraphs became 한국 | 대학, one 되돌리기 brought both
    /// back). The block lists the rest of the first paragraph and the start of the last, and both
    /// 글자 바꾸기 and one story edit change just those parts.
    #[test]
    fn a_block_across_cell_paragraphs_converts_its_part_of_each() {
        let (source, table, _) = table_document();
        let at = |paragraph, byte| crate::CellTextPosition { paragraph: crate::CellParagraph { table, row: 0, column: 0, paragraph }, byte };
        let span = crate::CellConversionSpan::Paragraphs { start: at(0, 4), end: at(1, 3) };
        let listed = source.conversion_paragraphs(&crate::ConversionScope::Cell(span.clone())).unwrap();
        let pieces: Vec<&str> = listed.iter().map(|paragraph| &paragraph.text[paragraph.bytes.clone()]).collect();
        assert_eq!(pieces, ["one", "def"]);
        let mut document = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let applied = document.apply(DocumentEdit::ConvertCellCharacters { span: span.clone(), conversion: CharacterConversion::Case(0) }).unwrap();
        assert!(applied.changed);
        assert_eq!(table_texts(&document, table), ["abc ONE", "DEF two", "ghi", "jkl", "mno"]);
        // One edit changes both paragraphs, a reading in brackets included.
        let replacements: Vec<crate::StoryCharacterReplacement> = listed.iter().map(|paragraph| crate::StoryCharacterReplacement {
            place: paragraph.place.clone(), bytes: paragraph.bytes.clone(), text: format!("{}(가)", &paragraph.text[paragraph.bytes.clone()]),
        }).collect();
        let mut document = open_document(&source.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert!(document.apply(DocumentEdit::ReplaceStoryCharacters { replacements: &replacements }).unwrap().changed);
        assert_eq!(table_texts(&document, table), ["abc one(가)", "def(가) two", "ghi", "jkl", "mno"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(table_texts(&open_document(&document.encode(format).unwrap()).unwrap(), table), table_texts(&document, table), "{format:?}");
        }
        // A reversed block, one with its ends in two cells and an empty one are refused.
        let other = crate::CellTextPosition { paragraph: crate::CellParagraph { table, row: 0, column: 1, paragraph: 0 }, byte: 1 };
        for (start, end) in [(at(1, 3), at(0, 4)), (at(0, 1), other), (at(1, 2), at(1, 2))] {
            let span = crate::CellConversionSpan::Paragraphs { start, end };
            assert!(source.conversion_paragraphs(&crate::ConversionScope::Cell(span)).is_err(), "{start:?} {end:?}");
        }
    }

    fn scope_end(scope: &crate::ConversionScope) -> TextPosition {
        let crate::ConversionScope::Body { end, .. } = scope else { unreachable!() };
        *end
    }
}
