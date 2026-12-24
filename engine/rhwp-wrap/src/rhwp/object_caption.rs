//! 캡션 on a body table, picture, equation or drawing object: its eight places, 캡션 없애기, 캡션
//! 번호 넣기 as a number that counts by itself, 크기, 개체와의 간격 and 여백 부분까지 너비 확대.
use super::table_caption_create::{CAPTION_FLAG, CAPTION_GAP, CAPTION_WIDTH, caption_slot, caption_slot_mut, numbering_kind};
use super::*;
use crate::{BodyObjectAddress, PageRange};
use ::rhwp::model::control::{AutoNumber, AutoNumberType};
use ::rhwp::model::paragraph::CharShapeRef;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::model::shape::{Caption, CaptionDirection, CaptionVertAlign, ObjectNumberingType};

/// The stream units a number takes past the one blank that stands for it in the text.
const NUMBER_ROOM: u32 = 7;

/// Where a caption stands and how: `place` is 0 위, 1 아래, 2–4 왼쪽 위·가운데·아래, 5–7 오른쪽
/// 위·가운데·아래; `width` the 크기 of a side caption.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaptionPlace {
    pub place: u8,
    pub width: u32,
    pub gap: i16,
    /// 여백 부분까지 너비 확대.
    pub wide: bool,
}

/// One change of an object's caption.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptionEdit {
    /// Makes a caption at the place, reading 표, 그림 or 수식 and its number, or moves the one there.
    Place(u8),
    /// The same with 크기, 간격 and 너비 확대.
    Setting(CaptionPlace),
    Remove,
    /// 캡션 번호 넣기: 표, 그림 or 수식 and its number at the start of a caption without one.
    Number,
    /// The whole of one caption paragraph as [`EngineDocument::caption_lines`] shows it.
    Line { paragraph: usize, text: String },
}

fn directions(place: u8) -> Option<(CaptionDirection, CaptionVertAlign)> {
    let align = |step: u8| match step {
        0 => CaptionVertAlign::Top,
        1 => CaptionVertAlign::Center,
        _ => CaptionVertAlign::Bottom,
    };
    Some(match place {
        0 => (CaptionDirection::Top, CaptionVertAlign::Top),
        1 => (CaptionDirection::Bottom, CaptionVertAlign::Top),
        2..=4 => (CaptionDirection::Left, align(place - 2)),
        5..=7 => (CaptionDirection::Right, align(place - 5)),
        _ => return None,
    })
}

fn place_of(caption: &Caption) -> CaptionPlace {
    let step = match caption.vert_align {
        CaptionVertAlign::Top => 0,
        CaptionVertAlign::Center => 1,
        CaptionVertAlign::Bottom => 2,
    };
    let place = match caption.direction {
        CaptionDirection::Top => 0,
        CaptionDirection::Bottom => 1,
        CaptionDirection::Left => 2 + step,
        CaptionDirection::Right => 5 + step,
    };
    CaptionPlace { place, width: caption.width, gap: caption.spacing, wide: caption.include_margin }
}

/// The word and number kind an object's captions count under; a table, picture or equation
/// numbered as none still counts as what it is when a number is asked for.
fn number_kind(control: &Control) -> Option<(&'static str, AutoNumberType)> {
    let (common, _) = caption_slot(control)?;
    Some(match numbering_kind(common) {
        ObjectNumberingType::Table => ("표", AutoNumberType::Table),
        ObjectNumberingType::Picture => ("그림", AutoNumberType::Picture),
        ObjectNumberingType::Equation => ("수식", AutoNumberType::Equation),
        ObjectNumberingType::None => match control {
            Control::Table(_) => ("표", AutoNumberType::Table),
            Control::Equation(_) => ("수식", AutoNumberType::Equation),
            _ => ("그림", AutoNumberType::Picture),
        },
    })
}

