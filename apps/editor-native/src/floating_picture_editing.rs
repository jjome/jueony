//! 떠 있는 본문 PNG의 이동·순서·글 앞뒤 배치 (N021 3차, 한글 개체 키).

/// 떠 있는 본문 PNG 하나에 거는 편집.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloatingPictureEdit {
    /// 기준 위치에서 HWPUNIT만큼 옮긴다(가로, 세로).
    Move(i32, i32),
    /// 같은 구역의 도형·그림 사이에서 한 단계 앞으로(Shift+PageUp).
    Forward,
    /// 한 단계 뒤로(Shift+PageDown).
    Backward,
    /// 맨 앞으로(Shift+Home).
    Front,
    /// 맨 뒤로(Shift+End).
    Back,
    /// 글 앞으로(`true`, Ctrl+Shift+Home)·글 뒤로(`false`, Ctrl+Shift+End).
    OverText(bool),
}

/// 떠 있는 본문 PNG의 위치·순서·글 앞뒤 배치.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FloatingPicturePlacement {
    pub horizontal_offset: i32,
    pub vertical_offset: i32,
    pub z_order: i32,
    /// `Some(true)` 글 앞, `Some(false)` 글 뒤, `None` 어울림 배치.
    pub over_text: Option<bool>,
}
