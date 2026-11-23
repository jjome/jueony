use crate::{DocumentVersion, Paragraph, TextPosition};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyBookmarkAddress {
    pub anchor: Paragraph,
    pub control: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BodyBookmark {
    pub address: BodyBookmarkAddress,
    pub position: TextPosition,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyBookmarkReceipt {
    pub version: DocumentVersion,
    pub address: BodyBookmarkAddress,
}
