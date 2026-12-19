//! The commands on chosen objects: 개체 속성 and the direct 선, 채우기, 그림자, 글상자, 회전, 배치,
//! 순서, 맞춤, 모양 복사 and 그림 commands of Hangul 2024's 도형 and 그림 menus. The window runs them in
//! `window_object_looks`; what they do to the document is in `preview::object_looks`.

use windows::core::{PCWSTR, w};

use crate::document_menu::MenuCommand as M;

/// Every command with its menu label.
pub(crate) const ITEMS: &[(M, PCWSTR)] = &[
    (M::ObjectProperties, w!("개체 속성(&P)...\tP")),
    (M::ObjectLineProperties, w!("선 속성...")),
    (M::ObjectFillProperties, w!("채우기 속성...")),
    (M::ObjectShadowProperties, w!("그림자 속성...")),
    (M::ObjectTextBoxProperties, w!("글상자 속성...")),
    (M::PictureEffectProperties, w!("그림 효과 속성...")),
    (M::ObjectLineColour, w!("선 색...")),
    (M::ObjectLineWidth, w!("선 굵기")),
    (M::ObjectLineKind, w!("선 종류")),
    (M::ObjectArrowKind, w!("화살표 모양")),
    (M::ObjectFillColour, w!("채우기 색...")),
    (M::ObjectNoFill, w!("채우기 없음")),
    (M::ObjectShadeLighter, w!("음영 감소")),
    (M::ObjectShadeDarker, w!("음영 증가")),
    (M::ObjectPattern, w!("채우기 무늬")),
    (M::ObjectGradation, w!("그러데이션")),
    (M::ObjectShadowKind, w!("그림자 모양")),
    (M::ObjectShadowLeft, w!("그림자 왼쪽으로 이동")),
    (M::ObjectShadowRight, w!("그림자 오른쪽으로 이동")),
    (M::ObjectShadowUp, w!("그림자 위로 이동")),
    (M::ObjectShadowDown, w!("그림자 아래로 이동")),
    (M::ObjectShadowColour, w!("그림자 색...")),
    (M::TextBoxMargins, w!("글상자 여백")),
    (M::TextBoxAlignTop, w!("글상자 위쪽 정렬")),
    (M::TextBoxAlignMiddle, w!("글상자 가운데 정렬")),
    (M::TextBoxAlignBottom, w!("글상자 아래쪽 정렬")),
    (M::ObjectSizeProtect, w!("크기 고정")),
    (M::ObjectDescription, w!("개체 설명문...")),
    (M::ObjectRotateLeft, w!("왼쪽으로 90도 회전")),
    (M::ObjectRotateRight, w!("오른쪽으로 90도 회전")),
    (M::ObjectRotateAngle, w!("회전각 바꾸기...")),
    (M::ObjectFlipHorizontal, w!("좌우 대칭")),
    (M::ObjectFlipVertical, w!("상하 대칭")),
    (M::ObjectSkewLeft, w!("왼쪽으로 기울이기")),
    (M::ObjectSkewRight, w!("오른쪽으로 기울이기")),
    (M::ObjectSkewUp, w!("위로 기울이기")),
    (M::ObjectSkewDown, w!("아래로 기울이기")),
    (M::ObjectTurnReset, w!("회전/기울이기 취소")),
    (M::ObjectTreatAsChar, w!("글자처럼 취급")),
    (M::ObjectWrapSquare, w!("어울림")),
    (M::ObjectWrapTopBottom, w!("자리 차지")),
    (M::ObjectWrapFront, w!("글 앞으로\tShift+Home")),
    (M::ObjectWrapBehind, w!("글 뒤로\tShift+End")),
    (M::ObjectForward, w!("앞으로")),
    (M::ObjectToFront, w!("맨 앞으로\tShift+PgUp")),
    (M::ObjectBackward, w!("뒤로")),
    (M::ObjectToBack, w!("맨 뒤로\tShift+PgDn")),
    (M::ObjectSameWidth, w!("너비를 같게")),
    (M::ObjectSameHeight, w!("높이를 같게")),
    (M::ObjectSameSize, w!("너비/높이를 같게")),
    (M::ObjectAlignTop, w!("위쪽 맞춤")),
    (M::ObjectAlignMiddle, w!("중간 맞춤")),
    (M::ObjectAlignBottom, w!("아래쪽 맞춤")),
    (M::ObjectAlignLeft, w!("왼쪽 맞춤")),
    (M::ObjectAlignCenter, w!("가운데 맞춤")),
    (M::ObjectAlignRight, w!("오른쪽 맞춤")),
    (M::ObjectSpreadAcross, w!("가로 간격을 동일하게")),
    (M::ObjectSpreadDown, w!("세로 간격을 동일하게")),
    (M::CopyObjectLook, w!("개체 모양 복사...")),
    (M::PasteObjectLook, w!("개체 모양 붙이기")),
    (M::SetNewObjectLook, w!("새 그리기 속성으로")),
    (M::ResetNewObjectLook, w!("새 그리기 속성 되돌리기")),
    (M::ShapeAddText, w!("도형 안에 글자 넣기")),
    (M::RemoveTextBox, w!("글상자 속성 없애기")),
    (M::LinkTextBoxes, w!("글상자 연결")),
    (M::UnlinkTextBoxes, w!("글상자 연결 끊기")),
    (M::PreviousTextBox, w!("이전 글상자")),
    (M::NextTextBox, w!("다음 글상자")),
    (M::PictureCrop, w!("그림 자르기...")),
    (M::PictureOriginal, w!("원래 그림으로")),
    (M::PictureBrightness, w!("밝기")),
    (M::PictureContrast, w!("대비")),
    (M::PictureGrayscale, w!("회색조")),
    (M::PictureBlackWhite, w!("흑백")),
    (M::PictureWatermark, w!("워터마크")),
    (M::PictureTransparency, w!("투명도")),
    (M::PictureShadow, w!("그림 그림자")),
    (M::PictureReflection, w!("반사")),
    (M::PictureGlow, w!("네온")),
    (M::PictureSoftEdge, w!("옅은 테두리")),
    (M::PictureMargins, w!("그림 여백")),
    (M::PictureStyle, w!("그림 스타일")),
];

