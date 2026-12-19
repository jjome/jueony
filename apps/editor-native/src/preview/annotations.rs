//! Memos, 각주/미주 and 양식 개체 of the open document for the editing screen: which one the caret
//! is in, stepping from one to the next from anywhere, putting them in, and changing them.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::memo_boxes::{AnnotationMarks, MemoMark, MemoPaint};
use jueony_editor_native::annotations::{
    AnnotationEdit, Annotations, ControlPlace, FormData, FormFont, FormView, MemoShape, MemoView, NoteView, PageAnnotations, PageBox,
};
use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::{CommentParagraph, EditedStory, HiddenCommentAddress, StoryParagraph};

type Owner = (Arc<()>, DocumentVersion);

#[derive(Default)]
struct Read {
    all: Option<(Owner, Rc<Annotations>)>,
    page: Option<(Owner, u32, Rc<PageAnnotations>)>,
}

thread_local! {
    /// What was last read, kept until the document changes.
    static READ: RefCell<Read> = RefCell::default();
    /// The memo whose text is being typed in its box.
    static TYPED_MEMO: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    /// 양식 편집 상태: a click chooses a form object instead of using it.
    static FORM_DESIGN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The chosen form objects and the document they are in.
    static CHOSEN_FORMS: RefCell<Option<(Owner, Vec<ControlPlace>)>> = const { RefCell::new(None) };
}

pub(crate) fn set_typed_memo(field: Option<u32>) {
    TYPED_MEMO.set(field);
}

pub(crate) fn form_design() -> bool {
    FORM_DESIGN.get()
}

pub(crate) fn set_form_design(on: bool) {
    FORM_DESIGN.set(on);
    if !on {
        CHOSEN_FORMS.set(None);
    }
}

/// Reading order of a place in the document: the body paragraph, then its tables and boxes after
/// its own text.
fn order(paragraph: &CommentParagraph, byte: usize) -> Vec<usize> {
    let host = |anchor: Paragraph| vec![anchor.section, anchor.index];
    match paragraph {
        // 바탕쪽 and 머리말/꼬리말 come before the section's body.
        CommentParagraph::Whole(EditedStory::MasterPage { section, .. }) => vec![*section, 0, 0, byte],
        CommentParagraph::Whole(EditedStory::HeaderFooter(address)) => vec![address.anchor.section, 0, 0, byte],
        CommentParagraph::Whole(EditedStory::TextBox(place)) => vec![place.anchor.section, place.anchor.index, 1, place.control, byte],
        CommentParagraph::Body(anchor) => [host(*anchor), vec![0, byte]].concat(),
        CommentParagraph::Story(StoryParagraph::Cell(cell)) => [host(cell.table.anchor),
            vec![1, cell.table.control, cell.row.into(), cell.column.into(), cell.paragraph, 0, byte]].concat(),
        CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph }) =>
            [host(owner.anchor), vec![1, owner.control, 0, 0, *paragraph, 0, byte]].concat(),
        CommentParagraph::NestedCell(address) => {
            let mut key = host(address.anchor);
            for step in &address.path {
                key.extend([1, step.control, step.row.into(), step.column.into(), step.paragraph]);
            }
            key.extend([0, byte]);
            key
        }
        CommentParagraph::Story(_) => Vec::new(),
    }
}

/// The next or previous of `keys` (in any order) from `from`.
fn neighbour(keys: &[Vec<usize>], from: &[usize], forward: bool) -> Option<usize> {
    let candidates = keys.iter().enumerate();
    if forward {
        candidates.filter(|(_, key)| key.as_slice() > from).min_by(|a, b| a.1.cmp(b.1)).map(|(index, _)| index)
    } else {
        candidates.filter(|(_, key)| key.as_slice() < from).max_by(|a, b| a.1.cmp(b.1)).map(|(index, _)| index)
    }
}

impl Preview {
    fn annotation_owner(&self) -> Owner {
        (self.story_view_owner(), self.version)
    }

