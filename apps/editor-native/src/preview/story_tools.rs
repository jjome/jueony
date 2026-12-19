//! What 조판 부호 지우기, 필드 지우기, 찾아가기 and 상용구's page numbers read and change in the
//! document in front. 차례 and 참고 문헌 are in `story_lists`.

use super::*;
use jueony_editor_native::story_edits::{
    StoryAddress, StoryControl, StoryEdit, StoryEditOutcome, StoryFormat, StoryKind, StoryParagraphInfo, STORY_CONTROL_LABELS,
};

/// A 조판 부호 of the document: where it stands, for showing it and taking it out.
#[derive(Clone, Debug)]
pub(crate) struct MarkPlace {
    info: StoryParagraphInfo,
    pub(crate) control: StoryControl,
}

/// A field of one or more paragraphs: the infos it begins and ends in and its control.
pub(super) struct Block {
    pub(super) first: usize,
    pub(super) last: usize,
    pub(super) control: StoryControl,
}

/// What 찾아가기 and its 이전·다음 buttons move by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum BrowseBy {
    #[default]
    Page,
    Section,
    Line,
    Style(u8),
    Code(String),
    Bookmark,
}

/// A piece of a 상용구 항목.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ItemPart {
    Text(String),
    Page,
    Total,
}

/// Section, body paragraph and byte, in document order.
type BodyOrder = (usize, usize, usize);

fn body_key(at: TextPosition) -> BodyOrder {
    (at.paragraph.section, at.paragraph.index, at.byte)
}

/// The list a paragraph stands in: its place without its own index.
fn list_of(place: &StoryAddress) -> StoryAddress {
    let mut key = place.clone();
    match key.steps.last_mut() {
        Some(step) => step.2 = 0,
        None => key.root = 0,
    }
    key
}

/// The fields of `infos`, paired inside their own lists.
pub(super) fn blocks(infos: &[StoryParagraphInfo]) -> Vec<Block> {
    let mut found = Vec::new();
    let mut open: Vec<(StoryAddress, usize, StoryControl)> = Vec::new();
    for (index, info) in infos.iter().enumerate() {
        let key = list_of(&info.place);
        for _ in 0..info.ends {
            if let Some(at) = open.iter().rposition(|(owner, _, _)| *owner == key) {
                let (_, first, control) = open.remove(at);
                found.push(Block { first, last: index, control });
            }
        }
        for control in info.controls.iter().filter(|control| control.is_field) {
            match control.text {
                Some(_) => found.push(Block { first: index, last: index, control: control.clone() }),
                None => open.push((key.clone(), index, control.clone())),
            }
        }
    }
    found.sort_by_key(|block| (block.first, block.control.slot));
    found
}

impl Preview {
    pub(crate) fn document_styles(&self) -> Vec<(u8, String, bool)> {
        self.editor.story_styles(self.version).unwrap_or_default()
    }

    /// 문서 속성's names and values.
    pub(crate) fn document_properties(&self) -> Vec<(String, String)> {
        self.editor.document_properties(self.version).unwrap_or_default()
    }

    /// The caret's paragraph and byte as a story place: in the body, or in a body table's cell.
    pub(super) fn caret_story(&self) -> Option<(StoryAddress, usize)> {
        if let Some(cell) = self.cell_focus {
            let address = self.editor.cell_story_address(self.version, cell.caret.paragraph).ok().flatten()?;
            return Some((address, self.active_byte()));
        }
        if self.cell_view_active() {
            return None;
        }
        Some((body_story(self.caret.paragraph), self.caret.byte))
    }