pub(crate) const SHAPE: &[M] = &[
    M::ObjectLineProperties, M::ObjectLineColour, M::ObjectLineWidth, M::ObjectLineKind, M::ObjectArrowKind,
    M::ObjectFillProperties, M::ObjectFillColour, M::ObjectNoFill, M::ObjectPattern, M::ObjectGradation, M::ObjectShadeDarker, M::ObjectShadeLighter,
    M::CopyObjectLook, M::PasteObjectLook, M::SetNewObjectLook, M::ResetNewObjectLook,
];
pub(crate) const SHADOW: &[M] = &[
    M::ObjectShadowProperties, M::ObjectShadowKind, M::ObjectShadowColour, M::ObjectShadowLeft, M::ObjectShadowRight, M::ObjectShadowUp, M::ObjectShadowDown,
];
pub(crate) const PLACE: &[M] = &[
    M::ObjectTreatAsChar, M::ObjectWrapSquare, M::ObjectWrapTopBottom, M::ObjectWrapFront, M::ObjectWrapBehind,
    M::ObjectForward, M::ObjectToFront, M::ObjectBackward, M::ObjectToBack, M::ObjectSizeProtect, M::ObjectDescription,
];
pub(crate) const ALIGN: &[M] = &[
    M::ObjectSameWidth, M::ObjectSameHeight, M::ObjectSameSize, M::ObjectAlignTop, M::ObjectAlignMiddle, M::ObjectAlignBottom,
    M::ObjectAlignLeft, M::ObjectAlignCenter, M::ObjectAlignRight, M::ObjectSpreadAcross, M::ObjectSpreadDown,
];
pub(crate) const TURN: &[M] = &[
    M::ObjectRotateRight, M::ObjectRotateLeft, M::ObjectRotateAngle, M::ObjectFlipHorizontal, M::ObjectFlipVertical,
    M::ObjectSkewLeft, M::ObjectSkewRight, M::ObjectSkewUp, M::ObjectSkewDown, M::ObjectTurnReset,
];
pub(crate) const TEXT_BOX: &[M] = &[
    M::ObjectTextBoxProperties, M::TextBoxMargins, M::TextBoxAlignTop, M::TextBoxAlignMiddle, M::TextBoxAlignBottom,
    M::ShapeAddText, M::RemoveTextBox, M::LinkTextBoxes, M::UnlinkTextBoxes, M::PreviousTextBox, M::NextTextBox,
];
pub(crate) const PICTURE: &[M] = &[
    M::PictureStyle, M::PictureCrop, M::PictureOriginal, M::PictureBrightness, M::PictureContrast, M::PictureGrayscale, M::PictureBlackWhite,
    M::PictureWatermark, M::PictureTransparency, M::PictureShadow, M::PictureReflection, M::PictureGlow, M::PictureSoftEdge, M::PictureMargins,
    M::PictureEffectProperties,
];

