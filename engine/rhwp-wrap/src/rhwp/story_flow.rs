//! A paragraph as one row of items in the order its text stream holds them: characters, controls,
//! field ends, 차례 표식 and highlighter marks. Edits that the engine's own text functions refuse
//! beside controls (찾아 바꾸기 with formats, 조판 부호 지우기, 필드 지우기, 차례 and 참고 문헌
//! fields) change the row and write the paragraph again from it, so every offset, character shape
//! and field range follows from one walk.
//!
//! The order inside one gap is the one the engine's HWP and HWPX writers use. A paragraph whose
//! stored offsets do not come out again unchanged is left alone.

use ::rhwp::model::control::{Control, CTRL_CHAR_CODE_UNITS};
use ::rhwp::model::paragraph::{CharShapeRef, FieldRange, MarkpenMark, OrphanFieldEnd, Paragraph, RangeTag, TitleMark, TAB_EXT_PLACEHOLDER};

/// What stands at one place of the stream.
#[derive(Clone, Debug)]
pub(super) enum Item {
    Char { ch: char, tab: Option<[u16; 7]> },
    /// A control, with its CTRL_DATA. An 자동 번호 also shows the blank kept in the text.
    Control { id: usize, item: Box<Control>, data: Option<Vec<u8>>, blank: bool },
    /// The end of the field whose control is `id`.
    End { id: usize, end_field_id: u32 },
    /// The end of a field that began in an earlier paragraph.
    OrphanEnd(OrphanFieldEnd),
    /// 제목 차례 표시 (true) or 차례 숨기기 (false).
    Title(bool),
    Mark(MarkpenMark),
    TagStart(usize, RangeTag),
    TagEnd(usize),
}

#[derive(Clone, Debug)]
pub(super) struct Slot {
    pub(super) item: Item,
    pub(super) shape: u32,
}

#[derive(Clone, Debug)]
pub(super) struct Flow {
    pub(super) slots: Vec<Slot>,
    /// The shape of the paragraph's end mark.
    pub(super) end_shape: u32,
    next_id: usize,
    /// `char_count` beyond the stream this walk counts (the end mark, and slots it cannot see).
    count_offset: i64,
}

fn char_units(ch: char) -> u32 {
    if ch == '\t' { 8 } else { ch.len_utf16() as u32 }
}

fn is_number(control: &Control) -> bool {
    matches!(control, Control::AutoNumber(_))
}

impl Slot {
    /// The code units the item takes in the stream.
    fn units(&self) -> u32 {
        match &self.item {
            Item::Char { ch, .. } => char_units(*ch),
            Item::Control { item, .. } => if item.occupies_ctrl_char_slot() { CTRL_CHAR_CODE_UNITS } else { 0 },
            Item::End { .. } | Item::OrphanEnd(_) | Item::Title(_) => CTRL_CHAR_CODE_UNITS,
            Item::Mark(_) | Item::TagStart(..) | Item::TagEnd(_) => 0,
        }
    }

    /// Whether the item stands for a character of the paragraph's text.
    pub(super) fn is_text(&self) -> bool {
        matches!(self.item, Item::Char { .. } | Item::Control { blank: true, .. })
    }
}

