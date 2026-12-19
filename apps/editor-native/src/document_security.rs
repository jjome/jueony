//! Document protection as the application sees it: 배포용 문서 limits, protected personal details,
//! the 쓰기 암호 record and the scripts a document carries.
use crate::{CellParagraph, Paragraph};
use std::ops::Range;

/// What a 배포용 문서 forbids besides editing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DistributionLimits {
    pub no_copy: bool,
    pub no_print: bool,
}

/// Where a protected detail is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrivatePlace {
    Body(Paragraph),
    Cell(CellParagraph),
    /// 머리말/꼬리말, 각주/미주, 글상자, captions, 바탕쪽 and tables inside tables.
    Story(crate::story_edits::StoryAddress),
}

/// A detail to protect: its place, the encrypted original and the mask it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateDetail {
    pub place: PrivatePlace,
    pub bytes: Range<usize>,
    pub sealed: String,
    pub shown: String,
}

/// A protected detail of the document. `sealed` is None for one that another program protected,
/// whose encryption Jueony cannot read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateField {
    pub sealed: Option<String>,
    pub shown: String,
}

/// A script the document carries, as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentScript {
    pub name: String,
    pub source: String,
}

/// How an open document is protected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DocumentProtection {
    /// Its saves are encrypted under an 열기 암호.
    pub open_password: bool,
    /// Its next save carries a 쓰기 암호.
    pub write_password: bool,
    /// It was opened without its 쓰기 암호, so it cannot be changed or saved.
    pub write_locked: bool,
    pub distribution: Option<DistributionLimits>,
}
