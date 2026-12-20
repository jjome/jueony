//! 바탕쪽 and 머리말/꼬리말 edited on the page: what names them and what can be asked of them.

use crate::{
    BodyParagraph, Document, EditDocumentError, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, ObjectPath,
    ObjectStep, TextPosition,
};

/// A story edited on a screen of its own, whole: a section's 바탕쪽 by its place among that
/// section's, or a 머리말/꼬리말.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditedStory {
    MasterPage { section: usize, index: usize },
    HeaderFooter(HeaderFooterAddress),
    /// The text of a 글상자 or of a shape that holds text, or the 캡션 of an object
    /// ([`TextBoxPlace::caption`]).
    TextBox(TextBoxPlace),
}

/// A text box anywhere: the way to its object, and for one in a group the children down to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextBoxPlace {
    pub anchor: BodyParagraph,
    steps: [ObjectStep; Self::MAX_STEPS],
    depth: u8,
    pub control: usize,
    children: [usize; Self::MAX_CHILDREN],
    level: u8,
    caption: bool,
}

impl TextBoxPlace {
    pub const MAX_STEPS: usize = 6;
    pub const MAX_CHILDREN: usize = 8;

    /// None when the box lies deeper than can be named.
    pub fn new(path: &ObjectPath, children: &[usize]) -> Option<Self> {
        if path.steps.len() > Self::MAX_STEPS || children.len() > Self::MAX_CHILDREN {
            return None;
        }
        let mut place = Self {
            anchor: BodyParagraph { section: path.section, paragraph: path.paragraph },
            steps: [ObjectStep { control: 0, cell: 0, paragraph: 0 }; Self::MAX_STEPS], depth: path.steps.len() as u8,
            control: path.control, children: [0; Self::MAX_CHILDREN], level: children.len() as u8, caption: false,
        };
        place.steps[..path.steps.len()].copy_from_slice(&path.steps);
        place.children[..children.len()].copy_from_slice(children);
        Some(place)
    }

    /// The caption of the object at `path`, whatever kind of object it is.
    pub fn caption(path: &ObjectPath) -> Option<Self> {
        Self::new(path, &[]).map(|place| Self { caption: true, ..place })
    }

    /// Whether this names the object's caption rather than the text in it.
    pub fn is_caption(&self) -> bool {
        self.caption
    }

    pub fn steps(&self) -> &[ObjectStep] {
        &self.steps[..usize::from(self.depth)]
    }

    pub fn children(&self) -> &[usize] {
        &self.children[..usize::from(self.level)]
    }
}

impl EditedStory {
    pub fn section(self) -> usize {
        match self {
            Self::MasterPage { section, .. } => section,
            Self::HeaderFooter(address) => address.anchor.section,
            Self::TextBox(place) => place.anchor.section,
        }
    }
}

/// 바탕쪽 종류. `Page` is 구역 임의 쪽, by the page's place in its section (1 is the first).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterPageKind {
    Both,
    Odd,
    Even,
    Last,
    Page(u16),
}

/// One 바탕쪽 of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterPageInfo {
    pub section: usize,
    pub index: usize,
    pub kind: MasterPageKind,
    /// 기존 바탕쪽과 겹치게 하기 (마지막 쪽·임의 쪽).
    pub overlap: bool,
    /// 인쇄할 때 맨 위로 보내기.
    pub front: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterPageChange {
    /// 만들기: an empty 바탕쪽. A section without one goes on with the section before it, so the
    /// new one is kept in `section` (현재 구역부터) or the first one (첫 구역부터, `whole`) and those of
    /// the same kind after it go. One of the same kind there already is refused.
    Create { section: usize, kind: MasterPageKind, overlap: bool, front: bool, whole: bool },
    /// 바탕쪽 지우기, and 앞 구역 바탕쪽 연결 turned on.
    Delete { section: usize, index: usize },
    /// 현재 구역의 바탕쪽 지우기.
    DeleteSection { section: usize },
    /// 문서 전체의 바탕쪽 지우기.
    DeleteAll,
    /// 맨 위로.
    SetFront { section: usize, index: usize, on: bool },
    /// 기존 바탕쪽과 겹치게.
    SetOverlap { section: usize, index: usize, on: bool },
    /// 첫 쪽 제외.
    SetHideFirst { section: usize, on: bool },
    /// 바탕쪽 가져오기: `to` takes what `from` holds (section, index each).
    Copy { from: (usize, usize), to: (usize, usize) },
    /// 앞 구역 바탕쪽 연결 turned off: the section gets its own copy of the 바탕쪽 it goes on with,
    /// `from` (section, index).
    Unlink { section: usize, from: (usize, usize) },
}