impl Flow {
    /// Reads `paragraph`; None when writing it back would not give its stored offsets and fields.
    pub(super) fn read(paragraph: &Paragraph) -> Option<Flow> {
        let chars: Vec<char> = paragraph.text.chars().collect();
        let offsets = &paragraph.char_offsets;
        if offsets.len() != chars.len() {
            return None;
        }
        let controls = &paragraph.controls;
        let begins = |control: usize| paragraph.field_ranges.iter().filter(|range| range.control_idx == control).map(|range| range.start_char_idx).min();
        let mut slots: Vec<Slot> = Vec::new();
        let mut ended = vec![false; paragraph.field_ranges.len()];
        let mut next = 0;
        let mut at: u32 = 0;
        let mut tabs = paragraph.tab_extended.iter();
        let push = |slots: &mut Vec<Slot>, at: &mut u32, item: Item| {
            let slot = Slot { item, shape: 0 };
            *at += slot.units();
            slots.push(slot);
        };
        let control_item = |index: usize, blank: bool| Item::Control {
            id: index, item: Box::new(controls[index].clone()), data: paragraph.ctrl_data_records.get(index).cloned().flatten(), blank,
        };
        for (index, &ch) in chars.iter().enumerate() {
            let offset = offsets[index];
            for end in paragraph.orphan_field_ends.iter().filter(|end| end.char_idx == index) {
                push(&mut slots, &mut at, Item::OrphanEnd(end.clone()));
            }
            for mark in paragraph.title_marks.iter().filter(|mark| mark.char_idx == index) {
                push(&mut slots, &mut at, Item::Title(mark.ignore));
            }
            for (range, done) in paragraph.field_ranges.iter().zip(&mut ended) {
                if range.end_char_idx == index && range.start_char_idx < index {
                    push(&mut slots, &mut at, Item::End { id: range.control_idx, end_field_id: range.end_field_id });
                    *done = true;
                }
            }
            let empty = |ended: &[bool]| paragraph.field_ranges.iter().zip(ended)
                .filter(|(range, done)| !**done && range.end_char_idx == index && range.start_char_idx == index).count() as u32;
            let blank_number = |at: u32, next: usize| ch == ' ' && offset == at && controls.get(next).is_some_and(is_number)
                && offsets.get(index + 1).is_none_or(|&following| following >= offset + CTRL_CHAR_CODE_UNITS);
            if !blank_number(at, next) {
                while next < controls.len() {
                    let opens_here = begins(next) == Some(index);
                    let may_open = begins(next).is_none_or(|start| start <= index);
                    let zero = !controls[next].occupies_ctrl_char_slot();
                    let fits = at + CTRL_CHAR_CODE_UNITS + empty(&ended) * CTRL_CHAR_CODE_UNITS <= offset;
                    if !(opens_here || may_open && (zero || fits)) {
                        break;
                    }
                    push(&mut slots, &mut at, control_item(next, false));
                    for (range, done) in paragraph.field_ranges.iter().zip(&mut ended) {
                        if !*done && range.start_char_idx == range.end_char_idx && range.end_char_idx == index
                            && range.control_idx + range.inner_slot_count == next
                        {
                            push(&mut slots, &mut at, Item::End { id: range.control_idx, end_field_id: range.end_field_id });
                            *done = true;
                        }
                    }
                    next += 1;
                }
            }
            if blank_number(at, next) {
                push(&mut slots, &mut at, control_item(next, true));
                next += 1;
                continue;
            }
            if at != offset {
                return None;
            }
            let tab = if ch == '\t' { tabs.next().copied() } else { None };
            push(&mut slots, &mut at, Item::Char { ch, tab });
        }
        for end in paragraph.orphan_field_ends.iter().filter(|end| end.char_idx >= chars.len()) {
            push(&mut slots, &mut at, Item::OrphanEnd(end.clone()));
        }
        for mark in paragraph.title_marks.iter().filter(|mark| mark.char_idx >= chars.len()) {
            push(&mut slots, &mut at, Item::Title(mark.ignore));
        }
        // A field that began before and holds no control of this gap ends first.
        for (range, done) in paragraph.field_ranges.iter().zip(&mut ended) {
            if !*done && range.control_idx < next && range.control_idx + range.inner_slot_count < next {
                push(&mut slots, &mut at, Item::End { id: range.control_idx, end_field_id: range.end_field_id });
                *done = true;
            }
        }
        while next < controls.len() {
            push(&mut slots, &mut at, control_item(next, false));
            for (range, done) in paragraph.field_ranges.iter().zip(&mut ended) {
                if !*done && range.control_idx + range.inner_slot_count == next {
                    push(&mut slots, &mut at, Item::End { id: range.control_idx, end_field_id: range.end_field_id });
                    *done = true;
                }
            }
            next += 1;
        }
        if ended.iter().any(|done| !done) {
            return None;
        }
        let length = at;

        // The shape in force at each place of the stream.
        let shape_at = |position: u32| paragraph.char_shapes.iter().rev().find(|run| run.start_pos <= position)
            .or(paragraph.char_shapes.first()).map_or(0, |run| run.char_shape_id);
        let mut position = 0;
        for slot in &mut slots {
            slot.shape = shape_at(position);
            position += slot.units();
        }

        // Range tags and highlighter marks go in as items without room, before what they stand at.
        let mut zero: Vec<(u32, u8, Item)> = Vec::new();
        for (index, tag) in paragraph.range_tags.iter().enumerate() {
            zero.push((tag.start, 1, Item::TagStart(index, tag.clone())));
            zero.push((tag.end, 0, Item::TagEnd(index)));
        }
        for mark in &paragraph.markpen_marks {
            let place = mark.utf16_pos.unwrap_or_else(|| offsets.get(mark.char_idx).copied().unwrap_or(length));
            zero.push((place, 2, Item::Mark(mark.clone())));
        }
        zero.sort_by_key(|(place, order, _)| (*place, *order));
        if !zero.is_empty() {
            let mut merged = Vec::with_capacity(slots.len() + zero.len());
            let mut zero = zero.into_iter().peekable();
            let mut position = 0;
            for slot in slots {
                while zero.peek().is_some_and(|(place, _, _)| *place <= position) {
                    let Some((_, _, item)) = zero.next() else { break };
                    merged.push(Slot { item, shape: slot.shape });
                }
                position += slot.units();
                merged.push(slot);
            }
            merged.extend(zero.map(|(_, _, item)| Slot { item, shape: shape_at(length) }));
            slots = merged;
        }
        let flow = Flow {
            slots, end_shape: shape_at(length), next_id: controls.len(),
            count_offset: i64::from(paragraph.char_count) - i64::from(length),
        };
        // What it writes must be what was read.
        let mut copy = paragraph.clone();
        flow.write(&mut copy);
        let fields = |of: &Paragraph| {
            let mut fields: Vec<_> = of.field_ranges.iter().map(|range| (range.control_idx, range.start_char_idx, range.end_char_idx, range.end_field_id)).collect();
            fields.sort_unstable();
            fields
        };
        let marks = |of: &Paragraph| of.title_marks.iter().map(|mark| (mark.char_idx, mark.ignore)).collect::<Vec<_>>();
        (copy.text == paragraph.text && copy.char_offsets == paragraph.char_offsets && copy.controls.len() == controls.len()
            && fields(&copy) == fields(paragraph) && marks(&copy) == marks(paragraph)
            && copy.orphan_field_ends.len() == paragraph.orphan_field_ends.len())
            .then_some(flow)
    }

