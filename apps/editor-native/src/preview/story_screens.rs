//! 바탕쪽 and 머리말/꼬리말 edited on the page: the screens they open on and the changes asked for
//! there. The screens open, close and go through undo as 숨은 설명's do (`ruby_editing`).

use super::*;
use jueony_editor_native::annotations::ControlPlace;
use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::{DocumentStories, EditedStory, HiddenCommentAddress, MasterPageChange, MasterPageInfo, StoryScreen};

/// Dots per inch of the page drawn behind a story.
const BACKDROP_DPI: u32 = 144;

/// The page behind a story being edited, without the story, and the story's own area (left, top,
/// right, bottom in page DIPs).
pub(crate) struct StoryBackdrop {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) stride: u32,
    pub(crate) bgrx: Vec<u8>,
    pub(crate) area: [f32; 4],
    /// Behind a 각주 or 미주 (which) the page shows as it is, with no lines round the note.
    pub(crate) note: Option<BodyNoteKind>,
    /// That page of the document, from 0.
    pub(crate) page: u32,
    /// How tall the note's text was when the page was drawn.
    pub(crate) text_height: f32,
}

impl StoryBackdrop {
    /// The page behind a note: the note's own room on it is left empty for the text edited there.
    fn of_note(pdf: Vec<u8>, area: [u32; 4], page: u32, kind: BodyNoteKind) -> Self {
        let mut made = Self::new(pdf, area, page);
        made.note = Some(kind);
        let scale = BACKDROP_DPI as f32 / 96.0;
        let [left, top, right, bottom] = made.area;
        // The marks of letters may stand a little out of their line.
        let edge = |value: f32, limit: u32| (value * scale).round().clamp(0.0, limit as f32) as usize;
        let (first, last) = (edge(left - 2.0, made.width), edge(right + 2.0, made.width));
        for row in edge(top, made.height)..edge(bottom, made.height) {
            let start = row * made.stride as usize;
            if let Some(pixels) = made.bgrx.get_mut(start + first * 4..start + last * 4) {
                pixels.fill(255);
            }
        }
        made
    }

    fn new(pdf: Vec<u8>, area: [u32; 4], page: u32) -> Self {
        // The PDF reader needs a thread of its own apartment.
        let drawn = (!pdf.is_empty()).then(|| {
            std::thread::spawn(move || {
                let mut drawn = None;
                let _ = crate::print_raster::render_pages(&pdf, 0..1, BACKDROP_DPI, |page| {
                    drawn = Some((page.width, page.height, page.stride, page.bgrx));
                    std::ops::ControlFlow::Continue(())
                });
                drawn
            }).join().ok().flatten()
        }).flatten();
        let (width, height, stride, bgrx) = drawn.unwrap_or_default();
        Self {
            width, height, stride: u32::try_from(stride).unwrap_or(0), bgrx,
            area: area.map(|value| value as f32 * 96.0 / 7200.0),
            note: None, page, text_height: 0.0,
        }
    }
}

impl Preview {
    pub(crate) fn story_backdrop(&self) -> Option<Arc<StoryBackdrop>> {
        self.story_backdrop.clone()
    }

    pub(crate) fn document_stories(&self) -> DocumentStories {
        self.editor.document_stories(self.version).unwrap_or_default()
    }

    fn shown_page_index(&self) -> u32 {
        self.page().map_or(0, |page| page.index)
    }

    /// The section of the shown page (the caret's when no page is shown).
    pub(crate) fn shown_section(&self) -> usize {
        self.active_section()
    }

    /// The 바탕쪽 of the shown page.
    pub(crate) fn shown_master(&self) -> Option<MasterPageInfo> {
        self.editor.page_master(self.version, self.shown_page_index()).ok().flatten()
    }

    pub(crate) fn shown_header_footer(&self, kind: HeaderFooterKind) -> Option<jueony_editor_native::HeaderFooterAddress> {
        self.editor.shown_header_footer(self.version, self.shown_page_index(), kind).ok().flatten()
    }

    /// The editing screen of `story` as a document with nothing to save yet, the shown page (or
    /// the first page the story is on) dimmed behind it.
    pub(crate) fn new_story_screen(&self, story: EditedStory) -> Result<Self, DocumentError> {
        let StoryScreen { document, backdrop, area, page } = self.editor.story_screen(self.version, story, self.shown_page_index())?;
        let mut screen = Self::new_hidden_comment_screen(&document)?;
        screen.story_backdrop = Some(Arc::new(StoryBackdrop::new(backdrop, area, page)));
        Ok(screen)
    }