/// The character places of the blanks that stand for the paragraph's numbers, with each number's
/// place among the controls.
fn number_places(paragraph: &Paragraph) -> Vec<(usize, usize)> {
    let characters: Vec<char> = paragraph.text.chars().collect();
    let mut numbers = paragraph.controls.iter().enumerate()
        .filter(|(_, control)| matches!(control, Control::AutoNumber(_))).map(|(index, _)| index);
    let mut places = Vec::new();
    for (index, character) in characters.iter().enumerate() {
        let Some(&start) = paragraph.char_offsets.get(index) else { break };
        let end = paragraph.char_offsets.get(index + 1).copied().unwrap_or_else(|| paragraph.char_count.saturating_sub(1));
        if *character == ' ' && end.saturating_sub(start) >= 1 + NUMBER_ROOM {
            let Some(number) = numbers.next() else { break };
            places.push((index, number));
        }
    }
    places
}

/// Whether a caption paragraph holds nothing but text and numbers.
fn editable(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().all(|control| matches!(control, Control::AutoNumber(_)))
        && paragraph.field_ranges.is_empty() && paragraph.range_tags.is_empty() && paragraph.title_marks.is_empty()
        && paragraph.orphan_field_ends.is_empty() && !paragraph.text.chars().any(char::is_control)
        && number_places(paragraph).len() == paragraph.controls.len()
}

/// The paragraph's text with its numbers in it, and where each number stands in that text
/// (characters) and in the model's.
fn shown_line(paragraph: &Paragraph) -> (String, Vec<(std::ops::Range<usize>, usize, usize)>) {
    let places = number_places(paragraph);
    let mut text = String::new();
    let mut length = 0;
    let mut numbers = Vec::with_capacity(places.len());
    for (index, character) in paragraph.text.chars().enumerate() {
        match places.iter().find(|(place, _)| *place == index) {
            Some(&(place, control)) => {
                let shown = match &paragraph.controls[control] {
                    Control::AutoNumber(number) => number.assigned_number.max(number.number).to_string(),
                    _ => String::new(),
                };
                numbers.push((length..length + shown.len(), place, control));
                length += shown.len();
                text.push_str(&shown);
            }
            None => {
                text.push(character);
                length += 1;
            }
        }
    }
    (text, numbers)
}

/// Puts `word` and an automatic number at the start of the paragraph, as Hangul's new captions read.
fn put_number(paragraph: &mut Paragraph, word: &str, number_type: AutoNumberType) {
    paragraph.insert_text_at(0, &format!("{word}   "));
    let place = word.chars().count() + 1;
    let slot = paragraph.char_offsets[place];
    for offset in &mut paragraph.char_offsets[place + 1..] {
        *offset += NUMBER_ROOM;
    }
    for shape in &mut paragraph.char_shapes {
        if shape.start_pos > slot {
            shape.start_pos += NUMBER_ROOM;
        }
    }
    paragraph.char_count += NUMBER_ROOM;
    paragraph.align_ctrl_data_records();
    paragraph.controls.insert(0, Control::AutoNumber(AutoNumber { number_type, ..AutoNumber::default() }));
    paragraph.ctrl_data_records.insert(0, None);
    paragraph.control_mask |= 1 << 0x12;
}

fn take_number(paragraph: &mut Paragraph, place: usize, control: usize) {
    let slot = paragraph.char_offsets[place];
    paragraph.delete_text_at(place, 1);
    for offset in &mut paragraph.char_offsets[place..] {
        *offset -= NUMBER_ROOM;
    }
    for shape in &mut paragraph.char_shapes {
        if shape.start_pos > slot {
            shape.start_pos = shape.start_pos.saturating_sub(NUMBER_ROOM).max(slot);
        }
    }
    paragraph.char_count -= NUMBER_ROOM;
    paragraph.controls.remove(control);
    if control < paragraph.ctrl_data_records.len() {
        paragraph.ctrl_data_records.remove(control);
    }
    if paragraph.controls.is_empty() {
        paragraph.control_mask &= !(1 << 0x12);
    }
}