    /// Writes the row into `paragraph`. Its lines are stale afterwards.
    pub(super) fn write(&self, paragraph: &mut Paragraph) {
        let had_tabs = !paragraph.tab_extended.is_empty();
        let had_data = !paragraph.ctrl_data_records.is_empty();
        let mut text = String::new();
        let (mut offsets, mut shapes, mut tabs) = (Vec::new(), Vec::<CharShapeRef>::new(), Vec::new());
        let (mut controls, mut data, mut ids) = (Vec::new(), Vec::new(), Vec::new());
        let mut ranges: Vec<FieldRange> = Vec::new();
        let mut begins: Vec<(usize, usize, usize)> = Vec::new();
        let (mut orphans, mut titles, mut marks) = (Vec::new(), Vec::new(), Vec::new());
        let mut tags: Vec<(usize, RangeTag, bool)> = Vec::new();
        let (mut at, mut chars) = (0_u32, 0_usize);
        for slot in &self.slots {
            let units = slot.units();
            if units > 0 && shapes.last().is_none_or(|run| run.char_shape_id != slot.shape) {
                shapes.push(CharShapeRef { start_pos: at, char_shape_id: slot.shape });
            }
            match &slot.item {
                Item::Char { ch, tab } => {
                    if *ch == '\t' {
                        tabs.push(tab.unwrap_or(TAB_EXT_PLACEHOLDER));
                    }
                    text.push(*ch);
                    offsets.push(at);
                    chars += 1;
                }
                Item::Control { id, item, data: record, blank } => {
                    if matches!(item.as_ref(), Control::Field(_)) {
                        begins.push((*id, controls.len(), chars));
                    }
                    controls.push(item.as_ref().clone());
                    data.push(record.clone());
                    ids.push(*id);
                    if *blank {
                        text.push(' ');
                        offsets.push(at);
                        chars += 1;
                    }
                }
                Item::End { id, end_field_id } => {
                    if let Some(index) = begins.iter().rposition(|(begin, _, _)| begin == id) {
                        let (_, control, start) = begins.remove(index);
                        let inner = if start == chars || matches!(paragraph.field_ranges.iter().find(|range| range.control_idx == *id), Some(range) if range.inner_slot_count > 0) {
                            controls.len() - 1 - control
                        } else {
                            0
                        };
                        ranges.push(FieldRange { start_char_idx: start, end_char_idx: chars, control_idx: control, end_field_id: *end_field_id, inner_slot_count: inner });
                    }
                }
                Item::OrphanEnd(end) => orphans.push(OrphanFieldEnd { char_idx: chars, ..end.clone() }),
                Item::Title(ignore) => titles.push(TitleMark { char_idx: chars, ignore: *ignore }),
                Item::Mark(mark) => marks.push(MarkpenMark { char_idx: chars, color: mark.color.clone(), utf16_pos: mark.utf16_pos.map(|_| at) }),
                Item::TagStart(index, tag) => tags.push((*index, RangeTag { start: at, end: at, ..tag.clone() }, false)),
                Item::TagEnd(index) => {
                    if let Some(open) = tags.iter_mut().find(|(tag, _, closed)| tag == index && !*closed) {
                        open.1.end = at;
                        open.2 = true;
                    }
                }
            }
            at += units;
        }
        if shapes.last().is_none_or(|run| run.char_shape_id != self.end_shape) {
            shapes.push(CharShapeRef { start_pos: at, char_shape_id: self.end_shape });
        }
        ranges.sort_by_key(|range| (range.start_char_idx, range.control_idx));
        paragraph.text = text;
        paragraph.char_offsets = offsets;
        if !(paragraph.char_shapes.is_empty() && shapes.len() == 1 && shapes[0].char_shape_id == 0) {
            paragraph.char_shapes = shapes;
        }
        if had_tabs {
            paragraph.tab_extended = tabs;
        }
        if had_data || data.iter().any(Option::is_some) {
            paragraph.ctrl_data_records = data;
        }
        paragraph.controls = controls;
        paragraph.field_ranges = ranges;
        paragraph.orphan_field_ends = orphans;
        paragraph.title_marks = titles;
        paragraph.markpen_marks = marks;
        paragraph.range_tags = tags.into_iter().filter(|(_, tag, closed)| *closed && tag.start < tag.end).map(|(_, tag, _)| tag).collect();
        paragraph.char_count = u32::try_from((i64::from(at) + self.count_offset).max(1)).unwrap_or(1);
        paragraph.has_para_text = at > 0 || paragraph.has_para_text;
        paragraph.invalidate_layout_inputs();
    }

