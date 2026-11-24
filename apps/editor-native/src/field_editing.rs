use crate::{Paragraph, TextRange};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyFieldAddress {
    pub anchor: Paragraph,
    pub control: usize,
    pub field_id: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BodyField {
    pub address: BodyFieldAddress,
    pub range: TextRange,
    pub name: Option<String>,
    pub value: String,
}
