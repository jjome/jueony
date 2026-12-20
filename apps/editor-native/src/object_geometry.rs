//! 본문 개체를 마우스와 키보드로 옮기고, 크기를 바꾸고, 돌리고, 끌어서 그리는 편집.
//! 길이는 모두 HWPUNIT(1/7200인치), 자리는 종이 왼쪽 위에서 잰다.

use crate::{BodyObjectAddress, CommentParagraph};

/// 마우스가 알아야 하는 개체의 종류.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectKind {
    Table, Picture, Equation, Line, Connector, Rectangle, TextBox, Ellipse, Arc, Polygon, Curve, Group, Chart, Ole,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectGeometry {
    pub kind: ObjectKind,
    pub width: u32,
    pub height: u32,
    /// 글자처럼 취급.
    pub inline: bool,
    /// 개체 보호하기.
    pub locked: bool,
    /// 크기 고정.
    pub size_protected: bool,
    pub rotation: i16,
    /// 글 앞으로.
    pub over_text: bool,
    /// 연결선 종류: 0–2 직선, 3–5 꺾인, 6–8 곡선이며 차례로 화살표 없음·한쪽·양쪽.
    pub link: Option<u8>,
}

/// 끌어서 그린 도형. `points`는 마우스가 지난 종이 위 자리다.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnShape {
    pub kind: DrawnKind,
    pub page: u32,
    pub points: Vec<(i32, i32)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DrawnKind {
    Line,
    /// 모서리 곡률(%). 0이면 직사각형, 50이면 반원.
    Rectangle { round: u8 },
    Ellipse,
    Arc,
    Polygon { closed: bool },
    /// 곡선과 자유선.
    Curve,
    TextBox { vertical: bool },
    Connector { link: u8, start: Option<ConnectorEnd>, end: Option<ConnectorEnd> },
}

/// 연결선 한쪽 끝이 붙은 개체와 변(0 위, 1 오른쪽, 2 아래, 3 왼쪽).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConnectorEnd {
    pub object: BodyObjectAddress,
    /// 묶음 `object` 안의 개체: `Jueony::group_leaf_places`가 준 번호.
    pub leaf: Option<usize>,
    pub side: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjectEdit {
    /// 같은 거리만큼 옮기거나(`copy`면 복사해) 놓는다. 글자처럼 취급한 개체는 `at`(문단과 그 안의 바이트, 표 칸도 된다) 글자 앞으로 간다.
    Move { objects: Vec<BodyObjectAddress>, dx: i32, dy: i32, page: Option<u32>, at: Option<(CommentParagraph, usize)>, copy: bool },
    /// 왼쪽·위 변이 `dx`·`dy`만큼 움직이고 새 크기가 된다.
    Resize { object: BodyObjectAddress, dx: i32, dy: i32, width: u32, height: u32 },
    Rotate { object: BodyObjectAddress, angle: i16 },
    LineEnds { object: BodyObjectAddress, start: (i32, i32), end: (i32, i32), start_on: Option<ConnectorEnd>, end_on: Option<ConnectorEnd> },
    ConnectorKind { object: BodyObjectAddress, link: u8 },
    Points { object: BodyObjectAddress, points: Vec<(i32, i32)>, closed: bool },
    Draw(DrawnShape),
    /// 끌어 정한 상자에 넣는 그림 파일(그림 넣기의 마우스로 크기 지정).
    Picture { page: u32, left: i32, top: i32, width: u32, height: u32, bytes: Vec<u8> },
}