    /// Every memo, note and form object, read once for each version of the document.
    pub(crate) fn annotations(&self) -> Rc<Annotations> {
        let owner = self.annotation_owner();
        let known = READ.with_borrow(|read| read.all.as_ref()
            .filter(|(known, _)| Arc::ptr_eq(&known.0, &owner.0) && known.1 == owner.1).map(|(_, all)| all.clone()));
        known.unwrap_or_else(|| {
            let all = Rc::new(self.editor.annotations(self.version).unwrap_or_default());
            READ.with_borrow_mut(|read| read.all = Some((owner, all.clone())));
            all
        })
    }

    /// The memos and form objects on the shown page.
    pub(crate) fn shown_annotations(&self) -> Rc<PageAnnotations> {
        let Some(page) = self.page().map(|page| page.index) else { return Rc::default() };
        let owner = self.annotation_owner();
        let known = READ.with_borrow(|read| read.page.as_ref()
            .filter(|(known, shown, _)| Arc::ptr_eq(&known.0, &owner.0) && known.1 == owner.1 && *shown == page)
            .map(|(_, _, marks)| marks.clone()));
        known.unwrap_or_else(|| {
            let marks = Rc::new(self.editor.page_annotations(self.version, page).unwrap_or_default());
            READ.with_borrow_mut(|read| read.page = Some((owner, page, marks.clone())));
            marks
        })
    }

    /// The paragraph and byte the caret is at: in the body, a cell, a nested cell or a chosen box.
    pub(crate) fn annotation_caret(&self) -> Option<(CommentParagraph, usize)> {
        match self.hidden_comment_place() {
            Some(place) => place.ok(),
            None => Some((CommentParagraph::Body(self.caret.paragraph), self.caret.byte)),
        }
    }

    /// The memo the caret is in or beside.
    pub(crate) fn memo_at_caret(&self) -> Option<MemoView> {
        let (paragraph, byte) = self.annotation_caret()?;
        let all = self.annotations();
        let here = |memo: &&MemoView| memo.place.paragraph == paragraph && memo.bytes.start <= byte && byte <= memo.bytes.end;
        // The tightest one, when one memo is inside another.
        all.memos.iter().filter(here).min_by_key(|memo| memo.bytes.len()).cloned()
    }

    pub(crate) fn memo_of(&self, field: u32) -> Option<MemoView> {
        self.annotations().memos.iter().find(|memo| memo.field_id == field).cloned()
    }

    /// The memos drawn on the shown page and the chosen form objects there.
    pub(crate) fn annotation_marks(&self, memos: bool, guides: bool) -> AnnotationMarks {
        let shown = self.shown_annotations();
        let chosen = TYPED_MEMO.get().or_else(|| {
            let (paragraph, byte) = if shown.memos.is_empty() { return None } else { self.annotation_caret()? };
            shown.memos.iter().find(|(memo, _)| memo.place.paragraph == paragraph && memo.bytes.contains(&byte)).map(|(memo, _)| memo.field_id)
        });
        let default = MemoPaint::chosen();
        AnnotationMarks {
            memos: shown.memos.iter().filter(|_| memos).map(|(memo, boxes)| MemoMark {
                field: memo.field_id, boxes: boxes.clone(), text: memo.text.clone(),
                paint: memo.shape.as_ref().map_or(default, MemoPaint::of_shape), chosen: chosen == Some(memo.field_id),
            }).collect(),
            guides,
            chosen_forms: self.chosen_forms().iter()
                .filter_map(|place| shown.forms.iter().find(|(other, _)| other == place).map(|(_, bounds)| *bounds)).collect(),
        }
    }

    /// For 인쇄's 메모: every memo with the page and place its text begins at.
    pub(crate) fn memo_print_marks(&self) -> Vec<crate::print_extras::PrintMark> {
        if self.annotations().memos.is_empty() {
            return Vec::new();
        }
        let mut seen = Vec::new();
        let mut marks = Vec::new();
        for page in 0..self.page_count().unwrap_or(0) {
            for (memo, boxes) in self.editor.page_annotations(self.version, page).unwrap_or_default().memos {
                let Some([x, y, _, height]) = boxes.first().copied() else { continue };
                if seen.contains(&memo.field_id) {
                    continue;
                }
                seen.push(memo.field_id);
                marks.push(crate::print_extras::PrintMark::Memo {
                    page, at: [x, y, height], text: memo.text, paint: memo.shape.as_ref().map_or_else(MemoPaint::chosen, MemoPaint::of_shape),
                });
            }
        }
        marks
    }