/// Makes the paragraph read `wanted` with the least change; a number the change runs over goes.
fn rewrite_line(paragraph: &mut Paragraph, wanted: &str) -> Result<bool, EditDocumentError> {
    use EditDocumentError::InvalidRange;
    if !editable(paragraph) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    if wanted.chars().count() > 1000 || wanted.chars().any(|ch| ch.is_control() || matches!(ch, '\u{fffc}' | '\u{2028}' | '\u{2029}')) {
        return Err(InvalidRange);
    }
    let (shown, numbers) = shown_line(paragraph);
    let (old, new): (Vec<char>, Vec<char>) = (shown.chars().collect(), wanted.chars().collect());
    if old == new {
        return Ok(false);
    }
    let mut start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let mut end = old.len() - tail;
    let mut new_end = new.len() - tail;
    // A change inside a number takes all of it.
    for (range, ..) in &numbers {
        if range.start < end && start < range.end || (start == end && range.start < start && start < range.end) {
            let (before, after) = (start.saturating_sub(range.start), range.end.saturating_sub(end));
            start -= before.min(start);
            end += after;
            new_end += after;
        }
    }
    let replacement: String = new.get(start..new_end).ok_or(InvalidRange)?.iter().collect();
    // Places in the shown text back to places in the model's, where a number is one blank.
    let model = |shown: usize| shown - numbers.iter().filter(|(range, ..)| range.end <= shown).map(|(range, ..)| range.len() - 1).sum::<usize>();
    let (from, to) = (model(start), model(end));
    for (_, place, control) in numbers.iter().rev().filter(|(range, ..)| start <= range.start && range.end <= end) {
        take_number(paragraph, *place, *control);
    }
    let gone = numbers.iter().filter(|(range, ..)| start <= range.start && range.end <= end).count();
    let count = to - from - gone;
    // The new text goes in first, so it takes the look of what it replaces.
    if !replacement.is_empty() {
        paragraph.insert_text_at(from + count, &replacement);
    }
    if count > 0 {
        paragraph.delete_text_at(from, count);
    }
    Ok(true)
}

impl EngineDocument {
    /// Where an object's caption stands; `None` for an object that has none.
    pub(crate) fn caption_place(&self, owner: BodyObjectAddress) -> Result<Option<CaptionPlace>, EditDocumentError> {
        let control = super::inner_address::object_control(&self.core, owner).ok_or(EditDocumentError::InvalidRange)?;
        let (_, caption) = caption_slot(control).ok_or(EditDocumentError::UnsupportedContent)?;
        Ok(caption.map(place_of))
    }

    /// The caption's paragraphs with their numbers in them.
    pub(crate) fn caption_lines(&self, owner: BodyObjectAddress) -> Result<Vec<String>, EditDocumentError> {
        let control = super::inner_address::object_control(&self.core, owner).ok_or(EditDocumentError::InvalidRange)?;
        let (_, caption) = caption_slot(control).ok_or(EditDocumentError::UnsupportedContent)?;
        let caption = caption.ok_or(EditDocumentError::UnsupportedContent)?;
        Ok(caption.paragraphs.iter().map(|paragraph| shown_line(paragraph).0).collect())
    }

