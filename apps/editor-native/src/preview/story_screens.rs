//! 바탕쪽 and 머리말/꼬리말 edited on the page: the screens they open on and the changes asked for
//! there. The screens open, close and go through undo as 숨은 설명's do (`ruby_editing`).

use super::*;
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
}

impl StoryBackdrop {
    fn new(pdf: Vec<u8>, area: [u32; 4]) -> Self {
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
        let StoryScreen { document, backdrop, area, .. } = self.editor.story_screen(self.version, story, self.shown_page_index())?;
        let mut screen = Self::new_hidden_comment_screen(&document)?;
        screen.story_backdrop = Some(Arc::new(StoryBackdrop::new(backdrop, area)));
        Ok(screen)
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