    /// A new control id.
    pub(super) fn fresh_id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id - 1
    }

    /// The row index of text character `index`, or the row's end.
    pub(super) fn text_slot(&self, index: usize) -> usize {
        self.slots.iter().enumerate().filter(|(_, slot)| slot.is_text()).nth(index).map_or(self.slots.len(), |(place, _)| place)
    }

    /// Where new text or a new control at character `index` goes: right after the character before
    /// it and the fields that end there, or, at the start, before the first character and the
    /// fields that begin there (after the 구역·단 정의 and other controls).
    pub(super) fn insertion_slot(&self, index: usize) -> usize {
        match index.checked_sub(1) {
            Some(before) => {
                let mut slot = (self.text_slot(before) + 1).min(self.slots.len());
                while matches!(self.slots.get(slot).map(|slot| &slot.item), Some(Item::End { .. } | Item::OrphanEnd(_))) {
                    slot += 1;
                }
                slot
            }
            None => {
                let mut slot = self.text_slot(0);
                while slot > 0 && matches!(&self.slots[slot - 1].item, Item::Control { item, .. } if matches!(item.as_ref(), Control::Field(_))) {
                    slot -= 1;
                }
                slot
            }
        }
    }

    /// Takes the 쪽 번호 whose blanks are among the characters `start..end` out and gives how many
    /// went.
    pub(super) fn take_numbers(&mut self, start: usize, end: usize) -> usize {
        let (first, last) = (self.text_slot(start), self.text_slot(end));
        let before = self.slots.len();
        let mut index = 0;
        self.slots.retain(|slot| {
            let inside = (first..last).contains(&index);
            index += 1;
            !(inside && matches!(&slot.item, Item::Control { blank: true, item, .. } if super::cell_page_numbers::is_page_number(item)))
        });
        before - self.slots.len()
    }

    /// The row from `slot` on as one of its own; this one ends there.
    pub(super) fn split_off(&mut self, slot: usize) -> Flow {
        let slots = self.slots.split_off(slot.min(self.slots.len()));
        let tail = Flow { slots, end_shape: self.end_shape, next_id: self.next_id, count_offset: self.count_offset };
        self.end_shape = self.shape_near(self.slots.len());
        tail
    }

    /// `other`'s row after this one, its controls numbered anew.
    pub(super) fn append(&mut self, other: Flow) {
        let moved = self.next_id;
        self.next_id += other.next_id;
        self.end_shape = other.end_shape;
        self.slots.extend(other.slots.into_iter().map(|mut slot| {
            match &mut slot.item {
                Item::Control { id, .. } | Item::End { id, .. } => *id += moved,
                _ => {}
            }
            slot
        }));
    }

    /// Takes the plain characters `start..end` out and puts `text` where they stood; controls
    /// between them stay. New characters take the first old one's shape (or the one before an
    /// insertion). Returns false when an 자동 번호 stands in the range.
    pub(super) fn replace_text(&mut self, start: usize, end: usize, text: &str) -> bool {
        let first = if start == end { self.insertion_slot(start) } else { self.text_slot(start) };
        let last = self.text_slot(end);
        if end > start && self.slots[first..last].iter().any(|slot| matches!(slot.item, Item::Control { blank: true, .. })) {
            return false;
        }
        let shape = match (start == end, first.checked_sub(1)) {
            (false, _) => self.slots.get(first).map_or(self.end_shape, |slot| slot.shape),
            (true, Some(before)) => self.slots.get(before).map_or(self.end_shape, |slot| slot.shape),
            (true, None) => self.slots.first().map_or(self.end_shape, |slot| slot.shape),
        };
        if end > start {
            let mut kept = Vec::with_capacity(last - first);
            for slot in self.slots.drain(first..last) {
                if !matches!(slot.item, Item::Char { .. }) {
                    kept.push(slot);
                }
            }
            self.slots.splice(first..first, kept);
        }
        let new = text.chars().map(|ch| Slot { item: Item::Char { ch, tab: None }, shape });
        self.slots.splice(first..first, new);
        true
    }

    /// Gives the characters `start..end` the shapes `change` makes of theirs.
    pub(super) fn reshape(&mut self, start: usize, end: usize, change: &mut dyn FnMut(u32) -> u32) {
        let (first, last) = (self.text_slot(start), self.text_slot(end));
        for slot in self.slots.get_mut(first..last).into_iter().flatten().filter(|slot| slot.is_text()) {
            slot.shape = change(slot.shape);
        }
    }

    /// The text range of the field `id`, in characters.
    pub(super) fn field_text(&self, id: usize) -> Option<(usize, usize)> {
        let begin = self.slots.iter().position(|slot| matches!(&slot.item, Item::Control { id: at, .. } if *at == id))?;
        let end = self.slots.iter().position(|slot| matches!(&slot.item, Item::End { id: at, .. } if *at == id))?;
        let count = |to: usize| self.slots[..to].iter().filter(|slot| slot.is_text()).count();
        (begin < end).then(|| (count(begin), count(end)))
    }

    /// Takes control `id` out, with its field end; `with_text` also takes the text and the
    /// controls between them. Returns whether it was there.
    pub(super) fn remove_control(&mut self, id: usize, with_text: bool) -> bool {
        let Some(begin) = self.slots.iter().position(|slot| matches!(&slot.item, Item::Control { id: at, .. } if *at == id)) else { return false };
        let end = self.slots.iter().position(|slot| matches!(&slot.item, Item::End { id: at, .. } if *at == id));
        if let Some(end) = end.filter(|end| *end > begin) {
            self.slots.remove(end);
            if with_text {
                let inner: Vec<Slot> = self.slots.drain(begin + 1..end).filter(|slot| {
                    matches!(slot.item, Item::Mark(_) | Item::TagStart(..) | Item::TagEnd(_) | Item::OrphanEnd(_))
                }).collect();
                self.slots.splice(begin + 1..begin + 1, inner);
            }
        }
        self.slots.remove(begin);
        self.drop_unpaired();
        true
    }

    /// Field ends whose beginning went with the text around it go too, and the other way round.
    fn drop_unpaired(&mut self) {
        let begins: Vec<usize> = self.slots.iter().filter_map(|slot| match &slot.item { Item::Control { id, .. } => Some(*id), _ => None }).collect();
        self.slots.retain(|slot| !matches!(&slot.item, Item::End { id, .. } if !begins.contains(id)));
    }

    /// The shape a new character takes at row index `slot`.
    pub(super) fn shape_near(&self, slot: usize) -> u32 {
        slot.checked_sub(1).and_then(|before| self.slots.get(before)).or_else(|| self.slots.get(slot)).map_or(self.end_shape, |near| near.shape)
    }
}
