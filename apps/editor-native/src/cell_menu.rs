//! The 셀 테두리, 셀 배경, 셀 정렬, 표·셀 여백 and 캡션 submenus and what each command does.

use windows::Win32::UI::WindowsAndMessaging::HMENU;
use windows::core::{PCWSTR, w};

use crate::document_menu::MenuCommand as M;
use crate::preview::Preview;

type Items = &'static [(M, PCWSTR)];

pub(crate) const BORDER_ITEMS: Items = &[
    (M::CellBorderAll, w!("모두(&A)")),
    (M::CellBorderOutside, w!("바깥쪽 모두(&O)")),
    (M::CellBorderInside, w!("안쪽 모두(&I)")),
    (M::CellBorderInsideHorizontal, w!("안쪽 가로(&H)")),
    (M::CellBorderInsideVertical, w!("안쪽 세로(&V)")),
    (M::CellBorderTop, w!("위(&T)")),
    (M::CellBorderBottom, w!("아래(&B)")),
    (M::CellBorderLeft, w!("왼쪽(&L)")),
    (M::CellBorderRight, w!("오른쪽(&R)")),
    (M::CellDiagonalDown, w!("대각선 아래(&D)")),
    (M::CellDiagonalUp, w!("대각선 위(&U)")),
    (M::CellBorderNone, w!("테두리 없음 (투명 선)(&N)")),
    (M::CellLineKind, w!("테두리 종류(&K)...")),
    (M::CellLineWidth, w!("테두리 굵기(&W)...")),
    (M::CellLineColour, w!("테두리 색(&C)...")),
    (M::CellLookEach, w!("각 셀마다 적용(&E)...\tL")),
    (M::CellLookAsOne, w!("하나의 셀처럼 적용(&S)...\tB")),
];
pub(crate) const FILL_ITEMS: Items = &[
    (M::CellFillDialog, w!("셀 배경(&B)...\tC")),
    (M::CellFillColour, w!("셀 배경색(&F)...")),
    (M::CellFillNone, w!("셀 배경색 없음(&N)")),
    (M::CellShadeMore, w!("셀 음영 비율 증가(&I)")),
    (M::CellShadeLess, w!("셀 음영 비율 감소(&D)")),
];
pub(crate) const ALIGN_ITEMS: Items = &[
    (M::CellAlignTopLeft, w!("왼쪽 위(&1)")),
    (M::CellAlignTopCentre, w!("가운데 위(&2)")),
    (M::CellAlignTopRight, w!("오른쪽 위(&3)")),
    (M::CellAlignMiddleLeft, w!("왼쪽 가운데(&4)")),
    (M::CellAlignMiddleCentre, w!("정가운데(&5)")),
    (M::CellAlignMiddleRight, w!("오른쪽 가운데(&6)")),
    (M::CellAlignBottomLeft, w!("왼쪽 아래(&7)")),
    (M::CellAlignBottomCentre, w!("가운데 아래(&8)")),
    (M::CellAlignBottomRight, w!("오른쪽 아래(&9)")),
    (M::CellVerticalTop, w!("위쪽 정렬(&T)")),
    (M::CellVerticalMiddle, w!("중간 정렬(&M)")),
    (M::CellVerticalBottom, w!("아래쪽 정렬(&B)")),
];
pub(crate) const MARGIN_ITEMS: Items = &[
    (M::CellMarginNone, w!("셀 안 여백 없음(&0)")),
    (M::CellMarginNarrow, w!("셀 안 여백 좁게(&1)")),
    (M::CellMarginNormal, w!("셀 안 여백 보통(&2)")),
    (M::CellMarginWide, w!("셀 안 여백 넓게(&3)")),
    (M::CellMarginDialog, w!("셀 안 여백 사용자 정의(&C)...")),
    (M::TableInnerMarginDialog, w!("모든 셀의 안 여백(&I)...")),
    (M::TableMarginNone, w!("표 바깥 여백 없음(&4)")),
    (M::TableMarginNarrow, w!("표 바깥 여백 좁게(&5)")),
    (M::TableMarginNormal, w!("표 바깥 여백 보통(&6)")),
    (M::TableMarginWide, w!("표 바깥 여백 넓게(&7)")),
    (M::TableMarginDialog, w!("표 바깥 여백 사용자 정의(&T)...")),
];
pub(crate) const CAPTION_ITEMS: Items = &[
    (M::CaptionTop, w!("위(&T)")),
    (M::CaptionBottom, w!("아래(&B)\tCtrl+N,C")),
    (M::CaptionLeftTop, w!("왼쪽 위(&1)")),
    (M::CaptionLeftMiddle, w!("왼쪽 가운데(&2)")),
    (M::CaptionLeftBottom, w!("왼쪽 아래(&3)")),
    (M::CaptionRightTop, w!("오른쪽 위(&4)")),
    (M::CaptionRightMiddle, w!("오른쪽 가운데(&5)")),
    (M::CaptionRightBottom, w!("오른쪽 아래(&6)")),
    (M::CaptionNone, w!("캡션 없음(&N)")),
    (M::CaptionNumber, w!("캡션 번호 넣기(&M)")),
];

pub(crate) const SUBMENUS: [(PCWSTR, Items); 5] = [
    (w!("셀 테두리"), BORDER_ITEMS), (w!("셀 배경"), FILL_ITEMS), (w!("셀 정렬"), ALIGN_ITEMS), (w!("표·셀 여백"), MARGIN_ITEMS),
    (w!("캡션"), CAPTION_ITEMS),
];

/// Every command of the submenus with its title.
pub(crate) fn items() -> impl Iterator<Item = &'static (M, PCWSTR)> {
    SUBMENUS.iter().flat_map(|(_, items)| items.iter())
}

/// Greys the commands that have nothing to work on.
pub(crate) fn refresh(menu: HMENU, preview: Option<&Preview>, allows_edit: bool) {
    let cells = allows_edit && preview.is_some_and(|preview| preview.cells_range().is_some());
    for command in [M::TableCellPadding, M::TableOuterMargin, M::TableDefaultPadding, M::TableGallery] {
        command.set_available(menu, cells);
    }
    let caption = preview.filter(|_| allows_edit).and_then(Preview::caption_state);
    for (_, items) in &SUBMENUS[..4] {
        for (command, _) in *items {
            command.set_available(menu, cells);
        }
    }
    for (command, _) in CAPTION_ITEMS {
        let available = match command {
            M::CaptionNone | M::CaptionNumber => matches!(caption, Some(Some(_))),
            _ => caption.is_some(),
        };
        command.set_available(menu, available);
    }
}
