//! 각주 and 미주 edited where they stand on the page: the note's text opens as a document of its
//! own whose body stands in the note's place (as a 머리말's does, `story_screens`), over the page
//! it is on, and goes back into the note as one edit. A note anywhere has one: in the body, a
//! table cell, a nested cell or a text box.

use ::rhwp::document_core::queries::field_query::{FieldLocation, NestedEntry};
use ::rhwp::document_core::queries::note_screens::NoteOwner;
use ::rhwp::model::control::{AutoNumberType, Control};
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::page::BindingMethod;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::DocumentCore;

use super::annotations::paragraph_of;
use super::hidden_comment::info_grew;
use super::modify_data::stored_before;
use super::story_hidden_comment::{keep_records, locate, paragraph_mut, Located};
use super::story_screens::{paper, restore_places};
use super::EngineDocument;
use crate::{CommentParagraph, ControlPlace, EditDocumentError, NewDocument, PlacedControl, Rect, StoryScreen};

/// HWP units in a page pixel.
const UNITS: f64 = 75.0;

/// The paragraphs of the note that is control `control` of `paragraph`, its number, and whether
/// it is a 미주.
fn note_in(paragraph: &Paragraph, control: usize) -> Result<(&Vec<Paragraph>, u16, bool), EditDocumentError> {
    match paragraph.controls.get(control) {
        Some(Control::Footnote(note)) => Ok((&note.paragraphs, note.number, false)),
        Some(Control::Endnote(note)) => Ok((&note.paragraphs, note.number, true)),
        _ => Err(EditDocumentError::InvalidRange),
    }
}

fn owner_of(located: &Located, control: usize, endnote: bool) -> NoteOwner {
    NoteOwner { section: located.section, paragraph: located.parent, path: located.steps.clone(), control, endnote }
}

/// The place of the engine's `owner`.
fn place_of(core: &DocumentCore, owner: &NoteOwner) -> Option<ControlPlace> {
    let mut location = FieldLocation { section_index: owner.section, para_index: owner.paragraph, nested_path: Vec::new() };
    for &(control_index, cell_index, para_index) in &owner.path {
        let entry = match core.paragraph_at(&location)?.controls.get(control_index)? {
            Control::Table(_) => NestedEntry::TableCell { control_index, cell_index, para_index },
            Control::Shape(_) => NestedEntry::TextBox { control_index, para_index },
            _ => return None,
        };
        location.nested_path.push(entry);
    }
    Some(ControlPlace { paragraph: paragraph_of(core, &location)?, control: owner.control })
}

impl EngineDocument {
    /// The notes drawn on page `page` and the room each has there.
    pub(crate) fn page_notes(&self, page: u32) -> Vec<PlacedControl> {
        self.core.page_notes_native(page).into_iter().filter_map(|note| {
            let [left, top, right, bottom] = note.bounds;
            Some(PlacedControl {
                place: place_of(&self.core, &note.owner)?,
                bounds: Rect { x: left, y: top, width: right - left, height: bottom - top },
            })
        }).collect()
    }

    /// Whether `control` of the paragraph `holder` is a note.
    pub(super) fn note_exists(&self, holder: &CommentParagraph, control: usize) -> bool {
        locate(&self.core, holder).is_ok_and(|(_, paragraph)| note_in(paragraph, control).is_ok())
    }

    /// Every note of the paragraph `holder`, as (the byte its mark stands at, its control).
    pub(super) fn notes_held(&self, holder: &CommentParagraph) -> Vec<(usize, usize)> {
        let Ok((_, paragraph)) = locate(&self.core, holder) else { return Vec::new() };
        paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
            .filter(|(_, (control, _))| matches!(control, Control::Footnote(_) | Control::Endnote(_)))
            .map(|(index, (_, scalar))| (paragraph.text.char_indices().nth(scalar).map_or(paragraph.text.len(), |(byte, _)| byte), index))
            .collect()
    }

