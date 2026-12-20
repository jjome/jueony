//! 변경 내용 추적 on the shown page: where tracked changes are, moving between them, applying or
//! refusing them, and changing the view.

use super::*;
use std::rc::Rc;

use jueony_editor_native::tracked_changes::{TrackChoice, TrackStatus, TrackedChange, TrackedKind};

/// A stretch of text on the shown page: left, top, right, height in page DIPs, and whose it is
/// (the author's place among the document's). With true its text runs down the page.
pub(crate) type ChangeLine = ([f32; 4], usize, bool);

/// One 변경 안내문 beside the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ChangeNote {
    /// Where its line starts: x, line top and line height in page DIPs.
    pub(crate) anchor: [f32; 3],
    pub(crate) title: String,
    pub(crate) text: String,
    pub(crate) author: usize,
}

/// What is drawn for the tracked changes of the shown page.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ChangeMarks {
    pub(crate) inserted: Vec<ChangeLine>,
    /// Struck-out text; a box without width is a place where text went.
    pub(crate) deleted: Vec<ChangeLine>,
    pub(crate) formats: Vec<ChangeLine>,
    /// Changed lines, top and bottom in page DIPs, for the bar beside them.
    pub(crate) bars: Vec<[f32; 2]>,
    /// Changed lines of vertical text, left and right in page DIPs, for the bar over them.
    pub(crate) level_bars: Vec<[f32; 2]>,
    pub(crate) notes: Vec<ChangeNote>,
}

/// Which kinds of change the chosen view points out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShownChanges {
    /// 삽입 및 삭제.
    pub(crate) text: bool,
    /// 서식.
    pub(crate) formats: bool,
    /// 안내문에 표시.
    pub(crate) notes: bool,
}

thread_local! {
    /// The changes of the revision last asked for.
    static CHANGES: std::cell::RefCell<Option<(DocumentVersion, Rc<Vec<TrackedChange>>)>> = const { std::cell::RefCell::new(None) };
    /// The change last stepped to.
    static CURRENT: std::cell::Cell<Option<(DocumentVersion, u32)>> = const { std::cell::Cell::new(None) };
}

fn kind_name(kind: TrackedKind) -> &'static str {
    match kind {
        TrackedKind::Inserted => "삽입",
        TrackedKind::Deleted => "삭제",
        TrackedKind::CharacterShape => "글자 모양",
        TrackedKind::ParagraphShape => "문단 모양",
        TrackedKind::Object => "표·개체",
    }
}

impl Preview {
    /// Every editable body paragraph's text, in order; at most a few thousand paragraphs.
    pub(crate) fn body_paragraph_texts(&self) -> Vec<(Paragraph, String)> {
        let mut texts = Vec::new();
        for section in 0.. {
            if self.editor.paragraph(self.version, Paragraph { section, index: 0 }).is_err() {
                break;
            }
            for index in 0.. {
                let paragraph = Paragraph { section, index };
                let Ok(text) = self.editor.paragraph(self.version, paragraph) else { break };
                texts.push((paragraph, text.to_owned()));
                if texts.len() >= 4000 {
                    return texts;
                }
            }
        }
        texts
    }

    pub(crate) fn track_status(&self) -> TrackStatus {
        self.editor.track_status(self.version).unwrap_or_default()
    }

    pub(crate) fn tracked_changes(&self) -> Rc<Vec<TrackedChange>> {
        let version = self.version;
        if let Some(known) = CHANGES.with_borrow(|known| known.as_ref().filter(|(at, _)| *at == version).map(|(_, changes)| changes.clone())) {
            return known;
        }
        let changes = Rc::new(self.editor.tracked_changes(version).unwrap_or_default());
        CHANGES.set(Some((version, changes.clone())));
        changes
    }