    /// The editing screen of the 각주 or 미주 at `place`, in its own place on the page it is drawn
    /// on; the caret stands after its number.
    pub(crate) fn new_note_screen(&self, place: &ControlPlace) -> Result<Self, DocumentError> {
        let StoryScreen { document, backdrop, area, page } = self.editor.note_screen(self.version, place, self.shown_page_index(), None)?;
        let mut screen = Self::new_hidden_comment_screen(&document)?;
        let note = self.note_at(place);
        let kind = note.as_ref().map_or(BodyNoteKind::Footnote, |note| note.kind);
        screen.put_note_page(StoryBackdrop::of_note(backdrop, area, page, kind));
        let first = Paragraph { section: 0, index: 0 };
        // The number stands at a blank of its own, with a blank after it.
        let numbered = note.is_none_or(|note| note.numbered);
        let byte = screen.editor.paragraph(screen.version, first).map_or(0, |text| {
            if numbered { (text.len() - text.trim_start_matches(' ').len()).min(2) } else { 0 }
        });
        screen.place_body_caret(TextPosition { paragraph: first, byte });
        Ok(screen)
    }

    /// The page of the note at `place` and its room there as they are with what its open screen
    /// holds now, `typed`.
    pub(crate) fn note_page_now(&self, place: &ControlPlace, page: u32, typed: Option<&[u8]>) -> Result<StoryScreen, DocumentError> {
        self.editor.note_screen(self.version, place, page, typed)
    }

    /// On a note's editing screen: the page behind it and the note's place on it changed, as it
    /// grew or shrank. Not an edit; the caret stays.
    pub(crate) fn move_note(&mut self, shown: StoryScreen) -> Result<(), DocumentError> {
        let StoryScreen { backdrop, area, page, .. } = shown;
        let kind = self.edited_note_kind().unwrap_or(BodyNoteKind::Footnote);
        self.editor.set_story_area(self.version, area)?;
        self.put_note_page(StoryBackdrop::of_note(backdrop, area, page, kind));
        let index = self.shown_page_index();
        if let Some(shown) = document_page(&self.editor, self.version, index).or_else(|_| first_page(&self.editor, self.version)).ok() {
            self.page = Some(shown);
        }
        Ok(())
    }

    /// On a note's editing screen, which kind of note it is.
    pub(crate) fn edited_note_kind(&self) -> Option<BodyNoteKind> {
        self.story_backdrop.as_ref()?.note
    }

    fn put_note_page(&mut self, page: StoryBackdrop) {
        self.story_backdrop = Some(Arc::new(page));
        let height = self.story_text_height().unwrap_or(0.0);
        if let Some(page) = self.story_backdrop.as_mut().and_then(Arc::get_mut) {
            page.text_height = height;
        }
    }

    /// On an editing screen: how far down the story's text goes from its top, in page DIPs, pages
    /// after the first counting whole.
    pub(crate) fn story_text_height(&self) -> Option<f32> {
        let last = (0..100_000).take_while(|index| self.editor.paragraph(self.version, Paragraph { section: 0, index: *index }).is_ok()).last()?;
        let paragraph = Paragraph { section: 0, index: last };
        let end = TextPosition { paragraph, byte: self.editor.paragraph(self.version, paragraph).ok()?.len() };
        let rect = self.editor.caret_rect(self.version, end).ok()?;
        let top = self.story_backdrop.as_ref()?.area[1];
        Some((rect.y + rect.height) as f32 - top + rect.page_index as f32 * self.sheet().height)
    }

    /// The caret at the letter nearest the page point (x, y), as a click puts it.
    pub(crate) fn place_caret_near(&mut self, x: f64, y: f64) {
        if let Ok(Some(at)) = self.editor.hit_test_body(self.version, self.shown_page_index(), x, y) {
            self.place_body_caret(at);
        }
    }

    /// One change of the document's 바탕쪽 as one undo step; the shown page follows.
    pub(crate) fn change_master_pages(&mut self, change: MasterPageChange) -> Result<Option<EditedStory>, DocumentError> {
        let (version, story) = self.editor.change_master_pages(self.version, change)?;
        self.cancel_pending_input();
        self.refresh_story_page(version);
        Ok(story)
    }

    /// A new 머리말/꼬리말 in `section`, whatever else it holds, as one undo step.
    pub(crate) fn create_story_header_footer(
        &mut self, section: usize, kind: HeaderFooterKind, pages: jueony_editor_native::HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<EditedStory, DocumentError> {
        let (version, address) = self.editor.create_story_header_footer(self.version, section, kind, pages, template)?;
        self.cancel_pending_input();
        self.return_to_hidden_comment(&HiddenCommentAddress::of_story(EditedStory::HeaderFooter(address)), version);
        Ok(EditedStory::HeaderFooter(address))
    }

    /// 쪽 번호 넣기 (or 전체 쪽수) at the body caret, as one undo step; the caret goes after it.
    pub(crate) fn insert_page_number(&mut self, total: bool) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let (updated, caret) = self.editor.insert_page_number(version, at, total)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }
}