    /// Puts the caret at `byte` of `paragraph`, showing its page.
    pub(crate) fn go_to_annotation(&mut self, place: &ControlPlace, byte: usize) -> bool {
        let version = self.version;
        self.cancel_pending_input();
        let host = match &place.paragraph {
            CommentParagraph::Body(paragraph) => {
                self.cell_view = None;
                self.text_box_focus = None;
                let at = TextPosition { paragraph: *paragraph, byte };
                if let Ok(rect) = self.editor.caret_rect(version, at) {
                    if let Ok(page) = document_page(&self.editor, version, rect.page_index) {
                        self.page = Some(page);
                    }
                }
                return self.place_body_caret(at);
            }
            CommentParagraph::Story(StoryParagraph::Cell(cell)) => {
                self.cell_view = None;
                self.text_box_focus = None;
                return self.focus_direct_cell_caret(CellTextPosition { paragraph: *cell, byte }).is_ok();
            }
            CommentParagraph::Story(StoryParagraph::TextBox { owner, .. }) => owner.anchor,
            CommentParagraph::NestedCell(address) => address.anchor,
            CommentParagraph::Story(_) | CommentParagraph::Whole(_) => return false,
        };
        if let Ok(rect) = self.editor.caret_rect(version, TextPosition { paragraph: host, byte: 0 }) {
            if let Ok(page) = document_page(&self.editor, version, rect.page_index) {
                self.page = Some(page);
            }
        }
        if let CommentParagraph::NestedCell(address) = &place.paragraph {
            return self.show_nested_cell(address, byte).is_some();
        }
        self.return_to_hidden_comment(&HiddenCommentAddress { paragraph: place.paragraph.clone(), control: place.control, byte }, version);
        self.text_box_focus.is_some()
    }

    /// The caret at `byte` of a cell paragraph of a table inside a table cell, as a click puts it.
    fn show_nested_cell(&mut self, address: &jueony_editor_native::NestedCellAddress, byte: usize) -> Option<()> {
        use jueony_editor_native::view_preferences::NestedTableOwner;
        let (first, leaf) = (address.path.first()?, address.path.last()?);
        let owners = address.path.windows(2).map(|pair| Some(NestedTableOwner {
            cell: CellCoordinate { row: pair[0].row, column: pair[0].column },
            paragraph: u32::try_from(pair[0].paragraph).ok()?, control: u32::try_from(pair[1].control).ok()?,
        })).collect::<Option<Vec<_>>>()?;
        let table = jueony_editor_native::TableAddress { anchor: address.anchor, control: first.control };
        let path = CellTablePath::new(table, &owners).ok()?;
        let location = CellViewLocation::Caret {
            cell: CellCoordinate { row: leaf.row, column: leaf.column }, paragraph: leaf.paragraph.try_into().ok()?, byte: byte.try_into().ok()?,
        };
        self.cell_view = None;
        self.set_cell_view(path, location).map(|_| ())
    }

    /// One change to memos, notes or form objects as one undo step; the caret goes to `byte` of
    /// the paragraph of `at`.
    pub(crate) fn apply_annotation(&mut self, edit: &AnnotationEdit, at: Option<(ControlPlace, usize)>) -> Result<(), DocumentError> {
        // The text stays as it was, so a caret in the body or a cell does too, and the shown page.
        let follows = self.text_box_focus.is_some() || self.merged_cell.is_some() || self.active_cell_view().is_some();
        let at = at.or_else(|| self.annotation_caret().filter(|_| follows)
            .map(|(paragraph, byte)| (ControlPlace { paragraph, control: 0 }, byte)));
        let version = self.editor.edit_annotation(self.version, edit)?;
        self.cancel_pending_input();
        match at {
            Some((place, byte)) => self.return_to_hidden_comment(
                &HiddenCommentAddress { paragraph: place.paragraph, control: place.control, byte }, version,
            ),
            None => self.refresh_story_page(version),
        }
        Ok(())
    }