    /// What to draw for the shown page.
    pub(crate) fn change_marks(&self, shown: ShownChanges) -> ChangeMarks {
        let mut marks = ChangeMarks::default();
        let status = self.track_status();
        let Some(page) = self.page().map(|page| page.index) else { return marks };
        if !status.tracked || status.view.plain {
            return marks;
        }
        let changes = self.tracked_changes();
        let mut authors: Vec<&str> = Vec::new();
        // A change of an object may have a stretch in each of many cells, but one 안내문.
        let mut noted: Vec<u32> = Vec::new();
        for change in changes.iter() {
            let author = authors.iter().position(|name| *name == change.author).unwrap_or_else(|| {
                authors.push(&change.author);
                authors.len() - 1
            });
            let object = change.kind == TrackedKind::Object;
            let format = object || matches!(change.kind, TrackedKind::CharacterShape | TrackedKind::ParagraphShape);
            if if format { !shown.formats } else { !shown.text } {
                continue;
            }
            let lines: Vec<[f32; 4]> = change.boxes.iter().filter(|(at, _)| *at == page).map(|(_, line)| *line).collect();
            for &[left, top, right, height] in &lines {
                let (bars, bar) = if change.turned { (&mut marks.level_bars, [left, right]) } else { (&mut marks.bars, [top, top + height]) };
                if bars.last() != Some(&bar) {
                    bars.push(bar);
                }
            }
            if !change.hidden {
                let target = match change.kind {
                    TrackedKind::Inserted => &mut marks.inserted,
                    TrackedKind::Deleted => &mut marks.deleted,
                    _ => &mut marks.formats,
                };
                // A paragraph's own change has no text to mark; its bar and 안내문 show it.
                if change.kind != TrackedKind::ParagraphShape {
                    target.extend(lines.iter().map(|line| (*line, author, change.turned)));
                }
            }
            let first = change.boxes.first().filter(|(at, _)| *at == page && !(object && noted.contains(&change.id)));
            if let (true, true, Some((_, [left, top, right, height]))) = (shown.notes, change.hidden || format, first) {
                noted.push(change.id);
                let text = if object && !change.text.is_empty() {
                    format!("{}: {}", change.note, change.text)
                } else if format {
                    change.note.clone()
                } else {
                    change.text.trim_end_matches('\n').replace('\n', "↵ ")
                };
                let text = if text.is_empty() { "문단 나누기".to_owned() } else { text };
                let [_, month, day, hour, minute] = change.time;
                marks.notes.push(ChangeNote {
                    anchor: [if change.hidden { *left } else { *right }, *top, *height],
                    title: format!("{} · {} {month}/{day} {hour:02}:{minute:02}", kind_name(change.kind), change.author),
                    text,
                    author,
                });
            }
        }
        marks
    }

    /// Runs a tracking change that makes a new revision; the caret stays where it can. False when
    /// nothing changed.
    pub(crate) fn change_tracking(
        &mut self, change: impl FnOnce(&mut Jueony, DocumentVersion) -> Result<DocumentVersion, DocumentError>,
    ) -> Result<bool, DocumentError> {
        let version = change(&mut self.editor, self.version)?;
        if version == self.version {
            return Ok(false);
        }
        let mut caret = self.caret;
        while self.editor.paragraph(version, caret.paragraph).is_err() && caret.paragraph.index > 0 {
            caret = TextPosition { paragraph: Paragraph { index: caret.paragraph.index - 1, ..caret.paragraph }, byte: usize::MAX };
        }
        caret.byte = match self.editor.paragraph(version, caret.paragraph) {
            Ok(text) => {
                let byte = caret.byte.min(text.len());
                (0..=byte).rev().find(|byte| text.is_char_boundary(*byte)).unwrap_or(0)
            }
            Err(_) => 0,
        };
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(true)
    }

    /// The same for a change that is no edit of the document: a saved document stays saved.
    pub(crate) fn change_track_view(&mut self, view: jueony_editor_native::tracked_changes::TrackView) {
        let saved = !self.has_unsaved_changes();
        if self.change_tracking(|editor, version| editor.set_track_view(version, view)) == Ok(true) && saved {
            self.saved_version = Some(self.version);
        }
    }

    /// The caret's line on its page.
    fn caret_line(&self) -> Option<(u32, f32, f32, f32)> {
        if let Some(cell) = self.cell_focus {
            let rect = self.editor.cell_caret_rect(self.version, cell.caret).ok()?;
            return Some((rect.page_index, rect.x as f32, rect.y as f32, rect.height as f32));
        }
        let rect = self.editor.caret_rect(self.version, self.caret).ok()?;
        Some((rect.page_index, rect.x as f32, rect.y as f32, rect.height as f32))
    }

    /// The change stepped to last, or the one the caret touches.
    pub(crate) fn change_at_caret(&self) -> Option<u32> {
        if let Some((_, id)) = CURRENT.get().filter(|(version, _)| *version == self.version) {
            return Some(id);
        }
        let (page, x, y, height) = self.caret_line()?;
        let changes = self.tracked_changes();
        // Text inside a changed cell goes before the cell's own change.
        let objects = |object: bool| changes.iter().filter(move |change| (change.kind == TrackedKind::Object) == object);
        objects(false).chain(objects(true)).find(|change| change.boxes.iter().any(|(at, [left, top, right, length])| {
            if change.turned {
                return *at == page && (*left - x).abs() < height / 2.0 && *top - 1.5 <= y && y <= *top + *length + 1.5;
            }
            *at == page && (*top - y).abs() < height / 2.0 && *left - 1.5 <= x && x <= *right + 1.5
        })).map(|change| change.id)
    }

