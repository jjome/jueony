//! 바탕쪽 and 머리말/꼬리말 edited on the page: what names them and what can be asked of them.

use crate::{HeaderFooterAddress, ObjectPath, ObjectStep, Paragraph};

/// A story edited on a screen of its own, whole: a section's 바탕쪽 by its place among that
/// section's, or a 머리말/꼬리말.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditedStory {
    MasterPage { section: usize, index: usize },
    HeaderFooter(HeaderFooterAddress),
    /// The text of a 글상자 or of a shape that holds text, or the 캡션 of an object
    /// ([`TextBoxPlace::caption`]).
    TextBox(TextBoxPlace),
}

/// A text box anywhere: the way to its object, and for one in a group the children down to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextBoxPlace {
    pub anchor: Paragraph,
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
            anchor: path.anchor, steps: [ObjectStep { control: 0, cell: 0, paragraph: 0 }; Self::MAX_STEPS], depth: path.steps.len() as u8,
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

    /// The box's object, or the group it is in.
    pub fn path(&self) -> ObjectPath {
        ObjectPath { anchor: self.anchor, steps: self.steps[..usize::from(self.depth)].to_vec(), control: self.control }
    }

    pub fn children(&self) -> &[usize] {
        &self.children[..usize::from(self.level)]
    }
}

/// 바탕쪽 종류. `Page` is 구역 임의 쪽, by the page's place in its section (1 is the first).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MasterPageKind {
    Both,
    Odd,
    Even,
    Last,
    Page(u16),
}

impl MasterPageKind {
    pub fn label(self) -> String {
        match self {
            Self::Both => "양쪽".into(),
            Self::Odd => "홀수 쪽".into(),
            Self::Even => "짝수 쪽".into(),
            Self::Last => "구역 마지막 쪽".into(),
            Self::Page(number) => format!("구역 {number}번째 쪽"),
        }
    }

    /// One page of the section only, which may be laid over the usual 바탕쪽.
    pub fn named_page(self) -> bool {
        matches!(self, Self::Last | Self::Page(_))
    }
}

/// One 바탕쪽 of a section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MasterPageInfo {
    pub section: usize,
    pub index: usize,
    pub kind: MasterPageKind,
    /// 기존 바탕쪽과 겹치게 하기 (마지막 쪽·임의 쪽).
    pub overlap: bool,
    /// 인쇄할 때 맨 위로 보내기.
    pub front: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MasterPageChange {
    /// 만들기: an empty one from `section` on, or (`whole`) from the first section on.
    Create { section: usize, kind: MasterPageKind, overlap: bool, front: bool, whole: bool },
    Delete { section: usize, index: usize },
    DeleteSection { section: usize },
    DeleteAll,
    SetFront { section: usize, index: usize, on: bool },
    SetOverlap { section: usize, index: usize, on: bool },
    SetHideFirst { section: usize, on: bool },
    /// 바탕쪽 가져오기: `to` takes what `from` holds (section, index each).
    Copy { from: (usize, usize), to: (usize, usize) },
    /// 앞 구역 바탕쪽 연결 off: `section` gets its own copy of `from`, the one it goes on with.
    Unlink { section: usize, from: (usize, usize) },
}

/// Every 바탕쪽 and 머리말/꼬리말 of a document, in order, and the sections whose first page shows
/// no 바탕쪽 (첫 쪽 제외).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DocumentStories {
    pub masters: Vec<MasterPageInfo>,
    pub header_footers: Vec<HeaderFooterAddress>,
    pub hidden_on_first: Vec<bool>,
}

/// A story's editing screen and the page behind it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoryScreen {
    /// The story as a document of its own, encoded.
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