    /// The text chosen for a new memo: the block in one paragraph, or just the caret.
    fn memo_target(&self) -> Option<(CommentParagraph, std::ops::Range<usize>)> {
        if let Some(focus) = self.active_cell_view().filter(|focus| !focus.path.owners().is_empty()) {
            let (address, byte) = super::body_style_selection::nested_text_position(&focus.path, focus.location)?;
            let anchor = focus.text_anchor.map_or(byte, |anchor| anchor as usize);
            return Some((CommentParagraph::NestedCell(address), anchor.min(byte)..anchor.max(byte)));
        }
        if let Some(cell) = self.cell_focus {
            let byte = cell.caret.byte;
            let anchor = cell.anchor.unwrap_or(byte);
            return Some((CommentParagraph::Story(StoryParagraph::Cell(cell.caret.paragraph)), anchor.min(byte)..anchor.max(byte)));
        }
        if self.text_box_focus.is_some() {
            let (paragraph, byte) = self.hidden_comment_place()?.ok()?;
            return Some((paragraph, byte..byte));
        }
        let paragraph = self.caret.paragraph;
        let caret = self.caret.byte;
        let bytes = match self.selection.anchor() {
            Some(anchor) if anchor.paragraph == paragraph => anchor.byte.min(caret)..anchor.byte.max(caret),
            // A block over several paragraphs gets its memo on the part in the last one.
            Some(anchor) if body_order(anchor) < body_order(self.caret) && caret > 0 => 0..caret,
            Some(_) => caret..self.editor.paragraph(self.version, paragraph).ok()?.len(),
            None => caret..caret,
        };
        Some((CommentParagraph::Body(paragraph), bytes))
    }