    /// The marks in the block, in the chosen object, or in the whole document: those that can go.
    fn marks_in_area(&self) -> Vec<MarkPlace> {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        let object = self.focused_object();
        let block = self.text_table_selection().map(|(from, to)| {
            let (from, to) = (body_key(from), body_key(to));
            (from.min(to), from.max(to))
        });
        // Where the controls of each body paragraph stand, for the block's edges.
        let bytes: std::collections::HashMap<BodyOrder, usize> = infos.iter()
            .filter(|info| info.kind == StoryKind::Body)
            .flat_map(|info| info.controls.iter().map(|control| ((info.place.section, info.place.root, control.slot), control.byte)))
            .collect();
        let inside = |info: &StoryParagraphInfo, control: &StoryControl| {
            let place = &info.place;
            if let Some(object) = &object {
                return place.section == object.anchor.section && place.root == object.anchor.index && place.master.is_none()
                    && place.steps.first().is_some_and(|step| step.0 == object.control);
            }
            let Some((from, to)) = block else { return true };
            if place.master.is_some() {
                return false;
            }
            let byte = match place.steps.first() {
                Some(step) => bytes.get(&(place.section, place.root, step.0)).copied().unwrap_or(0),
                None => control.byte,
            };
            let at = (place.section, place.root, byte);
            from <= at && at <= to
        };
        let mut found = Vec::new();
        for info in &infos {
            let first = info.place.root == 0 && info.place.steps.is_empty() && info.place.master.is_none();
            for control in &info.controls {
                // The document's first 구역 and each section's own columns always stay.
                let section = control.label == "구역 시작";
                let stays = first && (control.label == "새 단 정의" || section && info.place.section == 0)
                    || section && info.place.master.is_some();
                if !stays && inside(info, control) {
                    found.push(MarkPlace { info: info.clone(), control: control.clone() });
                }
            }
        }
        found
    }

    /// Every name 조판 부호 지우기 lists and how many the area holds.
    pub(crate) fn control_kinds(&self) -> Vec<(String, usize)> {
        let marks = self.marks_in_area();
        STORY_CONTROL_LABELS.iter().map(|label| ((*label).to_owned(), marks.iter().filter(|mark| mark.control.label == *label).count())).collect()
    }

    /// The area's marks of the chosen names, in document order.
    pub(crate) fn marks_of(&self, labels: &[String]) -> Vec<MarkPlace> {
        self.marks_in_area().into_iter().filter(|mark| labels.contains(&mark.control.label)).collect()
    }

    /// Shows the page a mark is on, marked or selected, for 하나씩 확인하고 지우기.
    pub(crate) fn show_mark(&mut self, mark: &MarkPlace) -> Option<[BodyCaretRect; 2]> {
        let mut bytes = mark.control.text.clone().unwrap_or(mark.control.byte..mark.control.byte);
        if bytes.is_empty() {
            // A mark without text shows by the character after it.
            let after = mark.info.text.get(bytes.start..).and_then(|rest| rest.chars().next()).map_or(0, char::len_utf8);
            bytes.end += after;
        }
        let (bounds, fragments) = self.show_story_place(&mark.info, &bytes, true)?;
        if !fragments.is_empty() {
            self.mark_found(&mark.info.place, bytes, fragments);
        }
        Some(bounds)
    }

