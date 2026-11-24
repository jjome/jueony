use std::ops::Range;

use crate::{DocumentVersion, Paragraph, TextPosition};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyNoteKind {
    Footnote,
    Endnote,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyNoteAddress {
    pub anchor: Paragraph,
    pub control: usize,
    pub paragraph: usize,
    pub kind: BodyNoteKind,
}

pub struct ReplaceBodyNoteText<'a> {
    pub version: DocumentVersion,
    pub address: BodyNoteAddress,
    pub bytes: Range<usize>,
    pub replacement: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyNoteEditReceipt {
    pub version: DocumentVersion,
    pub caret_byte: usize,
    pub return_to: TextPosition,
}