    /// Changes an object's caption; every caption after it counts again. False when nothing changed.
    pub(crate) fn edit_caption(&mut self, owner: BodyObjectAddress, edit: &CaptionEdit) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let BodyParagraph { section, paragraph } = owner.anchor;
        let original = self.core.document();
        let source = original.sections.get(section).ok_or(InvalidRange)?;
        let (common, current) = super::inner_address::object_control(&self.core, owner).and_then(caption_slot).ok_or(InvalidRange)?;
        let before = current.map(place_of);
        let wanted = match edit {
            CaptionEdit::Place(place) => Some(CaptionPlace { place: *place, ..before.unwrap_or(CaptionPlace { width: CAPTION_WIDTH, gap: CAPTION_GAP, ..CaptionPlace::default() }) }),
            CaptionEdit::Setting(wanted) => Some(*wanted),
            _ => None,
        };
        if wanted.is_some_and(|wanted| directions(wanted.place).is_none() || !(1440..=200_000).contains(&wanted.width) || !(-28_346..=28_346).contains(&wanted.gap)) {
            return Err(InvalidRange);
        }
        if common.locked {
            return Err(UnsupportedContent);
        }
        if (wanted.is_some() && wanted == before) || (*edit == CaptionEdit::Remove && before.is_none()) {
            return Ok(false);
        }
        // A file whose records the engine writes otherwise keeps them but for what changes here.
        let kept = super::modify_data::stored_before(&self.core, section)?;
        let texts: Vec<String> = source.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let mut staged = original.clone();
        let styles = &staged.doc_info.styles;
        // 캡션 넣기 gives the new caption the 캡션 style; a caption made in 표/셀 속성 or 개체 속성 starts in
        // the first paragraph style (바탕글), as Hangul 2024's own dialog makes it (12-24).
        let named = if matches!(edit, CaptionEdit::Setting(_)) { None } else {
            styles.iter().position(|style| style.style_type == 0 && style.local_name == "캡션")
        };
        let style_index = named.or_else(|| styles.iter().position(|style| style.style_type == 0));
        let line = style_index.map(|index| {
            let mut line = Paragraph::new_empty();
            line.para_shape_id = styles[index].para_shape_id;
            line.style_id = u8::try_from(index).unwrap_or(0);
            line.char_shapes.push(CharShapeRef { start_pos: 0, char_shape_id: u32::from(styles[index].char_shape_id) });
            line
        });
        let target = &mut staged.sections[section];
        let control = held_control(target.paragraphs.get_mut(paragraph).ok_or(InvalidRange)?, &owner.path()).ok_or(InvalidRange)?;
        let (word, number_type) = number_kind(control).ok_or(UnsupportedContent)?;
        // A drawn shape's caption starts empty: Hangul 2024 (12-23) numbers the captions of
        // tables, pictures and equations, not those of rectangles and other drawing objects.
        let drawn = matches!(&*control, Control::Shape(shape) if !matches!(shape.as_ref(),
            ::rhwp::model::shape::ShapeObject::Picture(_) | ::rhwp::model::shape::ShapeObject::Ole(_) | ::rhwp::model::shape::ShapeObject::Chart(_)));
        {
            let (common, caption) = caption_slot_mut(control).ok_or(InvalidRange)?;
            let unnumbered = drawn || numbering_kind(common) == ObjectNumberingType::None;
            let span = common.width + if wanted.is_some_and(|wanted| wanted.wide) {
                u32::try_from(i32::from(common.margin.left) + i32::from(common.margin.right)).unwrap_or(0)
            } else {
                0
            };
            match edit {
                CaptionEdit::Place(_) | CaptionEdit::Setting(_) => {
                    let wanted = wanted.ok_or(InvalidRange)?;
                    let caption = match caption {
                        Some(caption) => caption,
                        None => {
                            let mut line = line.ok_or(UnsupportedContent)?;
                            if !unnumbered {
                                put_number(&mut line, word, number_type);
                            }
                            caption.insert(Caption { paragraphs: vec![line], ..Caption::default() })
                        }
                    };
                    let (direction, vert_align) = directions(wanted.place).ok_or(InvalidRange)?;
                    caption.direction = direction;
                    caption.vert_align = vert_align;
                    caption.width = wanted.width;
                    caption.spacing = wanted.gap;
                    caption.include_margin = wanted.wide;
                    // A side caption is as wide as its 크기; one above or below spans the object.
                    caption.max_width = if wanted.place >= 2 { wanted.width } else { span };
                    common.attr |= CAPTION_FLAG;
                }
                CaptionEdit::Remove => {
                    *caption = None;
                    common.attr &= !CAPTION_FLAG;
                }
                CaptionEdit::Number => {
                    let caption = caption.as_mut().ok_or(UnsupportedContent)?;
                    if caption.paragraphs.iter().flat_map(|line| &line.controls).any(|control| matches!(control, Control::AutoNumber(_))) {
                        return Ok(false);
                    }
                    let first = caption.paragraphs.first_mut().ok_or(UnsupportedContent)?;
                    if !editable(first) {
                        return Err(UnsupportedContent);
                    }
                    put_number(first, word, number_type);
                }
                CaptionEdit::Line { paragraph, text } => {
                    let line = caption.as_mut().and_then(|caption| caption.paragraphs.get_mut(*paragraph)).ok_or(InvalidRange)?;
                    if !rewrite_line(line, text)? {
                        return Ok(false);
                    }
                }
            }
        }
        keep_caption_flag(control);
        target.raw_stream = None;
        target.raw_provenance = None;
        ::rhwp::parser::assign_auto_numbers(&mut staged);
        let expected = match edit {
            CaptionEdit::Remove => None,
            _ => wanted.or(before),
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        self.core.set_document(staged);
        let laid_out = if owner.is_inner() {
            super::inner_address::relayout_inner(&mut self.core, owner, true)
        } else {
            self.core.reflow_object_host_native(section, paragraph, owner.control).map_err(|_| EditFailed)
                .and_then(|()| self.refit_split_table_for_caption(owner))
        };
        let result = laid_out
            .and_then(|()| {
                let current = self.core.document().sections.get(section).ok_or(EditFailed)?;
                let same_body = current.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter());
                self.layout(PageRange(0..1)).map_err(|_| EditFailed)?;
                (same_body && self.caption_place(owner)? == expected).then_some(()).ok_or(EditFailed)
            });
        if result.is_ok() {
            super::story_hidden_comment::keep_records(&mut self.core, section, kept.as_ref());
        }
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| true)
    }
}