    /// The document with the note's paragraphs taken from the editing screen `story`.
    fn with_note_story(&self, located: &Located, control: usize, story: &[u8]) -> Result<Model, EditDocumentError> {
        use EditDocumentError::InvalidRange;
        let (mut paragraphs, merged) = self.story_paragraphs(located.section, story)?;
        restore_places(&mut paragraphs, story);
        let mut staged = self.core.document().clone();
        if info_grew(&staged.doc_info, &merged.doc_info) || staged.bin_data_content.len() != merged.bin_data_content.len() {
            staged.doc_info = merged.doc_info;
            staged.bin_data_content = merged.bin_data_content;
        }
        let holder = paragraph_mut(&mut staged, located).ok_or(InvalidRange)?;
        let (kept, number, kind) = match holder.controls.get_mut(control) {
            Some(Control::Footnote(note)) => (&mut note.paragraphs, note.number, AutoNumberType::Footnote),
            Some(Control::Endnote(note)) => (&mut note.paragraphs, note.number, AutoNumberType::Endnote),
            _ => return Err(InvalidRange),
        };
        for inner in paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut()) {
            if let Control::AutoNumber(own) = inner {
                if own.number_type == kind {
                    own.number = number;
                    own.assigned_number = number;
                }
            }
        }
        *kept = paragraphs;
        staged.sections.get_mut(located.section).ok_or(InvalidRange)?.raw_stream = None;
        Ok(staged)
    }

    /// The editing screen of the note `place`, with the page it is drawn on (`page` when it is
    /// there) behind it. With `typed`, what its open screen holds now: the page as it is with that
    /// in the note and the place the note has there, without a new document.
    pub(crate) fn note_screen(&self, place: &ControlPlace, page: u32, typed: Option<&[u8]>) -> Result<StoryScreen, EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let (located, paragraph) = locate(&self.core, &place.paragraph)?;
        let (paragraphs, number, endnote) = note_in(paragraph, place.control)?;
        let owner = owner_of(&located, place.control, endnote);
        let staged = match typed {
            None => None,
            Some(story) => {
                let model = self.with_note_story(&located, place.control, story)?;
                let mut behind = EngineDocument::create(NewDocument::A4Portrait).map_err(|_| EditFailed)?;
                behind.core.set_document(model);
                Some(behind)
            }
        };
        let shown = staged.as_ref().unwrap_or(self);
        let drawn = |page: u32| shown.core.page_notes_native(page).into_iter().find(|note| note.owner == owner && note.first).map(|note| (page, note.bounds));
        let (page, bounds) = (if page < shown.core.page_count() { drawn(page) } else { None })
            .or_else(|| drawn(shown.core.note_page_native(&owner)?)).ok_or(UnsupportedContent)?;
        let (section, shown_number) = shown.page_place(page).unwrap_or((located.section, 1));
        let around = shown.core.document().sections.get(section).ok_or(EditFailed)?;
        let mut around = super::story_screens::story_ground(&around.section_def, shown_number);
        let definition = &mut around.section_def.page_def;
        let (width, height) = paper(definition);
        let units = |pixels: f64| (pixels * UNITS).round().max(0.0) as u32;
        let area = [units(bounds[0]), units(bounds[1]), units(bounds[2]).min(width), units(bounds[3]).min(height)];
        definition.margin_left = area[0];
        definition.margin_right = width.saturating_sub(area[2]);
        definition.margin_top = area[1];
        // The text goes on to the paper's end; a note that grows past it moves up with the page.
        definition.margin_bottom = 0;
        definition.margin_header = 0;
        definition.margin_footer = 0;
        definition.margin_gutter = 0;
        definition.binding = BindingMethod::SingleSided;
        definition.attr &= !0x6;
        let document = match typed {
            None => self.comment_screen_numbered(paragraphs.clone(), &around, Some((endnote, number)))?,
            Some(_) => Vec::new(),
        };
        let backdrop = shown.core.render_pages_pdf_native_omitting(&[page], 0).unwrap_or_default();
        Ok(StoryScreen { document, backdrop, page, area })
    }

    /// Closing the editing screen of the note that is control `control` of `holder`: it takes the
    /// paragraphs of `story` as one edit.
    pub(super) fn set_note_story(&mut self, holder: &CommentParagraph, control: usize, story: &[u8]) -> Result<(), EditDocumentError> {
        let (located, paragraph) = locate(&self.core, holder)?;
        note_in(paragraph, control)?;
        let staged = self.with_note_story(&located, control, story)?;
        let kept = stored_before(&self.core, located.section)?;
        let holder = holder.clone();
        self.atomic_edit(|core| {
            core.set_document(staged);
            keep_records(core, located.section, kept.as_ref());
            let (_, paragraph) = locate(core, &holder).map_err(|_| EditDocumentError::EditFailed)?;
            note_in(paragraph, control).map(drop).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    /// Moves the body of an editing screen's own document: its left, top and right from the
    /// paper's corner. No edit: nothing of the story changes.
    pub(crate) fn set_story_area(&mut self, [left, top, right, _]: [u32; 4]) -> Result<(), EditDocumentError> {
        let mut model = self.core.document().clone();
        let section = model.sections.first_mut().ok_or(EditDocumentError::InvalidRange)?;
        let page = &mut section.section_def.page_def;
        let (width, _) = paper(page);
        page.margin_left = left;
        page.margin_top = top;
        page.margin_right = width.saturating_sub(right);
        super::story_screens::finish_definition(section);
        self.core.set_document(model);
        Ok(())
    }
}
