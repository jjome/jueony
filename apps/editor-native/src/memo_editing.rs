use crate::{Paragraph, TextPosition};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyMemoAddress {
    pub anchor: Paragraph,
    pub control: usize,
    pub field_id: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BodyMemo {
    pub address: BodyMemoAddress,
    pub position: TextPosition,
    pub author: String,
    pub text: String,
}