/// The control at the end of `path`, whose first paragraph `paragraph` is.
pub(super) fn held_control<'a>(mut paragraph: &'a mut Paragraph, path: &crate::ObjectPath) -> Option<&'a mut Control> {
    for step in &path.steps {
        let held = match paragraph.controls.get_mut(step.control)? {
            Control::Table(table) => &mut table.cells.get_mut(step.cell)?.paragraphs,
            Control::Shape(shape) => &mut shape.drawing_mut()?.text_box.as_mut()?.paragraphs,
            Control::Header(story) => &mut story.paragraphs,
            Control::Footer(story) => &mut story.paragraphs,
            Control::Footnote(note) => &mut note.paragraphs,
            Control::Endnote(note) => &mut note.paragraphs,
            _ => return None,
        };
        paragraph = held.get_mut(step.paragraph)?;
    }
    paragraph.controls.get_mut(path.control)
}

/// Writes the caption bit into what a table and an equation keep beside the common attributes.
fn keep_caption_flag(control: &mut Control) {
    let Some(flag) = caption_slot(control).map(|(common, _)| common.attr & CAPTION_FLAG) else { return };
    let put = |stored: u32| (stored & !CAPTION_FLAG) | flag;
    let put_bytes = |bytes: &mut [u8]| {
        if let Some(bytes) = bytes.get_mut(..4) {
            let stored = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            bytes.copy_from_slice(&put(stored).to_le_bytes());
        }
    };
    match control {
        Control::Table(table) => {
            table.attr = put(table.attr);
            put_bytes(&mut table.raw_ctrl_data);
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
        }
        Control::Equation(equation) => {
            put_bytes(&mut equation.raw_ctrl_data);
            if equation.raw_ctrl_seal.is_some() {
                equation.raw_ctrl_seal = Some(record_digest(&equation.common));
            }
        }
        _ => {}
    }
}