    /// 이전/다음 변경 내용: shows and selects the neighbouring change, going round at the ends.
    /// `None` without changes; the bounds are there for changes in the body.
    pub(crate) fn step_tracked_change(&mut self, forward: bool) -> Option<Option<[BodyCaretRect; 2]>> {
        let changes = self.tracked_changes();
        // One stop for each change, at its first stretch.
        let mut stops: Vec<&TrackedChange> = Vec::new();
        for change in changes.iter() {
            if !stops.iter().any(|stop| stop.id == change.id) {
                stops.push(change);
            }
        }
        if stops.is_empty() {
            return None;
        }
        let current = CURRENT.get().filter(|(version, _)| *version == self.version)
            .and_then(|(_, id)| stops.iter().position(|stop| stop.id == id));
        let caret = (vec![self.caret.paragraph.section, self.caret.paragraph.index],
            self.editor.paragraph(self.version, self.caret.paragraph).ok()
                .and_then(|text| text.get(..self.caret.byte)).map_or(0, |text| text.chars().count()));
        let index = match (current, forward) {
            (Some(index), true) => (index + 1) % stops.len(),
            (Some(index), false) => (index + stops.len() - 1) % stops.len(),
            (None, true) => stops.iter().position(|stop| (stop.place.clone(), stop.start) >= caret).unwrap_or(0),
            (None, false) => stops.iter().rposition(|stop| (stop.place.clone(), stop.start) < caret).unwrap_or(stops.len() - 1),
        };
        let stop = stops[index];
        let (id, place, start, end) = (stop.id, stop.place.clone(), stop.start, stop.end);
        let page = stop.boxes.first().map(|(page, _)| *page);
        let notice = format!("변경 내용 {}개 중 {}번째입니다. {} · {}", stops.len(), index + 1, kind_name(stop.kind), stop.author);
        let bounds = match place.as_slice() {
            [section, paragraph] => {
                let paragraph = Paragraph { section: *section, index: *paragraph };
                let range = self.editor.paragraph(self.version, paragraph).ok().map(|text| {
                    let byte = |at: usize| text.char_indices().nth(at).map_or(text.len(), |(byte, _)| byte);
                    TextRange { paragraph, bytes: byte(start)..byte(end) }
                });
                range.and_then(|range| self.select_search_range(&range, true).ok())
            }
            _ => {
                if let Some(page) = page
                    && self.page().is_none_or(|shown| shown.index != page)
                    && let Ok(shown) = document_page(&self.editor, self.version, page)
                {
                    self.page = Some(shown);
                }
                None
            }
        };
        self.show_notice(notice);
        CURRENT.set(Some((self.version, id)));
        Some(bounds)
    }

    /// 적용 or 적용 안 함 for `choice`. False when there was nothing to change.
    pub(crate) fn resolve_tracked(&mut self, choice: &TrackChoice, apply: bool) -> Result<bool, DocumentError> {
        CURRENT.set(None);
        self.change_tracking(|editor, version| editor.resolve_tracked(version, choice, apply))
    }

    /// Before Delete or BackSpace: the caret leaves deleted text that is still shown, so the key
    /// reaches the next text that is not.
    pub(crate) fn leave_tracked_deletion(&mut self, back: bool) {
        if !self.track_status().tracked {
            return;
        }
        if let Some(cell) = self.cell_focus {
            if cell.anchor.is_some_and(|anchor| anchor != cell.caret.byte) {
                return;
            }
            let at = DocumentSourceLocation::Cell(cell.caret.paragraph);
            if let Some(byte) = self.editor.past_tracked_deletion(self.version, at, cell.caret.byte, back) {
                self.cell_focus = Some(CellFocus { caret: CellTextPosition { byte, ..cell.caret }, anchor: None });
            }
            return;
        }
        if self.selection.anchor().is_some_and(|anchor| anchor != self.caret) {
            return;
        }
        let at = DocumentSourceLocation::Body(self.caret.paragraph);
        if let Some(byte) = self.editor.past_tracked_deletion(self.version, at, self.caret.byte, back) {
            self.caret.byte = byte;
            self.selection.clear();
        }
    }

    /// The document with every change applied, for 최종본 함께 저장.
    pub(crate) fn final_copy_bytes(&self) -> Option<Vec<u8>> {
        let format = self.preferred_format();
        let bytes = self.editor.encode_document(self.version, format).ok()?;
        let mut copy = jueony_editor_native::open();
        let version = copy.open_document(&bytes).ok()?;
        let version = copy.resolve_tracked(version, &TrackChoice::All, true).ok()?;
        copy.encode_document(version, format).ok()
    }

    pub(crate) fn tracking_password_matches(&self, password: &str) -> bool {
        self.editor.track_password_matches(self.version, password).unwrap_or(false)
    }

    pub(crate) fn kept_versions(&self) -> Vec<jueony_editor_native::tracked_changes::KeptVersion> {
        self.editor.kept_versions(self.version).unwrap_or_default()
    }

    pub(crate) fn kept_version_bytes(&self, number: u32) -> Option<Vec<u8>> {
        self.editor.version_bytes(self.version, number).ok()
    }

    /// The bytes of a kept version as a new untitled document, under the 열기 암호 of this one.
    pub(crate) fn kept_version_document(&self, bytes: &[u8], format: jueony_editor_native::DocumentFormat) -> Result<Self, DocumentError> {
        let password = self.editor.password_for_copy(self.version);
        let mut preview = Self::new_reviewed_document_copy(bytes, format)?;
        if let Some(password) = &password {
            preview.editor.protect_copy(preview.version, password)?;
        }
        Ok(preview)
    }

    /// The document as a file of its own format, for 문서 비교 and 버전 비교.
    pub(crate) fn own_document_bytes(&self) -> Option<Vec<u8>> {
        self.editor.encode_document(self.version, self.preferred_format()).ok()
    }
}
