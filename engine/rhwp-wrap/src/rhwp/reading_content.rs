//! The document as someone who hears or touches it reads it, for 점자로 바꾸기 and DAISY로 저장하기:
//! paragraphs in order with their style, outline level and shown number, tables as rows of cells,
//! pictures with their 설명문, equations, text boxes and captions, and the notes apart.
use std::collections::HashMap;

use ::rhwp::model::control::Control;
use ::rhwp::model::image::Picture;
use ::rhwp::model::paragraph::{NumberingRestart, Paragraph};
use ::rhwp::model::shape::{Caption, ShapeObject};
use ::rhwp::model::style::HeadType;

use super::EngineDocument;
use super::link_places::outline_entries;
use crate::{BodyParagraph, EditDocumentError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingInline {
    Text { text: String, bold: bool, italic: bool },
    /// The note at this index of [`ReadingContent::notes`].
    Note(usize),
    /// An equation's script.
    Equation(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingParagraph {
    pub style: String,
    /// The outline level from 1; `None` for text that is no heading.
    pub level: Option<u8>,
    /// The number or bullet shown before the text.
    pub head: String,
    /// Whether `head` belongs to a numbered or bulleted list rather than to an outline.
    pub list: bool,
    pub inlines: Vec<ReadingInline>,
    /// The body paragraph, or the one that holds the table or text box it is in.
    pub at: BodyParagraph,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadingCell {
    pub header: bool,
    pub row_span: u16,
    pub col_span: u16,
    pub blocks: Vec<ReadingBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingBlock {
    Paragraph(ReadingParagraph),
    Table { rows: Vec<Vec<ReadingCell>>, caption: Vec<ReadingBlock> },
    Picture { description: String, extension: String, data: Vec<u8>, caption: Vec<ReadingBlock> },
    /// What a text box holds.
    Box { description: String, blocks: Vec<ReadingBlock> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingNote {
    pub endnote: bool,
    /// Counted from 1 within its kind.
    pub number: usize,
    pub blocks: Vec<ReadingBlock>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadingContent {
    pub blocks: Vec<ReadingBlock>,
    pub notes: Vec<ReadingNote>,
}

const LEVELS: usize = 10;

/// The counters of one numbering definition.
#[derive(Clone, Default)]
struct Counter([u32; LEVELS]);

struct Reader<'a> {
    document: &'a EngineDocument,
    outline: HashMap<(usize, usize), String>,
    counters: HashMap<u16, Counter>,
    notes: Vec<ReadingNote>,
}

fn roman(mut number: u32) -> String {
    const SIGNS: [(u32, &str); 13] = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"),
        (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    for (value, sign) in SIGNS {
        while number >= value {
            out.push_str(sign);
            number -= value;
        }
    }
    out
}

/// `number` in HWP's 번호 모양 `format`.
fn formatted(number: u32, format: u8) -> String {
    let pick = |signs: &str| {
        let count = signs.chars().count() as u32;
        signs.chars().nth((number.saturating_sub(1) % count) as usize).map(String::from).unwrap_or_default()
    };
    match format {
        1 if (1..=20).contains(&number) => char::from_u32(0x245F + number).map(String::from).unwrap_or_default(),
        2 => roman(number),
        3 => roman(number).to_lowercase(),
        4 | 6 => pick("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        5 | 7 => pick("abcdefghijklmnopqrstuvwxyz"),
        8 | 9 => pick("가나다라마바사아자차카타파하"),
        10 | 11 => pick("ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ"),
        12 if number <= 10 => pick("일이삼사오육칠팔구십"),
        13 | 14 if number <= 10 => pick("一二三四五六七八九十"),
        _ => number.to_string(),
    }
}

impl Reader<'_> {
    fn head(&mut self, paragraph: &Paragraph, at: BodyParagraph, body: bool) -> (String, Option<u8>, bool) {
        let info = &self.document.core.document().doc_info;
        let Some(shape) = info.para_shapes.get(usize::from(paragraph.para_shape_id)) else { return Default::default() };
        match shape.head_type {
            HeadType::None => (String::new(), None, false),
            HeadType::Outline => {
                let number = if body { self.outline.get(&(at.section, at.paragraph)).cloned().unwrap_or_default() } else { String::new() };
                (number, Some(shape.para_level.saturating_add(1)), false)
            }
            HeadType::Bullet => {
                let bullet = shape.numbering_id.checked_sub(1).and_then(|id| info.bullets.get(usize::from(id)));
                let sign = bullet.map(|bullet| bullet.bullet_char).filter(|sign| !sign.is_control() && !('\u{E000}'..='\u{F8FF}').contains(sign));
                (sign.unwrap_or('•').to_string(), None, true)
            }
            HeadType::Number => {
                let Some(definition) = shape.numbering_id.checked_sub(1).and_then(|id| info.numberings.get(usize::from(id))) else {
                    return (String::new(), None, true);
                };
                let level = usize::from(shape.para_level).min(LEVELS - 1);
                let counter = self.counters.entry(shape.numbering_id).or_default();
                if let Some(NumberingRestart::NewStart(start)) = paragraph.numbering_restart {
                    counter.0[level] = start.saturating_sub(1);
                }
                counter.0[level] += 1;
                counter.0[level + 1..].fill(0);
                let counter = counter.clone();
                let Some(stored) = definition.level(level).or_else(|| definition.level(6)) else { return (String::new(), None, true) };
                let shown = |index: usize| {
                    definition.level(index).map_or_else(String::new, |level| {
                        formatted(level.start.max(1) - 1 + counter.0[index].max(1), level.head.number_format)
                    })
                };
                let mut out = String::new();
                let mut signs = stored.format.chars().peekable();
                while let Some(sign) = signs.next() {
                    match (sign, signs.peek().copied()) {
                        ('^', Some(code @ ('1'..='9' | ':'))) => {
                            signs.next();
                            out.push_str(&shown(usize::from(code as u8 - b'1')));
                        }
                        ('^', Some(code @ ('n' | 'N'))) => {
                            signs.next();
                            out.push_str(&(0..=level).map(shown).collect::<Vec<_>>().join("."));
                            if code == 'N' {
                                out.push('.');
                            }
                        }
                        _ => out.push(sign),
                    }
                }
                (out, None, true)
            }
        }
    }

    fn caption(&mut self, caption: Option<&Caption>, at: BodyParagraph) -> Vec<ReadingBlock> {
        caption.map(|caption| self.paragraphs(&caption.paragraphs, at, false)).unwrap_or_default()
    }

    fn picture(&mut self, picture: &Picture, at: BodyParagraph) -> ReadingBlock {
        let stored = &self.document.core.document().bin_data_content;
        let id = picture.image_attr.bin_data_id;
        let found = id.checked_sub(1).and_then(|index| stored.get(usize::from(index))).or_else(|| stored.iter().find(|data| data.id == id));
        ReadingBlock::Picture {
            description: picture.common.description.clone(),
            extension: found.map(|data| data.extension.to_ascii_lowercase()).unwrap_or_default(),
            data: found.and_then(|data| data.data.load_limited(64 * 1024 * 1024)).unwrap_or_default(),
            caption: self.caption(picture.caption.as_ref(), at),
        }
    }

    fn shape(&mut self, shape: &ShapeObject, at: BodyParagraph, out: &mut Vec<ReadingBlock>) {
        match shape {
            ShapeObject::Group(group) => {
                for child in &group.children {
                    self.shape(child, at, out);
                }
                let caption = self.caption(group.caption.as_ref(), at);
                out.extend(caption);
            }
            ShapeObject::Picture(picture) => {
                let block = self.picture(picture, at);
                out.push(block);
            }
            _ => {
                let Some(drawing) = shape.drawing() else { return };
                let mut blocks = drawing.text_box.as_ref().map(|text| self.paragraphs(&text.paragraphs, at, false)).unwrap_or_default();
                blocks.extend(self.caption(drawing.caption.as_ref(), at));
                let description = shape.common().description.clone();
                let empty = blocks.iter().all(|block| matches!(block, ReadingBlock::Paragraph(line) if line.inlines.is_empty()));
                if !empty || !description.trim().is_empty() {
                    out.push(ReadingBlock::Box { description, blocks: if empty { Vec::new() } else { blocks } });
                }
            }
        }
    }

    fn note(&mut self, endnote: bool, paragraphs: &[Paragraph], at: BodyParagraph) -> ReadingInline {
        let number = self.notes.iter().filter(|note| note.endnote == endnote).count() + 1;
        let index = self.notes.len();
        self.notes.push(ReadingNote { endnote, number, blocks: Vec::new() });
        self.notes[index].blocks = self.paragraphs(paragraphs, at, false);
        ReadingInline::Note(index)
    }

    /// `body` tells the section's own paragraphs, whose position `at` then counts.
    fn paragraphs(&mut self, paragraphs: &[Paragraph], at: BodyParagraph, body: bool) -> Vec<ReadingBlock> {
        let mut out = Vec::new();
        for (index, paragraph) in paragraphs.iter().enumerate() {
            let at = if body { BodyParagraph { section: at.section, paragraph: index } } else { at };
            let (head, level, list) = self.head(paragraph, at, body);
            let document = self.document.core.document();
            let style = document.doc_info.styles.get(usize::from(paragraph.style_id)).map(|style| style.local_name.clone()).unwrap_or_default();
            let mut line = ReadingParagraph { style, level, head, list, inlines: Vec::new(), at };
            let mut after = Vec::new();
            let positions = paragraph.control_text_positions();
            let mut controls: Vec<(usize, &Control)> = positions.into_iter().zip(&paragraph.controls).collect();
            controls.sort_by_key(|(position, _)| *position);
            let mut controls = controls.into_iter().peekable();
            let shapes = &document.doc_info.char_shapes;
            let look = |scalar: usize| {
                let offset = paragraph.char_offsets.get(scalar).copied().unwrap_or(0);
                let place = paragraph.char_shapes.partition_point(|shape| shape.start_pos <= offset);
                paragraph.char_shapes.get(place.saturating_sub(1)).and_then(|entry| shapes.get(entry.char_shape_id as usize))
                    .map_or((false, false), |shape| (shape.bold, shape.italic))
            };
            let push = |line: &mut ReadingParagraph, added: &str, (bold, italic): (bool, bool)| {
                match line.inlines.last_mut() {
                    Some(ReadingInline::Text { text, bold: b, italic: i }) if (*b, *i) == (bold, italic) => text.push_str(added),
                    _ => line.inlines.push(ReadingInline::Text { text: added.to_owned(), bold, italic }),
                }
            };
            let letters: Vec<char> = paragraph.text.chars().collect();
            for scalar in 0..=letters.len() {
                while let Some((_, control)) = controls.next_if(|(position, _)| *position <= scalar || scalar == letters.len()) {
                    match control {
                        Control::Footnote(note) => line.inlines.push(self.note(false, &note.paragraphs, at)),
                        Control::Endnote(note) => line.inlines.push(self.note(true, &note.paragraphs, at)),
                        Control::Equation(equation) => line.inlines.push(ReadingInline::Equation(equation.script.clone())),
                        Control::AutoNumber(number) if number.assigned_number > 0 => {
                            push(&mut line, &formatted(u32::from(number.assigned_number), number.format), look(scalar));
                        }
                        Control::Ruby(ruby) => {
                            push(&mut line, &ruby.main_text, look(scalar));
                            if !ruby.ruby_text.is_empty() {
                                push(&mut line, &format!("({})", ruby.ruby_text), look(scalar));
                            }
                        }
                        Control::CharOverlap(overlap) => push(&mut line, &overlap.chars.iter().collect::<String>(), look(scalar)),
                        Control::Table(table) => {
                            let mut rows = vec![Vec::new(); usize::from(table.row_count)];
                            for cell in &table.cells {
                                let blocks = self.paragraphs(&cell.paragraphs, at, false);
                                if let Some(row) = rows.get_mut(usize::from(cell.row)) {
                                    row.push(ReadingCell {
                                        header: cell.is_header, row_span: cell.row_span.max(1), col_span: cell.col_span.max(1), blocks,
                                    });
                                }
                            }
                            let caption = self.caption(table.caption.as_ref(), at);
                            after.push(ReadingBlock::Table { rows, caption });
                        }
                        Control::Picture(picture) => {
                            let block = self.picture(picture, at);
                            after.push(block);
                        }
                        Control::Shape(shape) => self.shape(shape, at, &mut after),
                        _ => {}
                    }
                }
                let Some(&letter) = letters.get(scalar) else { break };
                if letter == '\u{FFFC}' || (letter.is_control() && !matches!(letter, '\n' | '\t')) {
                    continue;
                }
                let mut unit = [0; 4];
                push(&mut line, letter.encode_utf8(&mut unit), look(scalar));
            }
            // A paragraph that only holds an object is that object.
            if !line.inlines.is_empty() || after.is_empty() {
                out.push(ReadingBlock::Paragraph(line));
            }
            out.extend(after);
        }
        out
    }
}

/// A style 스타일 가져오기 adds: the shapes of 바탕글 with these changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingStyle {
    pub name: String,
    pub english_name: String,
    /// The outline level from 1 for a heading.
    pub level: Option<u8>,
    /// The letter size in 1/100 pt; `None` keeps 바탕글's.
    pub size: Option<i32>,
    pub bold: bool,
    pub italic: bool,
    /// 왼쪽 여백 in HWPUNIT.
    pub margin_left: i32,
    pub center: bool,
}

impl EngineDocument {
    /// The body in reading order.
    pub(crate) fn reading_content(&self) -> ReadingContent {
        let outline = outline_entries(&self.core).into_iter().map(|(at, _, number, _)| ((at.section, at.paragraph), number)).collect();
        let mut reader = Reader { document: self, outline, counters: HashMap::new(), notes: Vec::new() };
        let mut blocks = Vec::new();
        for (section, body) in self.core.document().sections.iter().enumerate() {
            blocks.extend(reader.paragraphs(&body.paragraphs, BodyParagraph { section, paragraph: 0 }, true));
        }
        ReadingContent { blocks, notes: reader.notes }
    }

    /// Adds each of `styles` the document has no style of that name for, as one change. Returns
    /// how many were added.
    pub(crate) fn add_reading_styles(&mut self, styles: &[ReadingStyle]) -> Result<usize, EditDocumentError> {
        use ::rhwp::model::style::{Alignment, CharShapeMods, ParaShapeMods, Style};
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let info = &self.core.document().doc_info;
        let missing: Vec<&ReadingStyle> = styles.iter().filter(|style| info.styles.iter().all(|stored| stored.local_name.trim() != style.name)).collect();
        if missing.is_empty() {
            return Ok(0);
        }
        // Hangul stores a style number in one byte.
        if info.styles.is_empty() || info.styles.len() + missing.len() > 255 || !super::preservation::doc_info_can_rebuild(self.core.document()) {
            return Err(UnsupportedContent);
        }
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            let document = self.core.document_mut();
            let (para, chars) = (document.doc_info.styles[0].para_shape_id, u32::from(document.doc_info.styles[0].char_shape_id));
            for style in &missing {
                let para_shape_id = document.find_or_create_para_shape(para, &ParaShapeMods {
                    head_type: Some(if style.level.is_some() { HeadType::Outline } else { HeadType::None }),
                    para_level: Some(style.level.map_or(0, |level| level.saturating_sub(1))),
                    numbering_id: Some(0),
                    margin_left: (style.margin_left != 0).then_some(style.margin_left),
                    alignment: style.center.then_some(Alignment::Center),
                    ..Default::default()
                });
                let char_shape_id = document.find_or_create_char_shape(chars, &CharShapeMods {
                    base_size: style.size,
                    bold: Some(style.bold),
                    italic: Some(style.italic),
                    ..Default::default()
                });
                let id = u8::try_from(document.doc_info.styles.len()).map_err(|_| UnsupportedContent)?;
                document.doc_info.styles.push(Style {
                    raw_data: None,
                    local_name: style.name.clone(),
                    english_name: style.english_name.clone(),
                    style_type: 0,
                    next_style_id: if style.level.is_some() { 0 } else { id },
                    lang_id: 1042,
                    para_shape_id,
                    char_shape_id: u16::try_from(char_shape_id).map_err(|_| UnsupportedContent)?,
                    lock_form: false,
                });
            }
            document.doc_info.raw_stream_dirty = true;
            let staged = self.core.document().clone();
            self.core.set_document(staged);
            let names = |document: &EngineDocument| -> Vec<String> {
                document.core.document().doc_info.styles.iter().map(|style| style.local_name.clone()).collect()
            };
            let expected = names(self);
            for format in [crate::DocumentFormat::Hwp, crate::DocumentFormat::Hwpx] {
                let saved = EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                if names(&saved) != expected {
                    return Err(EditFailed);
                }
            }
            Ok(missing.len())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result
    }
}