    pub(crate) fn mark_place_name(mark: &MarkPlace) -> &'static str {
        cell_search::place_name(mark.info.kind)
    }

    /// Takes the marks out as one edit; returns how many went and how many stayed.
    pub(crate) fn remove_marks(&mut self, marks: &[MarkPlace], keep_text: Option<bool>) -> Result<(usize, usize), DocumentError> {
        let targets = marks.iter().map(|mark| (mark.info.place.clone(), mark.control.slot)).collect();
        let outcome = self.change_story(&StoryEdit::RemoveControls { targets, keep_text })?;
        Ok((outcome.changed, outcome.kept))
    }

    pub(super) fn change_story(&mut self, edit: &StoryEdit) -> Result<StoryEditOutcome, DocumentError> {
        let (version, outcome) = self.editor.apply_story_edit(self.version, edit)?;
        if version != self.version {
            self.after_story_edit(version);
        }
        Ok(outcome)
    }

    /// The field the caret stands in, the innermost one.
    pub(crate) fn field_at_caret(&self) -> Option<MarkPlace> {
        let (place, byte) = self.caret_story()?;
        let infos = self.editor.story_paragraphs(self.version).ok()?;
        let here = infos.iter().position(|info| info.place == place)?;
        let list = list_of(&place);
        let mut holding: Vec<Block> = blocks(&infos).into_iter().filter(|block| match &block.control.text {
            Some(text) => block.first == here && text.start <= byte && byte <= text.end,
            None => block.first <= here && here <= block.last && list_of(&infos[block.first].place) == list,
        }).collect();
        // The shortest one.
        holding.sort_by_key(|block| (block.last - block.first, block.control.text.as_ref().map_or(usize::MAX, |text| text.len())));
        let block = holding.into_iter().next()?;
        Some(MarkPlace { info: infos[block.first].clone(), control: block.control })
    }

    /// The area's fields, for 필드 지우기.
    pub(crate) fn fields_in_area(&self) -> Vec<MarkPlace> {
        self.marks_in_area().into_iter().filter(|mark| mark.control.is_field).collect()
    }

    /// Every field of the document.
    pub(crate) fn document_fields(&self) -> Vec<MarkPlace> {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        infos.iter().flat_map(|info| {
            info.controls.iter().filter(|control| control.is_field).map(|control| MarkPlace { info: info.clone(), control: control.clone() })
        }).collect()
    }

    /// Whether a block or an object limits what is taken out.
    pub(crate) fn has_marked_area(&self) -> bool {
        self.text_table_selection().is_some() || self.focused_object().is_some()
    }

    /// Text and page numbers one after another at the caret, as one edit: in the body, or in a
    /// body table's cell.
    pub(crate) fn put_story_items(&mut self, parts: &[ItemPart]) -> Result<(), DocumentError> {
        if !self.can_insert_mail_merge_field() {
            return Err(DocumentError::Unsupported);
        }
        let (place, start) = self.caret_story().ok_or(DocumentError::Unsupported)?;
        let mut byte = start;
        let mut edits = Vec::new();
        for part in parts {
            match part {
                ItemPart::Page | ItemPart::Total => {
                    edits.push(StoryEdit::InsertPageNumber { at: (place.clone(), byte), total: *part == ItemPart::Total });
                    byte += 1;
                }
                ItemPart::Text(text) => {
                    edits.push(StoryEdit::Replace { changes: vec![(place.clone(), byte..byte, Some(text.clone()))], format: StoryFormat::default() });
                    byte += text.len();
                }
            }
        }
        self.put_at_caret(&StoryEdit::Many(edits), byte - start)
    }

    /// Makes an edit that puts `length` bytes in at the caret, and moves the caret past them.
    pub(super) fn put_at_caret(&mut self, edit: &StoryEdit, length: usize) -> Result<(), DocumentError> {
        let cell = self.cell_focus.map(|cell| CellTextPosition { byte: self.active_byte() + length, ..cell.caret });
        let (version, _) = self.editor.apply_story_edit(self.version, edit)?;
        self.cancel_pending_input();
        match cell {
            Some(after) => self.publish_cell_caret(version, after),
            None => {
                let caret = TextPosition { byte: self.caret.byte + length, ..self.caret };
                self.apply_edit(Ok(EditReceipt { version, caret }));
            }
        }
        Ok(())
    }

    /// Where each line of the body starts.
    pub(crate) fn line_starts(&self) -> Vec<TextPosition> {
        self.editor.body_line_starts(self.version).unwrap_or_default()
    }

    /// Which of `starts` the caret's line is.
    pub(crate) fn current_line(&self, starts: &[TextPosition]) -> usize {
        let caret = body_key(self.caret);
        starts.partition_point(|at| body_key(*at) <= caret).saturating_sub(1)
    }

    /// The next place after the caret (or before it) of what `by` names.
    pub(crate) fn browse_to(&mut self, by: &BrowseBy, forward: bool) -> Result<bool, DocumentError> {
        let places = self.browse_places(by);
        let caret = body_key(self.caret);
        let found = if forward {
            places.into_iter().find(|(at, _)| *at > caret)
        } else {
            places.into_iter().rev().find(|(at, _)| *at < caret)
        };
        match found {
            Some(place) => self.go_to_story_place(place).map(|()| true),
            None => Ok(false),
        }
    }

    /// Goes to the first place of what `by` names after the caret, else the first in the document.
    pub(crate) fn go_to_first(&mut self, by: &BrowseBy) -> Result<bool, DocumentError> {
        if self.browse_to(by, true)? {
            return Ok(true);
        }
        match self.browse_places(by).into_iter().next() {
            Some(place) => self.go_to_story_place(place).map(|()| true),
            None => Ok(false),
        }
    }

    fn go_to_story_place(&mut self, ((section, index, byte), mark): (BodyOrder, Option<MarkPlace>)) -> Result<(), DocumentError> {
        self.go_to_body_position(TextPosition { paragraph: Paragraph { section, index }, byte })?;
        if let Some(mark) = mark.filter(|mark| mark.info.kind != StoryKind::Body) {
            self.show_mark(&mark);
        }
        Ok(())
    }

    /// Body places in order; a mark inside an object stands where its body paragraph does.
    fn browse_places(&self, by: &BrowseBy) -> Vec<(BodyOrder, Option<MarkPlace>)> {
        let mut places: Vec<(BodyOrder, Option<MarkPlace>)> = match by {
            BrowseBy::Page => (0..self.page_count().unwrap_or(0)).filter_map(|page| self.page_start_position(page).ok())
                .map(|at| (body_key(at), None)).collect(),
            BrowseBy::Section => (0..self.body_section_count()).map(|section| ((section, 0, 0), None)).collect(),
            BrowseBy::Line => self.line_starts().into_iter().map(|at| (body_key(at), None)).collect(),
            BrowseBy::Bookmark => self.editor.body_bookmarks(self.version).unwrap_or_default().iter()
                .map(|mark| (body_key(mark.position), None)).collect(),
            BrowseBy::Style(id) => self.style_places(*id).into_iter().map(|at| (at, None)).collect(),
            BrowseBy::Code(label) => {
                let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
                let mut found = Vec::new();
                for info in infos.iter().filter(|info| info.place.master.is_none()) {
                    for control in info.controls.iter().filter(|control| control.label == *label) {
                        let byte = if info.kind == StoryKind::Body { control.byte } else { 0 };
                        found.push(((info.place.section, info.place.root, byte), Some(MarkPlace { info: info.clone(), control: control.clone() })));
                    }
                }
                found
            }
        };
        places.sort_by_key(|(at, _)| *at);
        places.dedup_by_key(|(at, _)| *at);
        places
    }

    /// Where a style is given: each paragraph of a paragraph style, each run of a character style.
    fn style_places(&self, id: u8) -> Vec<BodyOrder> {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        let character = self.document_styles().iter().any(|(style, _, character)| *style == id && *character);
        let format = StoryFormat { style: Some(id), ..Default::default() };
        let mut rows: Vec<(usize, Range<usize>)> = Vec::new();
        for (index, info) in infos.iter().enumerate().filter(|(_, info)| info.place.master.is_none()) {
            if character {
                rows.extend(info.text.char_indices().map(|(at, ch)| (index, at..at + ch.len_utf8())));
            } else {
                rows.push((index, 0..0));
            }
        }
        let ranges: Vec<_> = rows.iter().map(|(index, bytes)| (infos[*index].place.clone(), bytes.clone())).collect();
        let fits = self.editor.story_format_matches(self.version, &ranges, &format).unwrap_or_default();
        let mut found = Vec::new();
        let mut last: Option<(usize, usize)> = None;
        for ((index, bytes), _) in rows.into_iter().zip(fits).filter(|(_, fits)| *fits) {
            let runs_on = !bytes.is_empty() && last == Some((index, bytes.start));
            last = Some((index, bytes.end));
            if !runs_on {
                let place = &infos[index].place;
                found.push((place.section, place.root, if infos[index].kind == StoryKind::Body { bytes.start } else { 0 }));
            }
        }
        found
    }

    /// The names 찾아가기's 조판 부호 lists and how many of each the document has.
    pub(crate) fn code_names(&self) -> Vec<(String, usize)> {
        let infos = self.editor.story_paragraphs(self.version).unwrap_or_default();
        STORY_CONTROL_LABELS.iter().map(|label| {
            let count = infos.iter().flat_map(|info| &info.controls).filter(|control| control.label == *label).count();
            ((*label).to_owned(), count)
        }).collect()
    }
}

/// A body paragraph as a story place.
pub(super) fn body_story(paragraph: Paragraph) -> StoryAddress {
    StoryAddress { section: paragraph.section, master: None, root: paragraph.index, steps: Vec::new() }
}
