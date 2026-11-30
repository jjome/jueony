//! 보통 모양 (N021 2차, 한글 Alt+Shift+C).
//!
//! 선택한 본문 글자의 진하게·기울임·밑줄·취소선·위아래 첨자를 한 번의 편집으로 끈다.
//! 글꼴·크기·색은 그대로 둔다. 기존 서식 편집과 같은 원자 편집과 결과 확인을 쓴다.

use ::rhwp::model::style::{CharShape, UnderlineType};

use super::EngineDocument;
use crate::{AppliedEdit, EditDocumentError, TextRange};

const PLAIN: &str = r#"{"bold":false,"italic":false,"underlineType":"None","strikethrough":false,"superscript":false,"subscript":false}"#;

pub(super) fn is_plain(shape: &CharShape) -> bool {
    !shape.bold && !shape.italic && matches!(shape.underline_type, UnderlineType::None)
        && !shape.strikethrough && !shape.superscript && !shape.subscript
}

impl EngineDocument {
    pub(crate) fn set_plain_body_character_shape(&mut self, range: TextRange) -> Result<AppliedEdit, EditDocumentError> {
        self.apply_body_format(range, Some(PLAIN), None, |shape| Ok(is_plain(shape)))
    }
}