/// A story's editing screen and the page behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryScreen {
    /// The story as a document of its own, its body where the story stands on the page.
    pub document: Vec<u8>,
    /// The page shown behind it, without the story, as a one-page PDF; empty when it could not
    /// be drawn.
    pub backdrop: Vec<u8>,
    /// That page, from 0.
    pub page: u32,
    /// The story's own area from the paper's corner: left, top, right, bottom in HWP units.
    pub area: [u32; 4],
    /// The frame of a text box on that page before it is turned, in HWP units (left, top, right,
    /// bottom); the area for the others.
    pub frame: [i32; 4],
    /// How far the text box is turned about its frame's middle, in hundredths of a degree
    /// clockwise.
    pub turn: i32,
}

impl Document {
    /// Every 바탕쪽 of the document, section by section in stored order.
    pub fn master_pages(&self) -> Vec<MasterPageInfo> {
        self.inner.master_pages()
    }

    /// The 바탕쪽 drawn on page `page` (from 0), its section's own or one of a section before it:
    /// the one for the last or a named page goes before the others.
    pub fn page_master(&self, page: u32) -> Option<MasterPageInfo> {
        self.inner.page_master(page)
    }

    /// Whether 첫 쪽 제외 is on, for each section.
    pub fn masters_hidden_on_first_pages(&self) -> Vec<bool> {
        self.inner.masters_hidden_on_first_pages()
    }

    /// One change of the document's 바탕쪽 as one edit. Gives the 바탕쪽 it made or changed.
    pub fn change_master_pages(&mut self, change: MasterPageChange) -> Result<Option<EditedStory>, EditDocumentError> {
        self.inner.change_master_pages(change)
    }

    /// Every 머리말/꼬리말 of the document in order.
    pub fn header_footers(&self) -> Vec<HeaderFooterAddress> {
        self.inner.header_footers()
    }

    /// The 머리말 or 꼬리말 drawn on page `page`, whatever it holds.
    pub fn shown_header_footer(&self, page: u32, kind: HeaderFooterKind) -> Option<HeaderFooterAddress> {
        self.inner.shown_header_footer(page, kind)
    }

    /// A new 머리말/꼬리말 in `section` in one of the 마당 layouts, whatever else the section holds, as
    /// one edit.
    pub fn create_story_header_footer(
        &mut self, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, EditDocumentError> {
        self.inner.create_story_header_footer(section, kind, pages, template)
    }

    /// The editing screen of `story`, with page `page` behind it when the story is drawn there,
    /// or else the first page it is drawn on.
    pub fn story_screen(&self, story: EditedStory, page: u32) -> Result<StoryScreen, EditDocumentError> {
        self.inner.story_screen(story, page)
    }

    /// The text box drawn at a point of page `page`, in a group and in a turned one too; of linked
    /// boxes the first, which holds their text.
    pub fn text_box_at(&self, page: u32, x: f64, y: f64) -> Option<TextBoxPlace> {
        self.inner.text_box_at(page, x, y)
    }

    /// The place of the text box that is the object at `path`, or the first one in that group.
    pub fn text_box_of(&self, path: &ObjectPath) -> Option<TextBoxPlace> {
        self.inner.text_box_of(path)
    }

    /// 쪽 번호 넣기 at a byte of a table cell's, nested cell's or text box's paragraph, as one edit,
    /// in number shape `format`; gives the byte after it.
    pub fn insert_page_number_in(
        &mut self, place: &crate::CommentParagraph, byte: usize, what: crate::PageNumberText, format: u8,
    ) -> Result<usize, EditDocumentError> {
        self.inner.insert_page_number_in(place, byte, what, format)
    }

    /// 쪽 번호 넣기 (or 전체 쪽수) at the body caret, as one edit; the caret ends after it.
    pub fn insert_page_number(&mut self, at: TextPosition, total: bool) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_page_number(at, total)
    }
}