pub(crate) fn is_object_command(command: M) -> bool {
    ITEMS.iter().any(|(known, _)| *known == command)
}

/// What P and 고치기 open, for the command map.
pub(crate) const PROPERTIES: &[M] = &[
    M::ObjectProperties, M::ResizePicture, M::InspectEquation, M::EditTextBox, M::OleObjectProperties,
];
/// The remaining direct commands, for the command map.
pub(crate) const DRAWING: &[M] = &[
    M::ObjectLineProperties, M::ObjectFillProperties, M::ObjectShadowProperties, M::ObjectTextBoxProperties, M::PictureEffectProperties,
    M::ObjectLineColour, M::ObjectLineWidth, M::ObjectLineKind, M::ObjectArrowKind, M::ObjectFillColour, M::ObjectNoFill, M::ObjectPattern,
    M::ObjectGradation, M::ObjectShadeDarker, M::ObjectShadeLighter, M::ObjectShadowKind, M::ObjectShadowColour, M::ObjectShadowLeft,
    M::ObjectShadowRight, M::ObjectShadowUp, M::ObjectShadowDown, M::TextBoxMargins, M::TextBoxAlignTop, M::TextBoxAlignMiddle,
    M::TextBoxAlignBottom, M::ObjectSameWidth, M::ObjectSameHeight, M::ObjectSameSize, M::ObjectAlignTop, M::ObjectAlignMiddle,
    M::ObjectAlignBottom, M::ObjectAlignLeft, M::ObjectAlignCenter, M::ObjectAlignRight, M::ObjectSpreadAcross, M::ObjectSpreadDown,
    M::ObjectRotateRight, M::ObjectRotateLeft, M::ObjectRotateAngle, M::ObjectFlipHorizontal, M::ObjectFlipVertical, M::ObjectSkewLeft,
    M::ObjectSkewRight, M::ObjectSkewUp, M::ObjectSkewDown, M::ObjectTurnReset, M::CopyObjectLook, M::PasteObjectLook, M::SetNewObjectLook,
    M::ShapeAddText, M::RemoveTextBox, M::LinkTextBoxes, M::UnlinkTextBoxes, M::PreviousTextBox, M::NextTextBox, M::PictureStyle,
    M::PictureCrop, M::PictureOriginal, M::PictureBrightness, M::PictureContrast, M::PictureGrayscale, M::PictureBlackWhite,
    M::PictureWatermark, M::PictureTransparency, M::PictureShadow, M::PictureReflection, M::PictureGlow, M::PictureSoftEdge, M::PictureMargins,
];