    /// 새 메모 over the block, or the word at the caret as Hangul does without one; gives the new
    /// memo, still empty.
    pub(crate) fn add_memo(&mut self, text: &str) -> Result<MemoView, DocumentError> {
        let (paragraph, bytes) = self.memo_target().ok_or(DocumentError::Unsupported)?;
        let created = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos() as u64 / 100) + 116_444_736_000_000_000;
        let at = (ControlPlace { paragraph: paragraph.clone(), control: 0 }, bytes.end);
        let known: Vec<u32> = self.annotations().memos.iter().map(|memo| memo.field_id).collect();
        self.apply_annotation(&AnnotationEdit::InsertMemo {
            paragraph, word: bytes.is_empty(), bytes, text: text.to_owned(), author: crate::phrases::user_name(), created,
        }, Some(at))?;
        self.annotations().memos.iter().find(|memo| !known.contains(&memo.field_id)).cloned().ok_or(DocumentError::EngineFailure)
    }

    pub(crate) fn set_memo_text(&mut self, field: u32, text: &str) -> Result<bool, DocumentError> {
        let memo = self.memo_of(field).ok_or(DocumentError::InvalidRange)?;
        if memo.text == text {
            return Ok(false);
        }
        self.apply_annotation(&AnnotationEdit::SetMemo { place: memo.place, text: text.to_owned() }, None)?;
        Ok(true)
    }

    pub(crate) fn remove_memo(&mut self, memo: &MemoView) -> Result<(), DocumentError> {
        self.apply_annotation(&AnnotationEdit::DeleteMemo(memo.place.clone()), None)
    }

    /// The caret to the next or previous memo from anywhere, or to the next one whose text or
    /// author holds `query`, going round to the first.
    pub(crate) fn step_memo(&mut self, query: Option<&str>, forward: bool) -> Option<MemoView> {
        let all = self.annotations();
        let query = query.map(|query| query.trim().to_lowercase());
        let memos: Vec<&MemoView> = all.memos.iter().filter(|memo| query.as_ref().is_none_or(|query| {
            memo.text.to_lowercase().contains(query) || memo.author.to_lowercase().contains(query)
        })).collect();
        let keys: Vec<Vec<usize>> = memos.iter().map(|memo| order(&memo.place.paragraph, memo.bytes.start)).collect();
        let (paragraph, byte) = self.annotation_caret().unwrap_or((CommentParagraph::Body(self.caret.paragraph), self.caret.byte));
        // Inside a memo, going back goes to the one before it.
        let byte = self.memo_at_caret().filter(|_| !forward).map_or(byte, |memo| memo.bytes.start);
        let found = neighbour(&keys, &order(&paragraph, byte), forward)
            .or_else(|| query.as_ref().and_then(|_| keys.iter().enumerate().min_by(|a, b| a.1.cmp(b.1)).map(|(index, _)| index)));
        let memo = memos.get(found?).copied()?.clone();
        self.go_to_annotation(&memo.place, memo.bytes.start).then_some(memo)
    }

    /// The caret to a memo's text.
    pub(crate) fn go_to_memo(&mut self, field: u32) -> bool {
        self.memo_of(field).is_some_and(|memo| self.go_to_annotation(&memo.place, memo.bytes.start))
    }

    /// 메모 모양 for the whole document or the caret's section.
    pub(crate) fn set_memo_shape(&mut self, shape: MemoShape, this_section: bool) -> Result<(), DocumentError> {
        let section = this_section.then(|| self.active_section());
        self.apply_annotation(&AnnotationEdit::MemoShape { shape, section }, None)
    }

    /// The 각주 or 미주 whose mark is at the caret.
    pub(crate) fn note_at_caret(&self) -> Option<NoteView> {
        let (paragraph, byte) = self.annotation_caret()?;
        self.annotations().notes.iter().find(|note| note.byte == byte && note.place.paragraph == paragraph).cloned()
    }

    /// The caret to the next or previous 각주/미주 (of `kind` only when given) from anywhere.
    pub(crate) fn step_note(&mut self, kind: Option<BodyNoteKind>, forward: bool) -> Option<NoteView> {
        let all = self.annotations();
        let notes: Vec<&NoteView> = all.notes.iter().filter(|note| kind.is_none_or(|kind| note.kind == kind)).collect();
        let keys: Vec<Vec<usize>> = notes.iter().map(|note| order(&note.place.paragraph, note.byte)).collect();
        let (paragraph, byte) = self.annotation_caret().unwrap_or((CommentParagraph::Body(self.caret.paragraph), self.caret.byte));
        let note = notes.get(neighbour(&keys, &order(&paragraph, byte), forward)?).copied()?.clone();
        self.go_to_annotation(&note.place, note.byte).then_some(note)
    }

    pub(crate) fn remove_note(&mut self, note: &NoteView) -> Result<(), DocumentError> {
        self.apply_annotation(&AnnotationEdit::DeleteNote(note.place.clone()), None)
    }

    /// 각주/미주 변환: `kinds` says which notes change into the other kind.
    pub(crate) fn convert_notes(&mut self, footnotes: bool, endnotes: bool) -> Result<usize, DocumentError> {
        let places: Vec<ControlPlace> = self.annotations().notes.iter()
            .filter(|note| if note.kind == BodyNoteKind::Footnote { footnotes } else { endnotes }).map(|note| note.place.clone()).collect();
        let count = places.len();
        if count > 0 {
            self.apply_annotation(&AnnotationEdit::ConvertNotes(places), None)?;
        }
        Ok(count)
    }

    pub(crate) fn convert_note(&mut self, note: &NoteView) -> Result<(), DocumentError> {
        self.apply_annotation(&AnnotationEdit::ConvertNotes(vec![note.place.clone()]), None)
    }

    pub(crate) fn restore_note_number(&mut self, note: &NoteView) -> Result<(), DocumentError> {
        self.apply_annotation(&AnnotationEdit::RestoreNoteNumber(note.place.clone()), None)
    }

    pub(crate) fn chosen_forms(&self) -> Vec<ControlPlace> {
        let owner = self.annotation_owner();
        CHOSEN_FORMS.with_borrow(|chosen| chosen.as_ref()
            .filter(|(known, _)| Arc::ptr_eq(&known.0, &owner.0) && known.1 == owner.1).map(|(_, places)| places.clone()).unwrap_or_default())
    }

    pub(crate) fn choose_forms(&self, places: Vec<ControlPlace>) {
        CHOSEN_FORMS.set((!places.is_empty()).then(|| (self.annotation_owner(), places)));
    }

    /// The form objects 양식 개체 속성 works on: the chosen ones, or the one at the caret.
    pub(crate) fn forms_to_edit(&self) -> Vec<FormView> {
        let all = self.annotations();
        let chosen = self.chosen_forms();
        if !chosen.is_empty() {
            return all.forms.iter().filter(|form| chosen.contains(&form.place)).cloned().collect();
        }
        let Some((paragraph, byte)) = self.annotation_caret() else { return Vec::new() };
        let here: Vec<&FormView> = all.forms.iter().filter(|form| form.place.paragraph == paragraph && form.byte == byte).collect();
        here.last().map(|form| vec![(*form).clone()]).unwrap_or_default()
    }

    pub(crate) fn form_at(&self, place: &ControlPlace) -> Option<FormView> {
        self.annotations().forms.iter().find(|form| form.place == *place).cloned()
    }

    /// The form object drawn at a window point, with its box on the page.
    pub(crate) fn form_under(&self, x: f32, y: f32) -> Option<(FormView, PageBox)> {
        let shown = self.shown_annotations();
        let (place, bounds) = shown.forms.iter().rev().find(|(_, bounds)| {
            let [left, top, right, bottom] = crate::memo_boxes::window_box(*bounds);
            (left..right).contains(&x) && (top..bottom).contains(&y)
        })?;
        Some((self.form_at(place)?, *bounds))
    }

    /// New values for form objects as one undo step; the chosen ones stay chosen.
    pub(crate) fn set_forms(&mut self, forms: Vec<(ControlPlace, FormData)>) -> Result<(), DocumentError> {
        let chosen = self.chosen_forms();
        self.apply_annotation(&AnnotationEdit::SetForms(forms), None)?;
        self.choose_forms(chosen);
        Ok(())
    }

    pub(crate) fn remove_forms(&mut self, places: Vec<ControlPlace>) -> Result<(), DocumentError> {
        self.apply_annotation(&AnnotationEdit::DeleteForms(places), None)
    }

    pub(crate) fn form_font(&self, place: &ControlPlace) -> Option<FormFont> {
        self.editor.form_font(self.version, place).ok().flatten()
    }

    pub(crate) fn set_form_font(&mut self, places: Vec<ControlPlace>, font: FormFont, color: u32) -> Result<(), DocumentError> {
        let chosen = self.chosen_forms();
        let (font, size, bold, italic) = font;
        self.apply_annotation(&AnnotationEdit::FormFont { places, font, size, bold, italic, color }, None)?;
        self.choose_forms(chosen);
        Ok(())
    }
}

impl Preview {
    /// Where the caret is drawn after [`Preview::go_to_annotation`]; the host paragraph's place
    /// for a text box.
    pub(crate) fn annotation_caret_rect(&self) -> Option<BodyCaretRect> {
        let body = |anchor: Paragraph, byte: usize| self.editor.caret_rect(self.version, TextPosition { paragraph: anchor, byte }).ok();
        match self.annotation_caret()? {
            (CommentParagraph::Body(anchor), byte) => body(anchor, byte),
            (CommentParagraph::Story(StoryParagraph::Cell(cell)), byte) =>
                self.editor.cell_caret_rect(self.version, CellTextPosition { paragraph: cell, byte }).ok(),
            (CommentParagraph::NestedCell(_), _) => self.active_cell_view()?.caret,
            (CommentParagraph::Story(StoryParagraph::TextBox { owner, .. }), _) => body(owner.anchor, 0),
            (CommentParagraph::Story(_) | CommentParagraph::Whole(_), _) => None,
        }
    }

    /// A new document holding `lines`, a paragraph each (주석 저장하기).
    pub(crate) fn notes_document(lines: &[String], format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        let preview = Self::new_body_draft(Default::default(), &lines.join("\n"))?;
        preview.editor.encode_document(preview.version, format)
    }

    /// What the caret or choice is in, for the 주석, 메모 and 양식 tabs.
    pub(crate) fn annotation_context(&self) -> AnnotationContext {
        AnnotationContext {
            memo: TYPED_MEMO.get().is_some() || self.memo_at_caret().is_some(),
            note: self.note_at_caret().map(|note| note.kind),
            form: !self.chosen_forms().is_empty(),
            form_design: form_design(),
        }
    }
}

/// [`Preview::annotation_context`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AnnotationContext {
    /// The caret is in a memo's text, or the memo is being typed.
    pub(crate) memo: bool,
    /// The caret is at the mark of a note of this kind.
    pub(crate) note: Option<BodyNoteKind>,
    /// Form objects are chosen.
    pub(crate) form: bool,
    /// 양식 편집 상태 is on.
    pub(crate) form_design: bool,
}
